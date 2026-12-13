use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};

use crate::{checkout, commit, refs, tree};

fn combine(
    base: &BTreeMap<String, String>,
    ours: &BTreeMap<String, String>,
    theirs: &BTreeMap<String, String>,
) -> io::Result<BTreeMap<String, String>> {
    let paths: BTreeSet<_> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    let mut merged = BTreeMap::new();
    let mut conflicts = BTreeSet::new();
    for path in paths {
        let (base, ours, theirs) = (base.get(path), ours.get(path), theirs.get(path));
        let selected = if ours == theirs {
            ours
        } else if ours == base {
            theirs
        } else if theirs == base {
            ours
        } else {
            conflicts.insert(path.as_str());
            continue;
        };
        if let Some(id) = selected {
            merged.insert(path.clone(), id.clone());
        }
    }

    // A path cannot be both a file and the parent directory of a file.
    for path in merged.keys() {
        for (offset, _) in path.match_indices('/') {
            let parent = &path[..offset];
            if merged.contains_key(parent) {
                conflicts.insert(parent);
                conflicts.insert(path);
            }
        }
    }

    if !conflicts.is_empty() {
        let paths: Vec<_> = conflicts.into_iter().collect();
        return Err(io::Error::other(format!(
            "merge conflict: {}",
            paths.join(", ")
        )));
    }
    Ok(merged)
}

fn merge_diverged(
    current_ref: &Path,
    current: &str,
    incoming: &str,
    incoming_tree: &str,
    name: &str,
) -> io::Result<&'static str> {
    let base = commit::merge_base(current, incoming)?;
    let base_files = tree::snapshot(&commit::tree_id(&base)?)?;
    let ours = tree::snapshot(&commit::tree_id(current)?)?;
    let theirs = tree::snapshot(incoming_tree)?;
    let merged = combine(&base_files, &ours, &theirs)?;
    checkout::restore_snapshot(&ours, &merged, "merge", || {
        let tree = tree::write_snapshot(&merged)?;
        let message = format!("Merge branch '{name}'");
        let id = commit::write(&tree, &[current, incoming], &message)?;
        refs::update(current_ref, Some(current), &id)
    })?;
    Ok("Merge commit created.")
}

pub(crate) fn run(name: &str) -> io::Result<&'static str> {
    let current_ref = refs::head_target()?;
    let current = refs::read(&current_ref)?;
    let incoming = refs::read(&refs::branch_target(name)?)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("branch {name} has no commit"),
        )
    })?;
    let incoming_tree = commit::tree_id(&incoming)?;

    let current_tree = if let Some(id) = &current {
        if commit::is_ancestor(&incoming, id)? {
            return Ok("Already up to date.");
        }
        if !commit::is_ancestor(id, &incoming)? {
            return merge_diverged(&current_ref, id, &incoming, &incoming_tree, name);
        }
        Some(commit::tree_id(id)?)
    } else {
        None
    };

    checkout::restore(current_tree.as_deref(), &incoming_tree, "merge", || {
        refs::update(&current_ref, current.as_deref(), &incoming)
    })?;
    Ok("Fast-forward")
}
