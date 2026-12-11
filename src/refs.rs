use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::{object, store};

const METADATA: &str = ".rgit";
const HEAD: &str = ".rgit/HEAD";
const DEFAULT_HEAD: &str = "ref: refs/heads/main\n";
pub(crate) const BRANCHES: &str = ".rgit/refs/heads";

pub(crate) fn branch_target(name: &str) -> io::Result<PathBuf> {
    if matches!(name, "" | "." | "..")
        || name.ends_with(".lock")
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid branch name",
        ));
    }
    Ok(Path::new(BRANCHES).join(name))
}

pub(crate) fn init() -> io::Result<()> {
    fs::create_dir_all(BRANCHES)?;
    if Path::new(HEAD).is_file() {
        return Ok(());
    }

    let mut temporary = NamedTempFile::new_in(METADATA)?;
    temporary.write_all(DEFAULT_HEAD.as_bytes())?;
    match temporary.persist_noclobber(HEAD) {
        Ok(_) => Ok(()),
        Err(error)
            if error.error.kind() == io::ErrorKind::AlreadyExists && Path::new(HEAD).is_file() =>
        {
            Ok(())
        }
        Err(error) => Err(error.error),
    }
}

pub(crate) fn head_target() -> io::Result<PathBuf> {
    let head = match fs::read_to_string(HEAD) {
        Ok(head) => head,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if !Path::new(store::OBJECTS_DIR).is_dir() {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "repository not found. Run rgit init first",
                ));
            }
            DEFAULT_HEAD.to_owned()
        }
        Err(error) => return Err(error),
    };
    let name = head
        .trim_end_matches(['\r', '\n'])
        .strip_prefix("ref: refs/heads/")
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid symbolic HEAD"))?;
    branch_target(name)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid symbolic HEAD"))
}

pub(crate) fn set_head(name: &str) -> io::Result<()> {
    let mut temporary = NamedTempFile::new_in(METADATA)?;
    writeln!(temporary, "ref: refs/heads/{name}")?;
    temporary.persist(HEAD).map_err(|error| error.error)?;
    Ok(())
}

pub(crate) fn with_worktree_lock<T>(operation: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    let lock_path = ".rgit/worktree.lock";
    let lock = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(lock_path)
        .map_err(|error| {
            let message = if error.kind() == io::ErrorKind::NotFound {
                "repository not found. Run rgit init first".to_owned()
            } else {
                format!("cannot lock working tree: {error}")
            };
            io::Error::new(error.kind(), message)
        })?;
    let result = operation();
    drop(lock);
    let cleanup = fs::remove_file(lock_path);
    let value = result?;
    cleanup?;
    Ok(value)
}

pub(crate) fn read(target: &Path) -> io::Result<Option<String>> {
    let current = match fs::read_to_string(target) {
        Ok(current) => current,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let id = current.trim_end_matches(['\r', '\n']);
    if !object::is_object_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid branch tip ID",
        ));
    }
    Ok(Some(id.to_owned()))
}

pub(crate) fn update(target: &Path, parent: Option<&str>, new_id: &str) -> io::Result<()> {
    let mut lock_path = target.as_os_str().to_os_string();
    lock_path.push(".lock");
    let mut lock = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)
        .map_err(|error| {
            io::Error::new(error.kind(), format!("cannot lock branch ref: {error}"))
        })?;

    let result = (|| {
        if read(target)?.as_deref() != parent {
            return Err(io::Error::other("branch tip changed. Retry the operation"));
        }
        writeln!(lock, "{new_id}")
    })();
    drop(lock);
    let result = result.and_then(|()| fs::rename(&lock_path, target));
    if result.is_err() {
        let _ = fs::remove_file(lock_path);
    }
    result
}
