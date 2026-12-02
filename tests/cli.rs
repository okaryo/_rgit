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

fn tree_entry(listing: &str, name: &str) -> String {
    listing
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .find(|(_, entry_name)| *entry_name == name)
        .unwrap()
        .0
        .split_whitespace()
        .last()
        .unwrap()
        .to_owned()
}

#[test]
fn write_tree_is_stable_and_shares_an_unchanged_directory() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    rgit(root, &["init"]);
    for (path, contents) in [
        ("src/main.rs", b"before\n".as_slice()),
        ("src.md", b"about src\n".as_slice()),
        ("docs/guide.txt", b"guide\n".as_slice()),
    ] {
        let absolute = root.join(path);
        fs::create_dir_all(absolute.parent().unwrap()).unwrap();
        fs::write(absolute, contents).unwrap();
        rgit(root, &["add", path]);
    }

    let before = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    let listing = String::from_utf8(rgit(root, &["cat-file", before.trim_end()])).unwrap();
    let names: Vec<_> = listing
        .lines()
        .map(|line| line.split_once('\t').unwrap().1)
        .collect();
    assert_eq!(names, ["docs", "src.md", "src"]);

    let index = root.join(".rgit/index");
    let reversed: String = fs::read_to_string(&index)
        .unwrap()
        .lines()
        .rev()
        .map(|line| format!("{line}\n"))
        .collect();
    fs::write(index, reversed).unwrap();
    assert_eq!(rgit(root, &["write-tree"]), before.as_bytes());

    fs::write(root.join("src/main.rs"), b"after\n").unwrap();
    assert_eq!(rgit(root, &["write-tree"]), before.as_bytes());
    rgit(root, &["add", "src/main.rs"]);
    let after = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    let updated = String::from_utf8(rgit(root, &["cat-file", after.trim_end()])).unwrap();
    assert_ne!(before, after);
    assert_ne!(tree_entry(&listing, "src"), tree_entry(&updated, "src"));
    assert_eq!(tree_entry(&listing, "docs"), tree_entry(&updated, "docs"));
}

#[test]
fn commit_saves_the_staged_tree_and_log_follows_the_parent() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let file = root.join("draft.txt");
    let tip = root.join(".rgit/refs/heads/main");
    rgit(root, &["init"]);
    assert_eq!(
        fs::read_to_string(root.join(".rgit/HEAD")).unwrap(),
        "ref: refs/heads/main\n"
    );
    assert!(!tip.exists());
    assert!(rgit(root, &["log"]).is_empty());

    fs::write(&file, b"A\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    let first_tree = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    fs::write(&file, b"B\n").unwrap();
    let first = String::from_utf8(rgit(root, &["commit", "-m", "First"])).unwrap();
    let first = first.trim_end();
    let first_commit = String::from_utf8(rgit(root, &["cat-file", first])).unwrap();
    assert!(first_commit.starts_with(&format!("tree {first_tree}author ")));

    rgit(root, &["add", "draft.txt"]);
    let second_tree = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    fs::write(&file, b"C\n").unwrap();
    let second = String::from_utf8(rgit(root, &["commit", "-m", "Second"])).unwrap();
    let second = second.trim_end();
    let second_commit = String::from_utf8(rgit(root, &["cat-file", second])).unwrap();
    assert!(second_commit.starts_with(&format!("tree {second_tree}parent {first}\n")));
    let listing = String::from_utf8(rgit(root, &["cat-file", second_tree.trim_end()])).unwrap();
    assert_eq!(
        rgit(root, &["cat-file", &tree_entry(&listing, "draft.txt")]),
        b"B\n"
    );

    rgit(root, &["init"]);
    assert_eq!(fs::read_to_string(tip).unwrap(), format!("{second}\n"));
    assert_eq!(
        rgit(root, &["log"]),
        format!("{second} Second\n{first} First\n").as_bytes()
    );
}

#[test]
fn status_compares_head_index_and_working_tree_separately() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    rgit(root, &["init"]);
    assert!(rgit(root, &["status"]).is_empty());

    fs::create_dir(root.join("docs")).unwrap();
    let path = "docs/draft.txt";
    let file = root.join(path);
    fs::write(&file, b"A\n").unwrap();
    assert_eq!(rgit(root, &["status"]), b"?? docs/draft.txt\n");
    rgit(root, &["add", path]);
    assert_eq!(rgit(root, &["status"]), b"A  docs/draft.txt\n");
    rgit(root, &["commit", "-m", "Draft"]);
    assert!(rgit(root, &["status"]).is_empty());

    fs::write(&file, b"B\n").unwrap();
    assert_eq!(rgit(root, &["status"]), b" M docs/draft.txt\n");
    rgit(root, &["add", path]);
    assert_eq!(rgit(root, &["status"]), b"M  docs/draft.txt\n");
    fs::write(&file, b"C\n").unwrap();
    assert_eq!(rgit(root, &["status"]), b"MM docs/draft.txt\n");
    fs::remove_file(file).unwrap();
    assert_eq!(rgit(root, &["status"]), b"MD docs/draft.txt\n");
}
