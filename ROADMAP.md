# rgit Learning Roadmap

## Learning goal

Build a small local version control system in Rust and explain how immutable
objects, the Index, and movable refs work together to record snapshots and
combine histories.

## Milestones

| Milestone | Observable behavior | Status |
| --- | --- | --- |
| Blob round trip | Store file bytes as a Blob, read them back by object ID, and observe that identical contents share an ID. Compare the ID and payload with Git. | Complete |
| Staged snapshots and history | Use `add`, `commit`, `log`, and `status` to record staged contents, follow parent links, and distinguish staged edits from unstaged edits. | Complete |
| Branches and merges | Switch between branches, compare snapshots, and demonstrate a fast-forward, a divergent merge, and a conflict. | Complete |

## Learning path

Each theme contains one or more learning units. A milestone is complete when
its behavior is observable and the learner can explain the mechanism.

### 1. Loose objects

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Blob identity | Which bytes give a Blob its ID? | Encode a Blob with the Git type-and-length header and hash the uncompressed bytes. Compare small fixtures with Git's `hash-object`. | Two files with different paths and identical bytes have the same ID. Changing a byte changes that fixture's ID. |
| Storage | How does an object ID lead back to the original bytes? | Add minimal `init` and `cat-file` behavior, and extend `hash-object` with a write option. Store one zlib-compressed object under its ID in `.rgit/objects` and read it back. | A separate invocation retrieves the exact bytes, including a non-text fixture. Writing the same Blob twice leaves one stored object. Git can read the object in a disposable SHA-1 Git repository. |

#### Blob identity experiment

`hash-object` reads the file as bytes. The Blob encoding is
`blob <byte-length>\0<contents>`, where `\0` is a single zero byte. The ID is the
hexadecimal SHA-1 digest of this whole byte sequence. A filename enters the
object model later as an entry in a Tree.

In a disposable directory, `hash-object` matched `git hash-object --stdin` for
each input below.

| File | Raw contents | SHA-1 Blob ID |
| --- | --- | --- |
| `a.txt`, `b.txt` | `hello\n` | `ce013625030ba8dba906f756967f9e9ca394464a` |
| `edit.txt` | `hellO\n` | `4b32b59cf6f008703c95a6d2284f027e6ef86b54` |
| `binary.dat` | Hex bytes `c3 a9 00 ff` | `6f6327bfee65291fa71856299bb2f598397e8f6b` |
| `empty.dat` | Zero bytes | `e69de29bb2d1d6434b8b29ae775ad8c2e48c5391` |

**Blob identity unit complete.** The learner explained that renaming a file
preserves the bytes passed to SHA-1, and that removing the trailing newline
changes the encoding from `blob 6\0hello\n` to `blob 5\0hello`. The CLI reproduced
both results. The newline-free input yielded
`b6fc4c620b67d95f953a5c1c1230aaab5db5a1b0`.

#### Blob storage experiment

`hash-object -w` hashes the encoded Blob before compressing it with zlib.
The first two hexadecimal characters of the ID form the subdirectory name
under `.rgit/objects`, and the remaining 38 form the filename. `cat-file`
reconstructs the path from the full ID, decompresses the file, and writes the
payload after validating the Blob header.

The binary bytes `c3 a9 00 ff` round-tripped through two separate CLI
invocations. Saving the same bytes from multiple paths left one file at
`.rgit/objects/6f/6327bfee65291fa71856299bb2f598397e8f6b`. Decompressing that
file yielded the `blob 4\0` header followed by the four original bytes.
A disposable SHA-1 Git repository read the same loose object with
`git cat-file blob <id>`. rgit also read an empty loose Blob written by Git.

**Blob storage unit complete.** The learner explained that compression level
leaves the ID unchanged because SHA-1 is computed on the uncompressed Blob.
The storage path comes from that ID. In two disposable stores, zlib levels
1 and 9 produced files of 306 and 130 bytes for the same Blob containing
10,000 copies of `hello\n`. Both files used the same ID-derived path relative
to their stores, and `cat-file` recovered the same 60,000-byte payload.

### 2. Staged snapshots and history

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Index | What does `add` capture? | Stage a file as a path-to-Blob-ID entry in a simple persisted Index, then edit the file. | Reading the Index after the edit still identifies the staged bytes. |
| Trees | How do Blob IDs describe a directory snapshot? | Build nested Trees from Index entries and serialize each Tree in a fixed entry order. | Reordering input entries yields the same root Tree ID. Editing one file changes its Blob and the containing Tree IDs while preserving an untouched sibling subtree's ID. |
| Commits and refs | How does a snapshot become part of a history? | Write a Commit pointing to a root Tree and its parent, then update the initial branch ref through HEAD. Follow parent links with `log`. | Two commits share any unchanged objects. The second names the first as its parent. An edit made after `add` stays outside the new snapshot until it is staged. |
| Status | Which snapshots reveal staged and unstaged edits? | Compare HEAD with the Index and compare the Index with the working tree. Stage one edit and then edit the same file again. | `status` shows that path as both staged and unstaged. |

