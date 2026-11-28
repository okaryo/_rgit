use std::{fmt::Write, io};

use sha1::{Digest, Sha1};

fn header(length: usize) -> String {
    format!("blob {length}\0")
}

pub(crate) fn encode(contents: &[u8]) -> Vec<u8> {
    let mut encoded = header(contents.len()).into_bytes();
    encoded.extend_from_slice(contents);
    encoded
}

pub(crate) fn decode(encoded: &[u8]) -> io::Result<&[u8]> {
    let separator = encoded
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Blob header"))?;

    let (stored_header, contents) = encoded.split_at(separator + 1);
    if stored_header != header(contents.len()).as_bytes() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid Blob type or length",
        ));
    }
    Ok(contents)
}

pub(crate) fn object_id(encoded: &[u8]) -> String {
    let digest = Sha1::digest(encoded);
    let mut id = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut id, "{byte:02x}").expect("writing to a String cannot fail");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::{decode, encode, object_id};

    #[test]
    fn encodes_byte_length_and_preserves_binary_contents() {
        assert_eq!(encode(b"\xc3\xa9\0\xff"), b"blob 4\0\xc3\xa9\0\xff");
    }

    #[test]
    fn matches_git_for_hello_with_a_newline() {
        assert_eq!(
            object_id(&encode(b"hello\n")),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }

    #[test]
    fn rejects_a_header_that_disagrees_with_the_blob() {
        assert!(decode(b"blob 6\0hello").is_err());
        assert!(decode(b"tree 5\0hello").is_err());
    }
}
