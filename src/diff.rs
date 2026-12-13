use std::{
    collections::BTreeSet,
    io::{self, Write},
};

use crate::{commit, object, refs, store, tree};

pub(crate) fn change_code(before: Option<&String>, after: Option<&String>) -> char {
    match (before, after) {
        (None, Some(_)) => 'A',
        (Some(_), None) => 'D',
        (Some(before), Some(after)) if before != after => 'M',
        _ => ' ',
    }
}

fn resolve_tree(spec: &str) -> io::Result<String> {
    let id = if object::is_object_id(spec) {
        spec.to_owned()
    } else {
        let reference = if spec == "HEAD" {
            refs::head_target()?
        } else {
            refs::branch_target(spec)?
        };
        refs::read(&reference)?.ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, format!("{spec} has no commit"))
        })?
    };
    let encoded = store::read(&id)?;
    let (kind, contents) = object::decode(&encoded)?;
    match kind {
        object::Kind::Commit => Ok(commit::tree_from_body(contents)?.to_owned()),
        object::Kind::Tree => Ok(id),
        object::Kind::Blob => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{spec} is a blob. Expected a commit or tree"),
        )),
    }
}

pub(crate) fn show(before: &str, after: &str, output: &mut impl Write) -> io::Result<()> {
    let before = tree::snapshot(&resolve_tree(before)?)?;
    let after = tree::snapshot(&resolve_tree(after)?)?;
    let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    for path in paths {
        let code = change_code(before.get(path), after.get(path));
        if code != ' ' {
            writeln!(output, "{code}\t{path}")?;
        }
    }
    Ok(())
}
