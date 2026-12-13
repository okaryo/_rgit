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
Blob's raw bytes to standard output. For a Tree ID, `cat-file` lists that
directory's entries. For a Commit ID, it prints the commit payload. Run storage
commands from the directory where you ran `init`.

`rgit add <file>` stores the file's current bytes as a Blob and records its
ID and path in `.rgit/index`. Each call stages one existing regular file,
specified as a UTF-8 path relative to the repository root. The Index uses
one line per entry, with the ID followed by a space and the path. Spaces
within paths are supported. Paths containing line breaks and symbolic links
are outside the current scope.

`rgit write-tree` writes Tree objects for the staged directory structure and
prints the root Tree ID. Inspect it with `rgit cat-file "$(rgit write-tree)"`.
Tree entries use a fixed non-executable mode for regular files.

`rgit commit -m <message>` saves the staged snapshot as a Commit, advances
the branch named by `.rgit/HEAD`, and prints the Commit ID. New repositories
start on `main`. Commits use the built-in identity `rgit <rgit@example.invalid>`
and a UTC timestamp. `rgit log` follows first-parent IDs from the current branch
tip and prints the ID and first line of each message, newest first.

`rgit status` prints a two-column change code before each path. The first
column compares the current commit with the Index. The second compares the
Index with the working file. The codes `A`, `M`, and `D` mean added, modified,
and deleted. The code `??` identifies an untracked file. The command scans
regular files and directories using the same path scope as `add`.

`rgit branch <name>` creates a branch at the current Commit. `rgit branch`
lists branches and marks the current branch with `*`. Branch names are
single components such as `feature` or `topic-one`.

`rgit switch <name>` restores the target branch's snapshot in the working
tree and Index, then updates `HEAD` to select that branch. Switching between
branches requires a clean Index and working tree. Untracked regular files
also count as working-tree changes.

`rgit diff <before> <after>` compares two saved snapshots. Each endpoint can
be a branch name, `HEAD`, a full Commit ID, or a full Tree ID. The output lists
added (`A`), modified (`M`), and deleted (`D`) files by path.

`rgit merge <branch>` fast-forwards when the current tip is an ancestor of
the incoming tip. For diverged histories with one merge base, it compares
file paths and Blob IDs against that base and saves a Commit with both tips
as parents when the changes combine. Both operations update the current
ref, Index, and working tree and require a clean checkout. An already
integrated branch reports `Already up to date.`

The merge operates on whole files. On a conflict it reports the affected
paths and stops before writing the merged snapshot or updating refs.

See [ROADMAP.md](ROADMAP.md) for experiments and milestone status.
