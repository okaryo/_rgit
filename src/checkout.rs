use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Component, Path, PathBuf},
};

use tempfile::TempDir;

use crate::{index, object, status, store, tree};

fn parent_paths(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(offset, _)| &path[..offset])
}

fn validate_path(path: &str) -> io::Result<()> {
    let mut components = Path::new(path).components();
    let valid = path.split('/').enumerate().all(|(index, part)| {
        !(index == 0 && part.eq_ignore_ascii_case(".rgit"))
            && matches!(components.next(), Some(Component::Normal(name)) if name == part)
    });
    if !valid || components.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("cannot check out path {path}"),
        ));
    }
    Ok(())
}

enum Undo {
    RestoreFile { backup: PathBuf, path: PathBuf },
    RemoveFile(PathBuf),
    RestoreDirectory(PathBuf),
    RemoveDirectory(PathBuf),
}

impl Undo {
    fn apply(self) -> io::Result<()> {
        match self {
            Self::RestoreFile { backup, path } => fs::hard_link(&backup, &path).map_err(|error| {
                io::Error::other(format!(
                    "cannot restore {} from {}: {error}",
                    path.display(),
                    backup.display()
                ))
            }),
            Self::RemoveFile(path) => fs::remove_file(path),
            Self::RestoreDirectory(path) => fs::create_dir(path),
            Self::RemoveDirectory(path) => fs::remove_dir(path),
        }
    }
}

struct Checkout {
    scratch: TempDir,
    undo: Vec<Undo>,
}

impl Checkout {
    fn apply(
        &mut self,
        before: &BTreeMap<String, String>,
        after: &BTreeMap<String, String>,
    ) -> io::Result<()> {
        let mut prepared = Vec::new();
        for (path, id) in after {
            validate_path(path)?;
            if before.get(path) == Some(id) {
                continue;
            }
            let encoded = store::read(id)?;
            let (kind, contents) = object::decode(&encoded)?;
            if kind != object::Kind::Blob || object::object_id(&encoded) != *id {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("invalid blob {id} for {path}"),
                ));
            }
            let staged = self.scratch.path().join(format!("new-{}", prepared.len()));
            fs::write(&staged, contents)?;
            prepared.push((path, staged));
        }

        let required_dirs: BTreeSet<_> = after.keys().flat_map(|path| parent_paths(path)).collect();
        let mut old_dirs = BTreeSet::new();
        for (path, id) in before {
            validate_path(path)?;
            if after.get(path) == Some(id) {
                continue;
            }
            let backup = self.scratch.path().join(format!("old-{}", self.undo.len()));
            fs::rename(path, &backup)?;
            self.undo.push(Undo::RestoreFile {
                backup,
                path: PathBuf::from(path),
            });
            old_dirs.extend(parent_paths(path));
        }

        for path in old_dirs
            .into_iter()
            .rev()
            .filter(|path| !required_dirs.contains(path))
        {
            match fs::remove_dir(path) {
                Ok(()) => self.undo.push(Undo::RestoreDirectory(PathBuf::from(path))),
                Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => {}
                Err(error) => return Err(error),
            }
        }

        for (path, staged) in prepared {
            for directory in parent_paths(path) {
                match fs::symlink_metadata(directory) {
                    Ok(metadata) if metadata.is_dir() => {}
                    Ok(_) => {
                        return Err(io::Error::other(format!(
                            "checkout would overwrite {directory}"
                        )));
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        fs::create_dir(directory)?;
                        self.undo
                            .push(Undo::RemoveDirectory(PathBuf::from(directory)));
                    }
                    Err(error) => return Err(error),
                }
            }
            // Linking a completed file fails if the destination already exists.
            fs::hard_link(staged, path).map_err(|error| {
                io::Error::new(error.kind(), format!("cannot write {path}: {error}"))
            })?;
            self.undo.push(Undo::RemoveFile(PathBuf::from(path)));
        }
        Ok(())
    }

    fn rollback(self, cause: io::Error) -> io::Error {
        let mut failures = Vec::new();
        for undo in self.undo.into_iter().rev() {
            if let Err(error) = undo.apply() {
                failures.push(error.to_string());
            }
        }
        if failures.is_empty() {
            return cause;
        }
        let backup = self.scratch.keep();
        io::Error::other(format!(
            "{cause}. Could not fully restore the working tree: {}. Backups are in {}",
            failures.join(", "),
            backup.display(),
        ))
    }
}

pub(crate) fn restore(
    before_tree: Option<&str>,
    after_tree: &str,
    operation: &str,
    publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let previous = match before_tree {
        Some(id) => tree::snapshot(id)?,
        None => BTreeMap::new(),
    };
    let next = tree::snapshot(after_tree)?;
    restore_snapshot(&previous, &next, operation, publish)
}

pub(crate) fn restore_snapshot(
    previous: &BTreeMap<String, String>,
    next: &BTreeMap<String, String>,
    operation: &str,
    publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let staged = index::read()?;
    if status::compare(previous, &staged, &mut io::sink())? {
        return Err(io::Error::other(format!(
            "{operation} requires a clean working tree and Index"
        )));
    }
    let mut checkout = Checkout {
        scratch: tempfile::tempdir_in(".rgit")?,
        undo: Vec::new(),
    };
    let result = (|| {
        checkout.apply(previous, next)?;
        index::replace(next)?;
        if let Err(error) = publish() {
            if let Err(restore) = index::replace(&staged) {
                return Err(io::Error::other(format!(
                    "{error}. Could not restore Index: {restore}"
                )));
            }
            return Err(error);
        }
        Ok(())
    })();
    result.map_err(|error| checkout.rollback(error))
}
