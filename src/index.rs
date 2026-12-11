use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

use crate::object;

const INDEX: &str = ".rgit/index";
const LOCK: &str = ".rgit/index.lock";

pub(crate) fn working_file(path: &Path) -> io::Result<String> {
    let mut parts = Vec::new();

    for component in path.components() {
        let name = match component {
            Component::CurDir => continue,
            Component::Normal(name) => name,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "expected a repository-relative path without parent components",
                ));
            }
        };
        let name = name
            .to_str()
            .filter(|name| !name.contains(['\r', '\n']))
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Index paths must be UTF-8 without line breaks",
                )
            })?;
        if parts.is_empty() && name.eq_ignore_ascii_case(".rgit") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot stage repository metadata",
            ));
        }
        parts.push(name);
    }

    let mut current = PathBuf::new();
    for part in &parts {
        current.push(part);
        if fs::symlink_metadata(&current)
            .map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", current.display()))
            })?
            .file_type()
            .is_symlink()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{}: cannot stage a symbolic link", current.display()),
            ));
        }
    }
    if !current.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{}: expected a regular file", path.display()),
        ));
    }

    Ok(parts.join("/"))
}

pub(crate) fn read() -> io::Result<BTreeMap<String, String>> {
    let contents = match fs::read_to_string(INDEX) {
        Ok(contents) => contents,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(error) => return Err(error),
    };

    let mut entries = BTreeMap::new();
    for (line_number, line) in contents.lines().enumerate() {
        let (id, path) = line
            .split_once(' ')
            .filter(|(id, path)| object::is_object_id(id) && !path.is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid Index entry on line {}", line_number + 1),
                )
            })?;
        entries.insert(path.to_owned(), id.to_owned());
    }
    Ok(entries)
}

fn publish(mut lock: File, entries: &BTreeMap<String, String>) -> io::Result<()> {
    for (path, id) in entries {
        writeln!(lock, "{id} {path}")?;
    }
    drop(lock);
    fs::rename(LOCK, INDEX)
}

fn with_lock(operation: impl FnOnce(File) -> io::Result<()>) -> io::Result<()> {
    let lock = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(LOCK)
        .map_err(|error| io::Error::new(error.kind(), format!("cannot lock Index: {error}")))?;

    let result = operation(lock);
    if result.is_err() {
        let _ = fs::remove_file(LOCK);
    }
    result
}

pub(crate) fn stage(path: String, id: String) -> io::Result<()> {
    with_lock(|lock| {
        let mut entries = read()?;
        let child_prefix = format!("{path}/");
        // A snapshot cannot contain both a regular file and entries beneath it.
        for (offset, _) in path.match_indices('/') {
            entries.remove(&path[..offset]);
        }
        entries.retain(|existing, _| !existing.starts_with(&child_prefix));
        entries.insert(path, id);
        publish(lock, &entries)
    })
}

pub(crate) fn replace(entries: &BTreeMap<String, String>) -> io::Result<()> {
    with_lock(|lock| publish(lock, entries))
}
