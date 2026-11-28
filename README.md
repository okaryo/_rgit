# rgit

rgit is a small Git implementation in Rust for learning how a local version
control system stores snapshots, tracks history, and combines changes.

## Learning goals

- Store and retrieve objects by content-derived IDs, and understand the roles
  of object encoding, hashing, and compression.
- Model files, directory snapshots, and history with Blob, Tree, and Commit
  objects. Follow parent links through the commit DAG.
- Explain how the working tree, Index, and HEAD relate when staging and
  committing changes.
- Use refs to track branch tips, compare snapshots, and combine changes using
  a common ancestor.

## Scope

The project focuses on local repositories with regular files and directories.
It targets Git-compatible SHA-1 loose objects so their IDs and contents can be
compared with Git. The Index uses a simple project-specific format.

General Git interoperability, packfiles, remote protocols, and exact CLI
parity are outside the initial scope.

## Run

Use a Rust toolchain with Cargo and Rust 2024 edition support.

```sh
cargo run -- hash-object README.md
cargo test
```

`hash-object <file>` prints the SHA-1 Blob ID for the file's raw bytes.
The first learning milestone is to save a Blob and read its bytes back by
object ID. See [ROADMAP.md](ROADMAP.md) for experiments and milestone status.
