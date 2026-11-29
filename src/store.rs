use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use tempfile::NamedTempFile;

const OBJECTS_DIR: &str = ".rgit/objects";

pub(crate) fn init() -> io::Result<()> {
    fs::create_dir_all(OBJECTS_DIR)
}

pub(crate) fn is_object_id(id: &str) -> bool {
    id.len() == 40
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn object_path(id: &str) -> io::Result<PathBuf> {
    if !is_object_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a 40-character lowercase hexadecimal object ID",
        ));
    }

    let (directory, name) = id.split_at(2);
    Ok(Path::new(OBJECTS_DIR).join(directory).join(name))
}

pub(crate) fn write(id: &str, encoded: &[u8]) -> io::Result<()> {
    let path = object_path(id)?;
    if path.is_file() {
        return Ok(());
    }

    let directory = path.parent().expect("object path has a parent directory");
    match fs::create_dir(directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "object store not found. Run rgit init first",
            ));
        }
        Err(error) => return Err(error),
    }

    let mut temporary = NamedTempFile::new_in(directory)?;
    let mut encoder = ZlibEncoder::new(temporary.as_file_mut(), Compression::default());
    encoder.write_all(encoded)?;
    encoder.finish()?;

    match temporary.persist_noclobber(&path) {
        Ok(_) => Ok(()),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => {
            Ok(())
        }
        Err(error) => Err(error.error),
    }
}

pub(crate) fn read(id: &str) -> io::Result<Vec<u8>> {
    let mut encoded = Vec::new();
    let file = File::open(object_path(id)?).map_err(|error| {
        io::Error::new(error.kind(), format!("cannot read object {id}: {error}"))
    })?;
    ZlibDecoder::new(file).read_to_end(&mut encoded)?;
    Ok(encoded)
}
