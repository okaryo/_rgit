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

#[test]
fn branches_share_a_starting_commit_and_switch_restores_the_selected_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let draft = root.join("draft.txt");
    let metadata = root.join(".rgit");
    rgit(root, &["init"]);
    fs::write(&draft, b"Main\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    let first = rgit(root, &["commit", "-m", "Main"]);

    let object_count = || {
        fs::read_dir(metadata.join("objects"))
            .unwrap()
            .map(|shard| fs::read_dir(shard.unwrap().path()).unwrap().count())
            .sum::<usize>()
    };
    let before = object_count();
    rgit(root, &["branch", "feature"]);
    assert_eq!(object_count(), before);
    assert_eq!(
        fs::read(metadata.join("refs/heads/feature")).unwrap(),
        first
    );
    assert_eq!(rgit(root, &["branch"]), b"  feature\n* main\n");
    rgit(root, &["switch", "feature"]);
    assert_eq!(rgit(root, &["branch"]), b"* feature\n  main\n");

    fs::write(&draft, b"Feature\n").unwrap();
    fs::create_dir(root.join("docs")).unwrap();
    fs::write(root.join("docs/feature.txt"), b"Notes\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    rgit(root, &["add", "docs/feature.txt"]);
    let second = rgit(root, &["commit", "-m", "Feature"]);
    assert_eq!(
        fs::read(metadata.join("refs/heads/feature")).unwrap(),
        second
    );
    assert_eq!(fs::read(metadata.join("refs/heads/main")).unwrap(), first);

    rgit(root, &["switch", "main"]);
    assert_eq!(fs::read(&draft).unwrap(), b"Main\n");
    assert!(!root.join("docs/feature.txt").exists());
    assert!(rgit(root, &["status"]).is_empty());
    assert!(rgit(root, &["log"]).starts_with(first.trim_ascii_end()));

    rgit(root, &["switch", "feature"]);
    assert_eq!(fs::read(&draft).unwrap(), b"Feature\n");
    assert_eq!(fs::read(root.join("docs/feature.txt")).unwrap(), b"Notes\n");
    assert!(rgit(root, &["status"]).is_empty());
}

#[test]
fn switch_preserves_work_when_blocked_or_when_the_index_update_fails() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let file = root.join("draft.txt");
    let metadata = root.join(".rgit");
    rgit(root, &["init"]);
    fs::write(&file, b"Main\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    rgit(root, &["commit", "-m", "Main"]);
    rgit(root, &["branch", "feature"]);
    rgit(root, &["switch", "feature"]);
    fs::write(&file, b"Feature\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    rgit(root, &["commit", "-m", "Feature"]);
    rgit(root, &["switch", "main"]);

    let index = fs::read(metadata.join("index")).unwrap();
    let head = fs::read(metadata.join("HEAD")).unwrap();
    let switch = || {
        Command::new(env!("CARGO_BIN_EXE_rgit"))
            .current_dir(root)
            .args(["switch", "feature"])
            .output()
            .unwrap()
    };
    fs::write(&file, b"Unsaved\n").unwrap();
    let blocked = switch();
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("clean working tree"));
    assert_eq!(fs::read(&file).unwrap(), b"Unsaved\n");

    fs::write(&file, b"Main\n").unwrap();
    fs::write(metadata.join("index.lock"), b"held").unwrap();
    let failed = switch();
    assert!(!failed.status.success());
    assert_eq!(fs::read(&file).unwrap(), b"Main\n");
    assert_eq!(fs::read(metadata.join("index")).unwrap(), index);
    assert_eq!(fs::read(metadata.join("HEAD")).unwrap(), head);
    assert_eq!(fs::read(metadata.join("index.lock")).unwrap(), b"held");
    assert!(!metadata.join("worktree.lock").exists());
}

#[test]
fn diff_lists_added_modified_and_deleted_paths_between_snapshots() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    rgit(root, &["init"]);
    rgit(root, &["commit", "-m", "Empty"]);
    rgit(root, &["branch", "after"]);

    let stage = |path: &str, contents: &[u8]| {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents).unwrap();
        rgit(root, &["add", path]);
    };

    stage("deleted.txt", b"deleted\n");
    stage("docs/modified.dat", b"before\0");
    stage("docs/shared.txt", b"shared\n");
    let left_tree = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    let left = String::from_utf8(rgit(root, &["commit", "-m", "Before"])).unwrap();
    rgit(root, &["switch", "after"]);

    stage("added.txt", b"added\n");
    stage("docs/modified.dat", b"after\0");
    stage("docs/shared.txt", b"shared\n");
    let right_tree = String::from_utf8(rgit(root, &["write-tree"])).unwrap();
    let right = String::from_utf8(rgit(root, &["commit", "-m", "After"])).unwrap();
    fs::write(root.join("docs/shared.txt"), b"unstaged\n").unwrap();

    let expected = b"A\tadded.txt\nD\tdeleted.txt\nM\tdocs/modified.dat\n";
    assert_eq!(rgit(root, &["diff", "main", "after"]), expected);
    assert_eq!(rgit(root, &["diff", left.trim_end(), "HEAD"]), expected);
    assert_eq!(
        rgit(root, &["diff", left_tree.trim_end(), right_tree.trim_end()]),
        expected
    );
    assert_eq!(
        rgit(root, &["diff", right.trim_end(), left.trim_end()]),
        b"D\tadded.txt\nA\tdeleted.txt\nM\tdocs/modified.dat\n"
    );
    assert!(rgit(root, &["diff", "after", "HEAD"]).is_empty());
}

