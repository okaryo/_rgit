use std::{fs, path::Path, process::Command};

fn rgit(directory: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new(env!("CARGO_BIN_EXE_rgit"))
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn round_trips_a_binary_blob_by_id_and_reuses_the_loose_object() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let contents = b"\xc3\xa9\0\xff";
    fs::write(root.join("a.dat"), contents).unwrap();
    fs::write(root.join("b.dat"), contents).unwrap();

    rgit(root, &["init"]);
    let hashed = rgit(root, &["hash-object", "a.dat"]);
    let objects = root.join(".rgit/objects");
    assert_eq!(fs::read_dir(&objects).unwrap().count(), 0);

    let stored = rgit(root, &["hash-object", "-w", "a.dat"]);
    assert_eq!(stored, hashed);
    let id = str::from_utf8(&stored).unwrap().trim_end();
    let (prefix, filename) = id.split_at(2);
    let shard = objects.join(prefix);
    assert!(shard.join(filename).is_file());

    let duplicate = rgit(root, &["hash-object", "-w", "b.dat"]);
    assert_eq!(duplicate, stored);
    assert_eq!(fs::read_dir(&shard).unwrap().count(), 1);
    assert_eq!(rgit(root, &["cat-file", id]), contents);
}

#[test]
fn add_keeps_the_staged_blob_until_the_file_is_added_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::create_dir(root.join("notes")).unwrap();
    let path = "notes/draft one.txt";
    let index = root.join(".rgit/index");
    fs::write(root.join(path), b"A\n").unwrap();
    fs::write(root.join("other.txt"), b"other\n").unwrap();
    rgit(root, &["init"]);

    let id = rgit(root, &["hash-object", path]);
    let staged = str::from_utf8(&id).unwrap().trim_end();
    rgit(root, &["add", "./notes/draft one.txt"]);
    assert_eq!(
        fs::read_to_string(&index).unwrap(),
        format!("{staged} {path}\n")
    );

    fs::write(root.join(path), b"B\n").unwrap();
    assert_eq!(
        fs::read_to_string(&index).unwrap(),
        format!("{staged} {path}\n")
    );
    assert_eq!(rgit(root, &["cat-file", staged]), b"A\n");

    rgit(root, &["add", "other.txt"]);
    rgit(root, &["add", path]);
    let id = rgit(root, &["hash-object", path]);
    let updated = str::from_utf8(&id).unwrap().trim_end();
    let id = rgit(root, &["hash-object", "other.txt"]);
    let other = str::from_utf8(&id).unwrap().trim_end();
    assert_ne!(staged, updated);
    assert_eq!(rgit(root, &["cat-file", updated]), b"B\n");
    assert_eq!(
        fs::read_to_string(&index).unwrap(),
        format!("{updated} {path}\n{other} other.txt\n")
    );
}
