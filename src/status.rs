use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Write},
    path::Path,
};

use crate::{commit, index, object, tree};

fn working_paths(directory: &Path, prefix: &str, paths: &mut BTreeSet<String>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| !name.contains(['\r', '\n'])) else {
            continue;
        };
        if prefix.is_empty() && name.eq_ignore_ascii_case(".rgit") {
            continue;
        }

        let path = format!("{prefix}{name}");
        let kind = entry.file_type()?;
        if kind.is_dir() {
            working_paths(&entry.path(), &format!("{path}/"), paths)?;
        } else if kind.is_file() {
            paths.insert(path);
        }
    }
    Ok(())
}

pub(crate) fn show(output: &mut impl Write) -> io::Result<()> {
    let head = match commit::head_tree()? {
        Some(id) => tree::snapshot(&id)?,
        None => BTreeMap::new(),
    };
    let index = index::read()?;
    compare(&head, &index, output)?;
    Ok(())
}

pub(crate) fn compare(
    head: &BTreeMap<String, String>,
    index: &BTreeMap<String, String>,
    output: &mut impl Write,
) -> io::Result<bool> {
    let mut changed = false;
    let mut working = BTreeSet::new();
    working_paths(Path::new("."), "", &mut working)?;

    let tracked: BTreeSet<_> = head.keys().chain(index.keys()).collect();
    for path in tracked {
        let staged = match (head.get(path), index.get(path)) {
            (None, Some(_)) => 'A',
            (Some(_), None) => 'D',
            (Some(before), Some(after)) if before != after => 'M',
            _ => ' ',
        };
        let unstaged = match index.get(path) {
            None => ' ',
            Some(_) if !working.contains(path) => 'D',
            Some(id) => {
                let encoded = object::read_blob(Path::new(path))?;
                if object::object_id(&encoded) == *id {
                    ' '
                } else {
                    'M'
                }
            }
        };
        if staged != ' ' || unstaged != ' ' {
            writeln!(output, "{staged}{unstaged} {path}")?;
            changed = true;
        }
    }

    for path in working {
        if !index.contains_key(&path) {
            writeln!(output, "?? {path}")?;
            changed = true;
        }
    }
    Ok(changed)
}
