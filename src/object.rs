use std::{fmt::Write, fs, io, path::Path};

use sha1::{Digest, Sha1};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Blob,
    Tree,
    Commit,
}

impl Kind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Blob => "blob",
            Self::Tree => "tree",
            Self::Commit => "commit",
        }
    }
}

fn header(kind: Kind, length: usize) -> String {
    format!("{} {length}\0", kind.name())
}

pub(crate) fn encode(kind: Kind, contents: &[u8]) -> Vec<u8> {
    let mut encoded = header(kind, contents.len()).into_bytes();
    encoded.extend_from_slice(contents);
    encoded
}

pub(crate) fn read_blob(path: &Path) -> io::Result<Vec<u8>> {
    let contents = fs::read(path)
        .map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))?;
    Ok(encode(Kind::Blob, &contents))
}

pub(crate) fn decode(encoded: &[u8]) -> io::Result<(Kind, &[u8])> {
    let separator = encoded
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing object header"))?;

    let (stored_header, contents) = encoded.split_at(separator + 1);
    let kind = [Kind::Blob, Kind::Tree, Kind::Commit]
        .into_iter()
        .find(|&kind| stored_header == header(kind, contents.len()).as_bytes())
        .ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "invalid object type or length")
        })?;
    Ok((kind, contents))
}

pub(crate) const ID_SIZE: usize = 20;

pub(crate) fn object_id(encoded: &[u8]) -> String {
    hex_id(&Sha1::digest(encoded))
}

pub(crate) fn hex_id(bytes: &[u8]) -> String {
    let mut id = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut id, "{byte:02x}").expect("writing to a String cannot fail");
    }
    id
}

pub(crate) fn is_object_id(id: &str) -> bool {
    id.len() == ID_SIZE * 2
        && id
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn binary_id(id: &str) -> io::Result<[u8; ID_SIZE]> {
    if !is_object_id(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a 40-character lowercase hexadecimal object ID",
        ));
    }

    let mut bytes = [0; ID_SIZE];
    for (index, byte) in bytes.iter_mut().enumerate() {
        let start = index * 2;
        *byte = u8::from_str_radix(&id[start..start + 2], 16).expect("validated hexadecimal ID");
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::{Kind, decode, encode, object_id};

    #[test]
    fn encodes_byte_length_and_preserves_binary_contents() {
        assert_eq!(
            encode(Kind::Blob, b"\xc3\xa9\0\xff"),
            b"blob 4\0\xc3\xa9\0\xff"
        );
    }

    #[test]
    fn matches_git_for_hello_with_a_newline() {
        assert_eq!(
            object_id(&encode(Kind::Blob, b"hello\n")),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn rejects_a_bad_length_or_unknown_type() {
        assert!(decode(b"blob 6\0hello").is_err());
        assert!(decode(b"unknown 5\0hello").is_err());
    }
}
