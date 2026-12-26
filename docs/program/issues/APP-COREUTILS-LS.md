---
id: APP-COREUTILS-LS
title: "The coreutils ls tool does not exist. Build examples/ls over withDirectory and readDirectoryBatch so ls [FILE]... with non-terminal output matches GNU ls byte for byte"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: interleave coreutils across text, filesystem and process breadth plus one existing tool for depth; cycle 1 is seq, ls, env, then cat depth. Filesystem slot of cycle 1. Steward-framed 2026-12-18."
---

# The ls client

## Objective

A new tool, `examples/ls/ls.ken.md`: a literate program in the
catalog's style (operator 2026-12-18), prose interleaved with `ken`
fences. The prose explains the program and carries the usage,
divergences and authoring findings; there is no separate README.
`ls [FILE]...` prints what GNU `ls` prints when
standard output is not a terminal and `LC_ALL=C` is set:

- one name per line, sorted bytewise;
- entries whose names begin with `.` are omitted;
- operands name directories or files under the working directory.

Listing the working directory itself is out of scope (Steward ruling
2026-12-18, `evt_1vv9sbrbrw4fn`). At base `6cc0b1797`, `withDirectory` on
`.`, `./`, `./.` and the empty path returns `IOError.InvalidInput`, and
`file_metadata` on the same paths returns `KDirectory`. The open path needs a
parent plus a leaf, and §1.14.1 has no root-open case. With no operand, or
with one of these operands, `ls` calls `withDirectory` on the path as given and
prints `ls: cannot open directory '.': <message>`, then exits 2. There is no
workaround: no reopening through a parent, no fallback driven by metadata, and
no new capability path. The literate file records this as an authoring finding
and names the cause. Whether root-open is a spec gap is with the Architect, and
LS does not wait for that answer.

The cycle has three purposes (operator 2026-12-18): a practical program, a
demo, and a search for weaknesses in the language or compiler. Record each
authoring obstacle in the literate file as an authoring finding, and name the
`crates/` or catalog cause where one is known.

## Settled inputs

- **Literate entry.** `ken run`, `ken check` and the native build accept
  a `.ken.md` whose `main` sits in a plain `ken` fence. A `main` in a
  `ken example` fence is refused as an entrypoint
  (`crates/ken-cli/tests/verify_example_main_not_entrypoint.rs`). The
  catalog's `.ken.md` packages are the style model.
- **Base.** `origin/main` `6cc0b1797`.
- **Directory reads.** Use `withDirectory` (`Capability.Filesystem.Authority`)
  and `readDirectoryBatch` (`Capability.System.IO`), as specified in
  `spec/30-surface/38-ffi-io.md` near line 2500. `examples/tree_mirror` is
  the landed client. Opening a regular file as a directory returns
  `IOError.NotDirectory`, which is how a file operand is told apart.
- **Sorting.** Reuse the bytewise ordering that `examples/sort` already
  uses. Add no new sort.
- **Measured GNU 9.7 behaviour** (`LC_ALL=C`, piped). Given a directory
  `lsd` holding `A`, `b`, `.h` and a directory `d` that holds `x`:
  - `ls lsd` prints `A b d`, one per line.
  - `ls lsd/b lsd lsd/d` lists file operands first, then a blank line,
    then each directory under a `NAME:` header, with a blank line between
    directories.
  - A missing operand prints `ls: cannot access 'lsd/nope': No such file or
    directory` and exits 2. The other operands are still listed.
- **Out of scope:** every option, including `-a`, `-l` and `-1`, and column
  output. Any option exits 2 with the usage line, and the literate file lists this
  as a divergence. Exercising `-l` metadata belongs to a later depth cycle.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** The rows above, an empty directory, and a directory that
  needs more than one `readDirectoryBatch` call are byte-equal to GNU
  `ls`. Name the entry count that forces a second batch. One more row
  pins the no-operand divergence: the exact stderr line and exit 2.
- **AC-2.** The missing-operand row matches GNU on the stderr line, the
  stdout listing and exit 2.
- **AC-3.** Mutations: list dot entries; drop the second batch; list
  directories before files. Each must fail a named row and pass again once
  restored. CI is green.

## Stop conditions

- A named directory operand such as `lsd` cannot be opened from an
  interpreted example program, or `DirEntry` exposes no entry name.
- The tool needs a new catalog component or law.
