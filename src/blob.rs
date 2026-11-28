use std::fmt::Write;

use sha1::{Digest, Sha1};

fn encode(contents: &[u8]) -> Vec<u8> {
    let mut encoded = format!("blob {}\0", contents.len()).into_bytes();
    encoded.extend_from_slice(contents);
    encoded
}

pub(crate) fn object_id(contents: &[u8]) -> String {
    let digest = Sha1::digest(encode(contents));
    let mut id = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut id, "{byte:02x}").expect("writing to a String cannot fail");
    }
    id
}

#[cfg(test)]
mod tests {
    use super::{encode, object_id};

    #[test]
    fn encodes_byte_length_and_preserves_binary_contents() {
        assert_eq!(encode(b"\xc3\xa9\0\xff"), b"blob 4\0\xc3\xa9\0\xff");
    }

    #[test]
    fn matches_git_for_hello_with_a_newline() {
        assert_eq!(
            object_id(b"hello\n"),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
    }
}
