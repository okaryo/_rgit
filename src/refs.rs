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

pub(crate) fn init() -> io::Result<()> {
    fs::create_dir_all(".rgit/refs/heads")?;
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
    let target = head
        .trim_end_matches(['\r', '\n'])
        .strip_prefix("ref: ")
        .filter(|target| {
            target.strip_prefix("refs/heads/").is_some_and(|branch| {
                !matches!(branch, "" | "." | "..")
                    && !branch.ends_with(".lock")
                    && branch.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')
                    })
            })
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid symbolic HEAD"))?;
    Ok(Path::new(METADATA).join(target))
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
            return Err(io::Error::other("branch tip changed. Retry the commit"));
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
