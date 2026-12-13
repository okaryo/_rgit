mod branch;
mod checkout;
mod commit;
mod diff;
mod index;
mod merge;
mod object;
mod refs;
mod status;
mod store;
mod tree;

use std::{
    env,
    ffi::OsStr,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

const USAGE: &str = "Usage:
  rgit init
  rgit hash-object [-w] <file>
  rgit cat-file <id>
  rgit add <file>
  rgit write-tree
  rgit commit -m <message>
  rgit log
  rgit status
  rgit branch [<name>]
  rgit switch <name>
  rgit diff <before> <after>
  rgit merge <branch>";

fn hash_object(path: &Path, write: bool) -> io::Result<()> {
    let encoded = object::read_blob(path)?;
    let id = object::object_id(&encoded);
    if write {
        store::write(&id, &encoded)?;
    }
    writeln!(io::stdout().lock(), "{id}")
}

fn cat_file(id: &OsStr) -> io::Result<()> {
    let id = id
        .to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid object ID"))?;
    let encoded = store::read(id)?;
    let (kind, contents) = object::decode(&encoded)?;
    let mut output = io::stdout().lock();
    match kind {
        object::Kind::Blob | object::Kind::Commit => output.write_all(contents),
        object::Kind::Tree => tree::describe(contents, &mut output),
    }
}

fn add(path: &Path) -> io::Result<()> {
    let path = index::working_file(path)?;
    let encoded = object::read_blob(Path::new(&path))?;
    let id = object::object_id(&encoded);
    store::write(&id, &encoded)?;
    index::stage(path, id)
}

fn run() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let Some(command) = args.next() else {
        return writeln!(
            io::stdout().lock(),
            "rgit: a small Git implementation for learning\n{USAGE}"
        );
    };

    match (command.to_str(), args.next(), args.next(), args.next()) {
        (Some("init"), None, None, None) => {
            store::init()?;
            refs::init()
        }
        (Some("hash-object"), Some(path), None, None) if path != "-w" => {
            hash_object(Path::new(&path), false)
        }
        (Some("hash-object"), Some(flag), Some(path), None) if flag == "-w" => {
            hash_object(Path::new(&path), true)
        }
        (Some("cat-file"), Some(id), None, None) => cat_file(&id),
        (Some("add"), Some(path), None, None) => refs::with_worktree_lock(|| add(Path::new(&path))),
        (Some("write-tree"), None, None, None) => {
            let id = tree::write_index()?;
            writeln!(io::stdout().lock(), "{id}")
        }
        (Some("commit"), Some(flag), Some(message), None) if flag == "-m" => {
            let message = message.to_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "commit message must be UTF-8")
            })?;
            let id = refs::with_worktree_lock(|| commit::create(message))?;
            writeln!(io::stdout().lock(), "{id}")
        }
        (Some("log"), None, None, None) => commit::log(&mut io::stdout().lock()),
        (Some("status"), None, None, None) => status::show(&mut io::stdout().lock()),
        (Some("branch"), None, None, None) => branch::list(&mut io::stdout().lock()),
        (Some("branch"), Some(name), None, None) => {
            let name = name.to_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid branch name")
            })?;
            refs::with_worktree_lock(|| branch::create(name))
        }
        (Some("switch"), Some(name), None, None) => {
            let name = name.to_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid branch name")
            })?;
            refs::with_worktree_lock(|| branch::switch(name))
        }
        (Some("diff"), Some(before), Some(after), None) => {
            let (Some(before), Some(after)) = (before.to_str(), after.to_str()) else {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "diff endpoints must be UTF-8",
                ));
            };
            diff::show(before, after, &mut io::stdout().lock())
        }
        (Some("merge"), Some(name), None, None) => {
            let name = name.to_str().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid branch name")
            })?;
            let result = refs::with_worktree_lock(|| merge::run(name))?;
            writeln!(io::stdout().lock(), "{result}")
        }
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE)),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rgit: {error}");
            ExitCode::FAILURE
        }
    }
}