#[test]
fn merge_fast_forwards_to_an_existing_commit_and_restores_its_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let metadata = root.join(".rgit");
    let file = root.join("draft.txt");
    rgit(root, &["init"]);
    fs::write(&file, b"First\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    let first = rgit(root, &["commit", "-m", "First"]);
    rgit(root, &["branch", "feature"]);
    rgit(root, &["switch", "feature"]);
    fs::write(&file, b"Second\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    rgit(root, &["commit", "-m", "Second"]);
    fs::write(&file, b"Third\n").unwrap();
    rgit(root, &["add", "draft.txt"]);
    let third = rgit(root, &["commit", "-m", "Third"]);
    let history = rgit(root, &["log"]);
    rgit(root, &["switch", "main"]);
    assert_eq!(fs::read(&file).unwrap(), b"First\n");
    assert_eq!(fs::read(metadata.join("refs/heads/main")).unwrap(), first);

    let object_count = || {
        fs::read_dir(metadata.join("objects"))
            .unwrap()
            .map(|shard| fs::read_dir(shard.unwrap().path()).unwrap().count())
            .sum::<usize>()
    };
    let before = object_count();
    assert_eq!(rgit(root, &["merge", "feature"]), b"Fast-forward\n");
    assert_eq!(object_count(), before);
    assert_eq!(fs::read(&file).unwrap(), b"Third\n");
    assert_eq!(
        fs::read(metadata.join("HEAD")).unwrap(),
        b"ref: refs/heads/main\n"
    );
    assert_eq!(fs::read(metadata.join("refs/heads/main")).unwrap(), third);
    assert_eq!(
        fs::read(metadata.join("refs/heads/feature")).unwrap(),
        third
    );
    assert_eq!(rgit(root, &["log"]), history);
    assert!(rgit(root, &["status"]).is_empty());
    assert_eq!(rgit(root, &["merge", "feature"]), b"Already up to date.\n");
}

#[test]
fn merge_combines_changes_relative_to_the_closest_common_ancestor() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let metadata = root.join(".rgit");
    let stage = |path: &str, contents: &[u8]| {
        fs::write(root.join(path), contents).unwrap();
        rgit(root, &["add", path]);
    };
    rgit(root, &["init"]);
    stage("left.txt", b"Root left\n");
    stage("right.txt", b"Root right\n");
    rgit(root, &["commit", "-m", "Root"]);
    stage("left.txt", b"Base left\n");
    stage("right.txt", b"Base right\n");
    rgit(root, &["commit", "-m", "Base"]);
    rgit(root, &["branch", "feature"]);

    rgit(root, &["switch", "feature"]);
    stage("right.txt", b"Feature right\n");
    stage("shared.txt", b"Same addition\n");
    let feature = String::from_utf8(rgit(root, &["commit", "-m", "Feature"])).unwrap();
    let feature = feature.trim_end();
    rgit(root, &["switch", "main"]);
    stage("left.txt", b"Main left\n");
    stage("shared.txt", b"Same addition\n");
    let main = String::from_utf8(rgit(root, &["commit", "-m", "Main"])).unwrap();
    let main = main.trim_end();

    assert_eq!(
        rgit(root, &["merge", "feature"]),
        b"Merge commit created.\n"
    );
    let tip = fs::read_to_string(metadata.join("refs/heads/main")).unwrap();
    let tip = tip.trim_end();
    assert_ne!(tip, main);
    assert_ne!(tip, feature);
    let contents = String::from_utf8(rgit(root, &["cat-file", tip])).unwrap();
    let parents: Vec<_> = contents
        .lines()
        .filter_map(|line| line.strip_prefix("parent "))
        .collect();
    assert_eq!(parents, [main, feature]);
    assert_eq!(fs::read(root.join("left.txt")).unwrap(), b"Main left\n");
    assert_eq!(
        fs::read(root.join("right.txt")).unwrap(),
        b"Feature right\n"
    );
    assert_eq!(
        fs::read(root.join("shared.txt")).unwrap(),
        b"Same addition\n"
    );
    assert_eq!(
        fs::read_to_string(metadata.join("refs/heads/feature")).unwrap(),
        format!("{feature}\n")
    );
    assert!(rgit(root, &["status"]).is_empty());
    assert_eq!(rgit(root, &["merge", "feature"]), b"Already up to date.\n");
}

#[test]
fn merge_reports_conflicting_paths_before_updating_the_checkout() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let metadata = root.join(".rgit");
    let stage = |path: &str, contents: &[u8]| {
        fs::write(root.join(path), contents).unwrap();
        rgit(root, &["add", path]);
    };
    rgit(root, &["init"]);
    stage("draft.txt", b"Base\n");
    stage("notes.txt", b"Base notes\n");
    rgit(root, &["commit", "-m", "Base"]);
    rgit(root, &["branch", "feature"]);
    rgit(root, &["switch", "feature"]);
    stage("draft.txt", b"Feature draft\n");
    stage("notes.txt", b"Feature notes\n");
    rgit(root, &["commit", "-m", "Feature"]);
    rgit(root, &["switch", "main"]);
    stage("draft.txt", b"Main draft\n");
    let main = rgit(root, &["commit", "-m", "Main"]);
    let index = fs::read(metadata.join("index")).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_rgit"))
        .current_dir(root)
        .args(["merge", "feature"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(output.stderr, b"rgit: merge conflict: draft.txt\n");
    assert_eq!(fs::read(metadata.join("refs/heads/main")).unwrap(), main);
    assert_eq!(fs::read(metadata.join("index")).unwrap(), index);
    assert_eq!(fs::read(root.join("draft.txt")).unwrap(), b"Main draft\n");
    assert_eq!(fs::read(root.join("notes.txt")).unwrap(), b"Base notes\n");
    assert!(rgit(root, &["status"]).is_empty());
}