#### Index experiment

`add` stores the Blob first, then records one line of the form `<id> <path>`
in `.rgit/index`. It loads existing entries and updates the entry for the
selected path. The Index uses a project-specific text format.

In a fresh disposable repository, stage `A`, then write `B` to the same path.

```sh
rgit init
printf 'A\n' > draft.txt
rgit add draft.txt
printf 'B\n' > draft.txt
cat .rgit/index
rgit cat-file "$(cut -d ' ' -f 1 .rgit/index)"
```

`cat-file` prints `A`. Adding `draft.txt` again updates its entry to the ID
for `B`. Entries for unrelated paths are preserved.

**Index unit complete.** The learner explained that the Index points to the
contents captured by the most recent `add` for that path. In a disposable
repository, staging `A`, staging `B`, and then editing the working file to
`C` left the Index pointing to the Blob for `B`. Reading that Blob with
`cat-file` returned `B` while the working file contained `C`.

#### Tree experiment

`write-tree` groups Index paths into directories and writes the deepest Trees
first, so each parent can record its child Tree IDs. Each binary entry contains
its mode, a space, the name within that directory, a zero byte, and the raw
20-byte SHA-1 ID. Entries use Git's byte ordering, which treats a directory
name as though it ended with a slash. Regular files use mode `100644`.

A disposable repository contained `src/nested/main.rs`, `docs/guide file.md`,
`src.md`, and `z.txt`. Editing `src/nested/main.rs` kept the root ID unchanged
until the edit was staged. Staging the edit and writing the Tree then created
one Blob and three Trees for `src/nested`, `src`, and the root. The `docs` Tree
kept its ID. Reversing the Index records left the root ID unchanged in the
CLI test.

The empty and populated Tree IDs matched `git write-tree` in a disposable
SHA-1 Git repository. The decompressed Tree payloads also matched Git's.

**Tree unit complete.** The learner explained that renaming `docs/guide.txt`
to `docs/intro.txt` preserves the Blob ID, and that the changed entry gives
the `docs` Tree a new ID, which in turn changes the root Tree ID. The CLI
comparison confirmed those results and showed that the `src` Tree also
kept its ID.

#### Commit and ref experiment

`commit -m` saves the root Tree from the Index and records its ID in the
Commit's `tree` line. It adds a `parent` line when the branch has a tip.
`.rgit/HEAD` is a symbolic ref containing `ref: refs/heads/main`. The file
`.rgit/refs/heads/main` holds the tip ID and advances after the new Commit
object has been saved. `log` starts at that ID and follows the first parent.

In a disposable repository, the first commit captured `A`. After staging
`B` and editing the working file to `C`, the second commit still captured
`B`. Its `parent` line named the first commit, and `log` displayed the
second commit followed by the first. A disposable SHA-1 Git repository read
both loose Commit objects and reproduced their IDs and history.

**Commit and ref unit complete.** The learner explained that a working-file
edit after the first commit leaves the Index unchanged until the next `add`.
In the CLI experiment, both commits referenced the same root Tree. The first
commit had no `parent` line, and the second named the first as its parent.

#### Status experiment

`status` reads the current Commit's Tree as a map of paths to Blob IDs.
For each path, the left column compares the committed ID with the Index
entry. The right column compares the Index entry with the ID computed from
the working file. A missing entry represents an addition or deletion,
depending on which side it is missing from. Working paths outside the
Index are reported as untracked.

A CLI test committed `A`, staged `B`, and then wrote `C` to the same path.
The output was `MM docs/draft.txt`. The first `M` came from comparing `A` with
`B`, and the second came from comparing `B` with `C`. Removing the working file
produced `MD docs/draft.txt`. A disposable repository also verified that
`status` leaves metadata unchanged.

**Status unit complete.** The learner explained that with `A` committed,
`B` staged, and the working file restored to `A`, the left column compares
`A` with `B` and the right column compares `B` with `A`. A disposable
repository reproduced the predicted output, `MM draft.txt`.

### 3. Branches and snapshot differences

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Branches | How can two names track different histories? | Create a second ref at the same commit, switch between refs with a clean working tree, and commit on one branch. | Creating a branch leaves the object count unchanged. Committing moves the selected ref. Switching back restores the other branch's snapshot. |
| File-level diff | How can two Trees reveal which paths changed? | Compare paths and Blob IDs across two snapshots containing an addition, an edit, and a deletion. | The diff identifies each added, modified, and deleted path. |

