mod blob;
mod store;

use std::{
    env,
    ffi::OsStr,
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

const USAGE: &str = "Usage:
  rgit init
  rgit hash-object [-w] <file>
  rgit cat-file <id>";

fn hash_object(path: &Path, write: bool) -> io::Result<()> {
    let contents = fs::read(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    let encoded = blob::encode(&contents);
    let id = blob::object_id(&encoded);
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
    io::stdout().lock().write_all(blob::decode(&encoded)?)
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
        (Some("init"), None, None, None) => store::init(),
        (Some("hash-object"), Some(path), None, None) if path != "-w" => {
            hash_object(Path::new(&path), false)
        }
        (Some("hash-object"), Some(flag), Some(path), None) if flag == "-w" => {
            hash_object(Path::new(&path), true)
        }
        (Some("cat-file"), Some(id), None, None) => cat_file(&id),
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
