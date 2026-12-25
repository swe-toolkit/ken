---
id: APP-COREUTILS-RM
title: "The rm client: remove files, and with -r whole directory trees, as GNU rm 9.7 does, without ever following a symbolic link"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [RT-SYMLINK-LANE, APP-COREUTILS-SHELL-QUOTE-ADOPTION]
blocks: []
github: null
origin: "Cycle 8, filesystem slot (operator 2026-12-18). Steward-framed 2026-12-24; GNU 9.7 measured the same day."
---

# The rm client

## Objective

A new tool, `examples/rm/rm.ken.md`, literate as `examples/mkdir/mkdir.ken.md`
is. With `LC_ALL=C`, `rm [-r] [-R] [-f] [-d] [-v] [--] FILE...` writes what GNU
`rm` 9.7 writes, exits as it does, and leaves the same files behind.

## Fixed inputs

- **Operations.** `remove_file` and `remove_directory` in
  `Capability.Filesystem.Authority`; `examples/tree_mirror` calls both.
  `examples/du` and `examples/ls` read directories. Quote names with
  `shell_escape_always_bytes`.
- **GNU's answers.** `/workspaces/ken/tmp/stw-rm-gnu/measure.sh DIR` prints 30
  cases, with what is left after each. It works only in new folders under `DIR`.
  Among them:

| Command | Message | Exit |
|---|---|---|
| `rm e`, a directory | `rm: cannot remove 'e': Is a directory` | 1 |
| `rm -d d`, not empty | `rm: cannot remove 'd': Directory not empty` | 1 |
| `rm -rv d` | `removed 'd/a'`, ..., `removed directory 'd'` | 0 |
| `rm -r .` | `rm: refusing to remove '.' or '..' directory: skipping '.'` | 1 |
| `rm -f no f/x` | none | 0 |
| `rm f no g` | reports `no`, removes `f` and `g` | 1 |
| `rm f/` | `rm: cannot remove 'f/': Not a directory` | 1 |

- A symbolic link is removed itself, dangling or not. `rm -r ld`, where `ld`
  links to a directory, removes the link and leaves the directory whole.
- **Order.** GNU removes a directory's entries in the order the host lists them.
  Compare `-v` output as a set of lines, with each directory after its contents.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- An absolute operand is refused, as in `mkdir`.
- **A path with `..` before its last component** (`rm d/../f`) and **a path
  through a symbolic link** (`rm ld/a`) exit 1 with `Capability denied` and
  remove nothing. GNU removes the file.
- `-f` does not silence any of these three: the file exists, so a silent exit 0
  would be a wrong result. Each has a row with `-f`.
- **`rm -r ld/`:** GNU empties the directory behind the link and then reports an
  error. The tool reports the same error and removes nothing.
- A write-protected file is removed without a question. GNU asks only when its
  standard input is a terminal, which the tool cannot tell. `-i`, `-I`, `-x`,
  long options and `--help` are refused as unknown options are.

## Acceptance

- **AC-0, before the walk is written.** Show with three small programs that the
  tool can tell a link to a directory from a directory, as an operand and as an
  entry in a walk, and that `remove_file` removes a link to a directory.
- **AC-1.** Rows for every case the script prints, in the interpreter: stdout,
  stderr, exit and what is left.
- **AC-2, the safety row.** A tree holds links to a file and to a directory
  outside it. After `rm -r` both targets are whole. Mutation: descend into a link;
  the row reddens.
- **AC-3.** An entry that cannot be removed is reported by name, the rest of the
  tree still goes, and the exit is 1. CI is green.

## Stop

- AC-0 fails for the walk. Do not use the recursive form of `remove_directory` in
  its place without showing that it follows no link.

Checks: 4 fired: both operations are called by a landed program. 8 fired: the
safety row compares the targets outside the tree; a walk that follows the link
would empty one and still print the same lines.
