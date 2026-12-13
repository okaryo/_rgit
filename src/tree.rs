use std::{
    collections::{BTreeMap, btree_map::Entry},
    io::{self, Write},
};

use crate::{
    index,
    object::{self, Kind},
    store,
};

const FILE_MODE: &str = "100644";
const DIRECTORY_MODE: &str = "40000";

#[derive(Default)]
struct Directory<'a> {
    entries: BTreeMap<&'a str, Node<'a>>,
}

enum Node<'a> {
    File(&'a str),
    Directory(Directory<'a>),
}

fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..") && !name.contains(['/', '\0', '\r', '\n'])
}

fn invalid_entry() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid tree entry")
}

impl<'a> Directory<'a> {
    fn insert(&mut self, path: &'a str, id: &'a str) -> io::Result<()> {
        let mut directory = self;
        let mut parts = path.split('/').peekable();
        while let Some(name) = parts.next() {
            if !valid_name(name) {
                return Err(invalid_entry());
            }
            let entry = directory.entries.entry(name);
            if parts.peek().is_none() {
                let Entry::Vacant(entry) = entry else {
                    return Err(invalid_entry());
                };
                entry.insert(Node::File(id));
                break;
            }
            let Node::Directory(child) =
                entry.or_insert_with(|| Node::Directory(Directory::default()))
            else {
                return Err(invalid_entry());
            };
            directory = child;
        }
        Ok(())
    }

    fn write(&self) -> io::Result<String> {
        let mut entries: Vec<_> = self.entries.iter().collect();
        // Git compares a directory name as though it ended with a slash.
        entries.sort_unstable_by(|(left_name, left), (right_name, right)| {
            left_name
                .bytes()
                .chain(matches!(left, Node::Directory(_)).then_some(b'/'))
                .cmp(
                    right_name
                        .bytes()
                        .chain(matches!(right, Node::Directory(_)).then_some(b'/')),
                )
        });

        let mut contents = Vec::new();
        for (name, node) in entries {
            let (mode, id) = match node {
                Node::File(id) => (FILE_MODE, object::binary_id(id)?),
                Node::Directory(child) => (DIRECTORY_MODE, object::binary_id(&child.write()?)?),
            };
            write!(&mut contents, "{mode} {name}\0")?;
            contents.extend_from_slice(&id);
        }

        let encoded = object::encode(Kind::Tree, &contents);
        let id = object::object_id(&encoded);
        store::write(&id, &encoded)?;
        Ok(id)
    }
}

pub(crate) fn write_index() -> io::Result<String> {
    let entries = index::read()?;
    write_snapshot(&entries)
}

pub(crate) fn write_snapshot(entries: &BTreeMap<String, String>) -> io::Result<String> {
    let mut root = Directory::default();
    for (path, id) in entries {
        if !store::contains(id)? {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing object {id} for {path}"),
            ));
        }
        root.insert(path, id)?;
    }
    root.write()
}

struct StoredEntry<'a> {
    name: &'a str,
    kind: Kind,
    id: String,
}

fn next_entry<'a>(contents: &mut &'a [u8]) -> io::Result<StoredEntry<'a>> {
    let separator = contents
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(invalid_entry)?;
    let entry = str::from_utf8(&contents[..separator]).map_err(|_| invalid_entry())?;
    let (mode, name) = entry
        .split_once(' ')
        .filter(|(_, name)| valid_name(name))
        .ok_or_else(invalid_entry)?;
    let kind = match mode {
        FILE_MODE => Kind::Blob,
        DIRECTORY_MODE => Kind::Tree,
        _ => return Err(invalid_entry()),
    };
    let (id, remaining) = contents[separator + 1..]
        .split_at_checked(object::ID_SIZE)
        .ok_or_else(invalid_entry)?;
    *contents = remaining;
    Ok(StoredEntry {
        name,
        kind,
        id: object::hex_id(id),
    })
}

pub(crate) fn describe(mut contents: &[u8], output: &mut impl Write) -> io::Result<()> {
    while !contents.is_empty() {
        let StoredEntry { name, kind, id } = next_entry(&mut contents)?;
        let mode = if kind == Kind::Tree {
            "040000"
        } else {
            FILE_MODE
        };
        writeln!(output, "{mode} {} {id}\t{name}", kind.name())?;
    }
    Ok(())
}

fn collect_snapshot(
    id: &str,
    prefix: &str,
    files: &mut BTreeMap<String, String>,
) -> io::Result<()> {
    let encoded = store::read(id)?;
    let (kind, mut contents) = object::decode(&encoded)?;
    if kind != Kind::Tree || object::object_id(&encoded) != id {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid tree object {id}"),
        ));
    }

    while !contents.is_empty() {
        let entry = next_entry(&mut contents)?;
        let path = format!("{prefix}{}", entry.name);
        if entry.kind == Kind::Tree {
            collect_snapshot(&entry.id, &format!("{path}/"), files)?;
        } else {
            files.insert(path, entry.id);
        }
    }
    Ok(())
}

pub(crate) fn snapshot(id: &str) -> io::Result<BTreeMap<String, String>> {
    let mut files = BTreeMap::new();
    collect_snapshot(id, "", &mut files)?;
    Ok(files)
}
