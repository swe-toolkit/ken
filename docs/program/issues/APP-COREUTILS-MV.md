---
id: APP-COREUTILS-MV
title: "Add mv: rename files and directories one operand at a time, refusing what would lose data. First tool whose only write is a rename"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-SYSTEM-IO-ERROR-TEXT]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, filesystem slot. Steward measured GNU mv 9.7 here, LC_ALL=C, 2026-12-23. Steward-framed 2026-12-23."
---

# mv

## Objective

A new literate tool, `examples/mv/mv.ken.md`, that moves its operands as GNU
`mv` does when source and destination are on one filesystem.

## Fixed inputs (GNU coreutils 9.7, `LC_ALL=C`)

**Packages.** `rename_file` and `file_metadata` come from
`Capability.Filesystem.Authority`, the reasons from
`Capability.System.ErrorText`, quoting from `Data.Text.ShellEscape`.
`file_metadata` reports a symbolic link itself; `rename_file` refuses one, as
source or destination. No new host operation is needed.

**Command line.** `mv [-fnvT] [-t DIR] SOURCE... DEST`, with `--force`,
`--no-clobber`, `--verbose`, `--no-target-directory` and
`--target-directory=DIR`. `--` ends the options.

**The fixture.** Files `a`, `b`, `sub/a`, `d/c`, `d/full/z`, `e/x/l`, `full/k/f` and
`ro/r`; `ro` has mode 555; `hard` is a hard link to `a`; `sym` links to `a` and
`ld` to `d`.

| command | result |
|---|---|
| `mv a z`, `mv a b`, `mv a d`, `mv a d/` | moved; `b` replaced; into `d` |
| `mv d z`, `mv e d`, `mv e/x/ z` | the directory moves |
| `mv a b d`, `mv -t d a b` | both into `d` |
| `mv -v a b d` | `renamed 'a' -> 'd/a'`, `renamed 'b' -> 'd/b'` on stdout |
| `mv -n a b`, `mv -nv a b` | nothing moved, nothing printed, exit 0 |
| `mv -vt d a nofile b` | `a` and `b` move, one error between them, exit 1 |

**Errors**, each `mv: ` and exit 1. No refused source moves:

| command | text |
|---|---|
| `mv nofile z` | `cannot stat 'nofile': No such file or directory` |
| `mv a b/z` | `cannot stat 'b/z': Not a directory` |
| `mv a a`, `mv a ./a`, `mv a hard` | `'a' and 'hard' are the same file` |
| `mv d b` | `cannot overwrite non-directory 'b' with directory 'd'` |
| `mv -T a d` | `cannot overwrite directory 'd' with non-directory 'a'` |
| `mv full d` | `cannot overwrite 'd/full': Directory not empty` |
| `mv d d/n`, `mv d d` | `cannot move 'd' to a subdirectory of itself, 'd/n'` |
| `mv a z/` | `cannot move 'a' to 'z/': Not a directory` |
| `mv a nodir/z` | `cannot move 'a' to 'nodir/z': No such file or directory` |
| `mv ro/r z`, `mv a ro` | `cannot move 'ro/r' to 'z': Permission denied` |
| `mv a b z` | `target 'z': No such file or directory` |
| `mv -t nodir a` | `target directory 'nodir': No such file or directory` |
| `mv a sub/a d` | `will not overwrite just-created 'd/a' with 'sub/a'`; `a` has moved |

With GNU's `Try` line after them: `missing file operand`, `missing destination
file operand after 'a'`, `extra operand 'c'` (`-T a b c`) and `unrecognized
option '--bogus'`.

**Divergences to state**, each with its own row:

- A move to another filesystem is refused with the system's reason. GNU copies
  the file and removes the original.
- `-b`, `-i`, `-u`, `-S`, `--backup` and `--exchange` are refused by name,
  exit 1, before anything moves.
- Without `-f`, GNU asks before replacing a file it cannot write when its input
  is a terminal. Say what this tool does.
- **Symbolic links.** `mv sym z` prints `cannot move 'sym' to 'z': Capability
  denied`, exit 1, and nothing moves. GNU moves the link. A link as the
  destination is refused by the tool itself, so that a later host repair
  (`RT-SYMLINK-LANE`) cannot make `mv a ld` replace a link to a directory.
- Paths stay inside the working directory, as in the other file tools.

If a fixed input is false on the landed base, stop and report the mismatch;
do not build around it.

## Acceptance

- **AC-1.** Every row matches GNU's files, stdout, stderr and exit in
  `ken run`. Expected bytes are recorded constants; no test runs `mv`.
- **AC-2.** No row loses data: after each error row, every file has its old
  bytes. The literate file says which checks can be overtaken by another
  process, `-n` first of all, and what is lost then.
- **AC-3.** One native build is tried with `mv a z`. If it builds, its output
  is a row. If it is refused, the literate file records the diagnostic, and the
  refusal does not block this package.
- **AC-4.** Mutations, each red on a named row and green on restore: drop the
  same-file check; drop the check for a name already moved into the directory;
  stop at the first failed source. The new test has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop

- A row needs a new host operation or a change to a package.

Checks: 4 fired: both operations are exported by the package named, and
`tree_mirror` calls `rename_file`. 8 fired: `mv a hard` separates comparing
files from comparing paths, since a rename between two links to one file
succeeds and does nothing.
