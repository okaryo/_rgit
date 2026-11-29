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
cargo build
cargo test
```

Run the following commands in a disposable directory with `rgit` on your PATH
or replace `rgit` with the absolute path to `target/debug/rgit` from the source
directory.

```sh
rgit init
printf 'hello\n' > hello.txt
id=$(rgit hash-object -w hello.txt)
rgit cat-file "$id"
```

`init` creates `.rgit/objects` in the current directory. `hash-object <file>`
prints the SHA-1 Blob ID. The `-w` flag also writes the zlib-compressed loose
object. `cat-file <id>` takes the full lowercase hexadecimal ID and writes the
Blob's raw bytes to standard output. Run storage commands from the directory
where you ran `init`.

`rgit add <file>` stores the file's current bytes as a Blob and records its
ID and path in `.rgit/index`. Each call stages one existing regular file,
specified as a UTF-8 path relative to the repository root. The Index uses
one line per entry, with the ID followed by a space and the path. Spaces
within paths are supported. Paths containing line breaks and symbolic links
are outside the current scope.

See [ROADMAP.md](ROADMAP.md) for experiments and milestone status.
