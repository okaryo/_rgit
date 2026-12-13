use std::{
    collections::HashSet,
    fmt::Write as _,
    io::{self, Write},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::{
    object::{self, Kind},
    refs, store, tree,
};

const IDENTITY: &str = "rgit <rgit@example.invalid>";

fn invalid_commit() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid commit object")
}

struct Commit<'a> {
    tree: &'a str,
    parent: Option<&'a str>,
    message: &'a str,
}

fn parse(encoded: &[u8]) -> io::Result<Commit<'_>> {
    let (kind, contents) = object::decode(encoded)?;
    if kind != Kind::Commit {
        return Err(invalid_commit());
    }
    parse_body(contents)
}

fn parse_body(contents: &[u8]) -> io::Result<Commit<'_>> {
    let text = str::from_utf8(contents).map_err(|_| invalid_commit())?;
    let (headers, message) = text.split_once("\n\n").ok_or_else(invalid_commit)?;
    let mut lines = headers.lines();
    let tree = lines
        .next()
        .and_then(|line| line.strip_prefix("tree "))
        .filter(|id| object::is_object_id(id))
        .ok_or_else(invalid_commit)?;
    let mut parents = lines.map_while(|line| line.strip_prefix("parent "));
    let parent = parents.next();
    if parent
        .into_iter()
        .chain(parents)
        .any(|id| !object::is_object_id(id))
    {
        return Err(invalid_commit());
    }
    Ok(Commit {
        tree,
        parent,
        message,
    })
}

pub(crate) fn head_tree() -> io::Result<Option<String>> {
    let Some(id) = refs::read(&refs::head_target()?)? else {
        return Ok(None);
    };
    Ok(Some(tree_id(&id)?))
}

pub(crate) fn tree_id(id: &str) -> io::Result<String> {
    let encoded = store::read(id)?;
    Ok(parse(&encoded)?.tree.to_owned())
}

pub(crate) fn tree_from_body(contents: &[u8]) -> io::Result<&str> {
    Ok(parse_body(contents)?.tree)
}

pub(crate) fn create(message: &str) -> io::Result<String> {
    if message.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a commit message",
        ));
    }
    let target = refs::head_target()?;
    let parent = refs::read(&target)?;
    if let Some(id) = &parent {
        parse(&store::read(id)?)?;
    }
    let tree = tree::write_index()?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();

    let mut contents = format!("tree {tree}\n");
    if let Some(id) = &parent {
        writeln!(&mut contents, "parent {id}").expect("writing to a String cannot fail");
    }
    let message = message.trim_end_matches('\n');
    writeln!(
        &mut contents,
        "author {IDENTITY} {time} +0000\ncommitter {IDENTITY} {time} +0000\n\n{message}"
    )
    .expect("writing to a String cannot fail");

    let encoded = object::encode(Kind::Commit, contents.as_bytes());
    let id = object::object_id(&encoded);
    store::write(&id, &encoded)?;
    refs::init()?;
    refs::update(&target, parent.as_deref(), &id)?;
    Ok(id)
}

pub(crate) fn log(output: &mut impl Write) -> io::Result<()> {
    let mut next = refs::read(&refs::head_target()?)?;
    let mut visited = HashSet::new();
    while let Some(id) = next {
        let encoded = store::read(&id)?;
        let commit = parse(&encoded)?;
        if !visited.insert(id.clone()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "cycle in commit history",
            ));
        }
        let subject = commit.message.lines().next().unwrap_or("");
        writeln!(output, "{id} {subject}")?;
        next = commit.parent.map(str::to_owned);
    }
    Ok(())
}
