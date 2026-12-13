use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
};

use crate::{checkout, commit, refs};

pub(crate) fn list(output: &mut impl Write) -> io::Result<()> {
    let current = refs::head_target()?;
    let directory = match fs::read_dir(refs::BRANCHES) {
        Ok(directory) => directory,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut names = BTreeSet::new();
    for entry in directory {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Ok(name) = entry.file_name().into_string()
            && refs::branch_target(&name).is_ok()
        {
            names.insert(name);
        }
    }
    for name in names {
        let marker = if refs::branch_target(&name)? == current {
            '*'
        } else {
            ' '
        };
        writeln!(output, "{marker} {name}")?;
    }
    Ok(())
}

pub(crate) fn create(name: &str) -> io::Result<()> {
    let target = refs::branch_target(name)?;
    let tip = refs::read(&refs::head_target()?)?
        .ok_or_else(|| io::Error::other("create a commit before creating a branch"))?;
    if target.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("branch {name} already exists"),
        ));
    }
    refs::update(&target, None, &tip)
}

pub(crate) fn switch(name: &str) -> io::Result<()> {
    let current = refs::head_target()?;
    let target = refs::branch_target(name)?;
    let tip = refs::read(&target)?.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("branch {name} has no commit"),
        )
    })?;
    if target == current {
        return Ok(());
    }

    let previous = refs::read(&current)?
        .map(|id| commit::tree_id(&id))
        .transpose()?;
    let next = commit::tree_id(&tip)?;
    checkout::restore(previous.as_deref(), &next, "switch", || {
        refs::set_head(name)
    })
}
