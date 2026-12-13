use std::io;

use crate::{checkout, commit, refs};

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
            return Err(io::Error::other(
                "cannot fast-forward: histories have diverged",
            ));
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
