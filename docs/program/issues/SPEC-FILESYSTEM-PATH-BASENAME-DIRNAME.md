---
id: SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME
title: "The coreutils basename and dirname clients need the POSIX last-component and parent-prefix operations on raw path bytes, and the Path package normalises slashes away. Contract both, with split, trailing-slash and suffix laws"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Spec lane runway after SPEC-NUMERIC-NAT-FACTOR. Steward-framed, 2026-12-16."
---

# Last component and parent prefix of a path

## Objective

Contract the two operations behind `basename` and `dirname` (GNU
coreutils 9.7), with a `Completion laws` list. Clients: a future
`examples/basename` and `examples/dirname`, one Ergo WP. The contract
covers one operand as bytes. Option parsing (`-a`, `-s`, `-z`), operand
counting and the error messages are client work.

## Settled inputs (main `aebd1c893`)

- **The Path package normalises.**
  `catalog/packages/Capability/Filesystem/Path/Posix.ken.md` exports
  `path_parse`, `path_render` and `path_parent` over
  `MkPath {path_absolute, path_segments}`. Parsing drops empty segments,
  so it cannot keep `//usr` as GNU `dirname` does (below). The new
  operations work on the raw bytes; they may reuse the package's slash
  predicate.
- **GNU 9.7 behaviour, measured** (operand, then `basename`, then
  `dirname`):

  | Operand | basename | dirname |
  |---|---|---|
  | empty | empty | `.` |
  | `/`, `//`, `///` | `/` | `/` |
  | `a`, `a/`, `a//` | `a` | `.` |
  | `/a`, `/a/`, `//a`, `///a` | `a` | `/` |
  | `a/b`, `a/b/` | `b` | `a` |
  | `/a/b//` | `b` | `/a` |
  | `a/b/c` | `c` | `a/b` |
  | `a//b/c` | `c` | `a//b` |
  | `//usr/lib`, `//usr//lib//` | `lib` | `//usr` |
  | `.`, `..` | `.`, `..` | `.` |
  | `a/.`, `x/..` | `.`, `..` | `a`, `x` |

- **Suffix removal, measured.** `basename a.txt .txt` prints `a`;
  `basename .txt .txt` prints `.txt` (a suffix equal to the whole name is
  kept); `basename /x/y.c/ .c` prints `y` (trailing slashes go first);
  `basename x.c ""` prints `x.c`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (as framed; superseded at AC-0)

The Architect's AC-0 ruling (`evt_6sneg6t80dzsr`) replaced this list
with five laws: `name_split` over any nonempty slash run, `name_bare`,
a new `name_root` (`dir_name (s ++ b)` is `/`), `trailing_slash_inert`
and `suffix_strip`. Section 83 states the final list. The draft list
follows.

Write `/` for the slash byte and `++` for byte concatenation.

1. `name_split`: for `b` nonempty with no `/`, and `d` nonempty and not
   ending in `/`, `base_name (d ++ "/" ++ b)` is `b` and
   `dir_name (d ++ "/" ++ b)` is `d`.
2. `name_bare`: for `b` nonempty with no `/`, `base_name b` is `b` and
   `dir_name b` is `.`.
3. `trailing_slash_inert`: for `p` containing a byte other than `/`,
   appending `/` to `p` changes neither `base_name p` nor `dir_name p`.
4. `suffix_strip`: `strip_suffix s n` is `m` when `n` is `m ++ s` with
   `m` nonempty, and `n` otherwise.

The all-slash and empty operands are pinned by the vectors, not a law.

## Acceptance

- **AC-0 (Architect).** Rules the home: a new section with a module
  beside `Path/Posix`, or an extension of it. Also rules whether laws 1
  and 2 are enough to fix both operations on every operand with a
  non-slash byte, or a further law is needed.
- **AC-1.** The section states both operations, `strip_suffix` and every
  law by public type. The CV and the Architect review it, with a
  Decision.
- **AC-2.** A seed with every measured row above, plus the AC-0 GNU
  rows (`a//b`, `//usr//lib//`, `/a`, `//a`, `///a`, `a///b//c///`).
  Four refused twins, law numbers as in section 83:
  - a `dir_name` built from `path_parent` and `path_render` returns
    `/usr` for `//usr/lib`, and must fail `name_split`;
  - a `strip_suffix` that also strips a suffix equal to the whole name
    returns empty for `.txt` and `.txt`, and must fail `suffix_strip`;
  - a `dir_name` that removes only the last separator slash returns
    `a/` for `a//b`, and must fail `name_split`;
  - a `dir_name` that treats a root-attached name as bare returns `.`
    for `/a`, and must fail `name_root`.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class, or if the home would change a landed `Path/Posix` signature or
law.

The catalog child goes to Foundation and the client pair to Ergo, each
framed when its predecessor lands.
