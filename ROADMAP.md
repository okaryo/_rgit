# rgit Learning Roadmap

## Learning goal

Build a small local version control system in Rust and explain how immutable
objects, the Index, and movable refs work together to record snapshots and
combine histories.

## Milestones

| Milestone | Observable behavior | Status |
| --- | --- | --- |
| Blob round trip | Store file bytes as a Blob, read them back by object ID, and observe that identical contents share an ID. Compare the ID and payload with Git. | In progress |
| Staged snapshots and history | Use `add`, `commit`, `log`, and `status` to record staged contents, follow parent links, and distinguish staged edits from unstaged edits. | Planned |
| Branches and merges | Switch between branches, compare snapshots, and demonstrate a fast-forward, a divergent merge, and a conflict. | Planned |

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

### 2. Staged snapshots and history

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Index | What does `add` capture? | Stage a file as a path-to-Blob-ID entry in a simple persisted Index, then edit the file. | Reading the Index after the edit still identifies the staged bytes. |
| Trees | How do Blob IDs describe a directory snapshot? | Build nested Trees from Index entries and serialize each Tree in a fixed entry order. | Reordering input entries yields the same root Tree ID. Editing one file changes its Blob and the containing Tree IDs while preserving an untouched sibling subtree's ID. |
| Commits and refs | How does a snapshot become part of a history? | Write a Commit pointing to a root Tree and its parent, then update the initial branch ref through HEAD. Follow parent links with `log`. | Two commits share any unchanged objects. The second names the first as its parent. An edit made after `add` stays outside the new snapshot until it is staged. |
| Status | Which snapshots reveal staged and unstaged edits? | Compare HEAD with the Index and compare the Index with the working tree. Stage one edit and then edit the same file again. | `status` shows that path as both staged and unstaged. |

### 3. Branches and snapshot differences

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Branches | How can two names track different histories? | Create a second ref at the same commit, switch between refs with a clean working tree, and commit on one branch. | Creating a branch leaves the object count unchanged. Committing moves the selected ref. Switching back restores the other branch's snapshot. |
| File-level diff | How can two Trees reveal which paths changed? | Compare paths and Blob IDs across two snapshots containing an addition, an edit, and a deletion. | The diff identifies each added, modified, and deleted path. |

### 4. Ancestry and merge

| Unit | Question | Small experiment | Observable result |
| --- | --- | --- | --- |
| Fast-forward | When can a merge reuse an existing commit as the new branch tip? | Walk parent links to determine whether the current tip is an ancestor of the incoming tip. | In the fast-forward case, the ref advances and the checkout reflects the incoming snapshot. No merge commit is created. |
| Three-way merge | How does a common ancestor tell us which side changed a path? | Use a fixture with one merge base and compare its Tree with the two tip Trees path by path. | Changes to separate files combine into a commit with two parents. Incompatible edits to the same path produce a conflict while the branch tip stays at its original commit. |

## Optional follow-ups

- Compute and display line-level diffs for text files.
- Merge independent line edits within one file, then explore recording
  unresolved conflicts in the Index.
- Explore multiple merge bases, rename detection, and object packing.
- Examine how lock files and atomic writes protect local repository metadata.