#### Branch experiment

Starting with a commit on `main`, `branch feature` created
`.rgit/refs/heads/feature` with the same Commit ID and the object count
stayed the same. After switching to `feature`, a second commit advanced
that ref. The `main` ref continued to point to the first commit.

Switching back to `main` restored its version of the edited file, removed
a file tracked only on `feature`, and returned a clean status. Switching
to `feature` restored both of its files. The tests also checked that
an unstaged edit blocks a switch and that a failed Index update restores
the original working file and retains the original HEAD and Index.

**Branch unit complete.** The learner explained that after switching back
to `main`, the next commit `C` takes `A` as its parent and advances `main`.
A disposable repository confirmed that both `B` and `C` name `A` as their
parent, with `main` pointing to `C` and `feature` pointing to `B`.

#### File-level diff experiment

`diff <before> <after>` resolves both endpoints to Trees and reads each
snapshot as a map from paths to Blob IDs. A path present only in the later
snapshot is added (`A`). A path present only in the earlier snapshot is
deleted (`D`). A path present in both with different IDs is modified
(`M`). Identical entries produce no output.

A CLI test compared two branches and found an added file, a deleted file,
and one modified binary file in a subdirectory. The same comparison worked
with Commit IDs, Tree IDs, or `HEAD`. Reversing the endpoints exchanged the
addition and deletion. Editing a working file after the commits left the
comparison of the saved snapshots unchanged.

**File-level diff unit complete.** After comparing a path change with a
content edit, the learner explained that the same path with different Blob
IDs is marked `M`. The CLI reported `A` for `docs/new.txt` and `D` for
`docs/old.txt` when those paths shared a Blob across snapshots. Editing the
contents of `docs/old.txt` in place produced `M` for that path.

### 4. Ancestry and merge

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Fast-forward | When can a merge reuse an existing commit as the new branch tip? | Walk parent links to determine whether the current tip is an ancestor of the incoming tip. | In the fast-forward case, the ref advances and the checkout reflects the incoming snapshot. No merge commit is created. |
| Three-way merge | How does a common ancestor tell us which side changed a path? | Use a fixture with one merge base and compare its Tree with the two tip Trees path by path. | Changes to separate files combine into a commit with two parents. Incompatible edits to the same path produce a conflict while the branch tip stays at its original commit. |

#### Fast-forward experiment

`merge <branch>` walks the incoming Commit's parent links to check whether
it already contains the current branch tip. If it does, the command checks
out the incoming snapshot and updates the current branch ref to an existing
Commit ID. The incoming branch name stays independent of that ref.

The CLI test started with `main` at `A` and `feature` at `C`, whose history was
`A` → `B` → `C`. Merging `feature` advanced `main` to `C`, restored the Index
and working files for `C`, and preserved the object count. Distinct commits
on diverged branches yielded an error even when their Tree IDs matched.

**Fast-forward unit complete.** The learner traced the parent chain from
`C` through `B` to `A` and recognized that a branch at `A` was already
integrated. The CLI returned `Already up to date.` with exit code 0,
with `main` at `C` and `feature` at `A`.

#### Three-way merge experiment

`merge` gathers the shared ancestors and selects the single merge base.
It compares the base, current branch, and incoming branch by path. When
both tips agree, their result wins. When one tip agrees with the base,
the other tip's change wins. A missing path represents an absent file,
so the same rules cover additions and deletions.

The CLI test edited `left.txt` on `main` and `right.txt` on `feature`, and
both branches added the same new file. The merge kept both edits and one
copy of the added file. The new Commit recorded the previous `main` tip
first and the `feature` tip second. A second merge of `feature` reported
`Already up to date.` because ancestry traversal reached the second parent.

When the branches supplied different contents for the same changed file,
the command reported the conflicting path while preserving the current ref,
Index, and working files. Disposable repositories also checked file and
directory collisions and the rejection of multiple merge bases.

**Three-way merge unit complete.** The learner identified a conflict when
`main` deletes a path and `feature` edits that same path relative to their
merge base. In a disposable repository, a staged deletion prepared directly
in the Index reproduced `merge conflict: draft.txt` and preserved both tips,
the current Index, and the working tree.

## Optional follow-ups

- Compute and display line-level diffs for text files.
- Merge independent line edits within one file, then explore recording
  unresolved conflicts in the Index.
- Explore multiple merge bases, rename detection, and object packing.
- Examine how lock files and atomic writes protect local repository metadata.
