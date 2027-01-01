# Tree mirror

```sh
ken run examples/tree_mirror/tree_mirror.ken -- SOURCE DEST WORK
```

Run from a scoped working directory with three unrelated, nonempty relative
paths. The program rejects dot and parent segments; none of the paths can be
a prefix of another. `SOURCE` must exist; `DEST` may be absent. `WORK` must
not exist. A non-terminal stdin can supply newline-separated relative
exclusion paths, up to 4096 bytes. A path and its descendants are excluded;
matching destination entries are pruned, also beneath a refused path.
Terminal stdin supplies no exclusions.

Both walks must finish before the program mutates the filesystem. The root
has depth zero. Directories at depth 64 are not opened, and each open
directory gets at most 64 batch reads, including the final end marker. On
either limit the program reports the budget and path, exits 4, and leaves the
tree unchanged. It never reconciles against a partial listing.

The program mirrors the source entries below `DEST`. It stages files under
`WORK/staging`, copies through positioned I/O, and uses a read-only file
mapping for a file of at least 4096 bytes. Host buffer and mapping limits still
apply. It sets length, syncs, sets mode, and verifies the staged length before
renaming; it verifies each published file by rereading its size and checksum.
It applies directory modes last. On completion it removes the empty staging
directory and leaves `WORK/MANIFEST`, with one line per plan action and a
checksum on each copy line. Stdout reports counts by action kind.

| Exit | Meaning |
| --- | --- |
| 0 | Mirrored without refusals. |
| 1 | Mirrored admissible entries; refused entries are reported on stderr and in the manifest, and the destination at and beneath each refused path is left unchanged. |
| 2 | Invalid arguments, exclusions, or `WORK`. |
| 3 | A walk or operation failed. No rollback is attempted. |
| 4 | Exhausted walk budget, unclean destination, or duplicate paths; no filesystem mutation. |

The example also builds with `ken native-build`, and the executable takes the
same arguments. On the profile the tests use, it has room for 44 directories
side by side or a chain of 36; 1,600 files in one directory still fit. On a
larger tree it prints a line such as `ken native trap: capacity exhausted:
invocation nodes: limit 65536, requested 65537` on stderr and ends by SIGABRT,
which a shell reports as 134. It may have begun to write `DEST` by then. Use the
interpreter for more.

Source symlinks are not opened, even when they point inside the scope. A
destination containing a symlink or other non-regular entry is refused before
mutation. The pure plan and pointwise model live in
[`Capability.Filesystem.TreeMirror`](../../catalog/packages/Capability/Filesystem/TreeMirror.ken.md).
That model does not establish filesystem executability or crash durability;
those are separate from the plan-level claims.
