---
id: APP-COREUTILS-MKDIR
title: "The coreutils mkdir tool does not exist. Build examples/mkdir as a literate program over create_directory so mkdir [-p] [-v] DIR... matches GNU mkdir byte for byte"
status: active
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: interleave coreutils across text, filesystem and process breadth plus one landed tool for depth; cycle 2 is sha256sum, a filesystem tool, sleep, then a depth turn. Filesystem slot of cycle 2. Steward-framed 2026-12-19."
---

# The mkdir client

## Objective

A new tool, `examples/mkdir/mkdir.ken.md`: a literate program in the
catalog's style (operator 2026-12-18), prose interleaved with `ken`
fences, carrying the usage, divergences and authoring findings. There is
no separate README. With `LC_ALL=C`, `mkdir [-p] [-v] [--] DIR...` writes
the stdout, stderr and exit status GNU `mkdir` 9.7 writes, and leaves
the same directories behind.

The cycle has three purposes (operator 2026-12-18): a practical program,
a demo, and a search for weaknesses in the language or compiler. Record
each authoring obstacle in the literate file as an authoring finding, and
name the `crates/` or catalog cause where one is known.

## Fixed inputs (main `6e91925e3`)

- **Primitive.** `create_directory (a : Auth) (cap : Cap a) (path : Bytes)`
  creates the final component only. A missing parent refuses with `NotFound` and
  an existing entry with `AlreadyExists` (`spec/30-surface/38-ffi-io.md` near
  line 238; checked wrapper in `Capability.Filesystem.Authority`). `-p` calls it
  once per prefix, as that paragraph says. `examples/tree_mirror` is the landed
  client.
- **Prefixes.** Split operands with `Capability.Filesystem.Path.Posix`, which
  the landed `basename` and `dirname` tools use. Add no second path splitter.
- **Literate entry.** `main` sits in a plain `ken` fence; see
  `examples/seq/seq.ken.md` and the LS frame's note on
  `verify_example_main_not_entrypoint.rs`.
- **Measured GNU 9.7** (`LC_ALL=C`, run in an empty directory holding a regular
  file `file`):
  - `mkdir a` exits 0 silently. A second `mkdir a` prints
    `mkdir: cannot create directory 'a': File exists` and exits 1.
  - `mkdir x/y` prints `... 'x/y': No such file or directory`, exit 1.
    `mkdir -p x/y` creates both and exits 0. Repeating it exits 0.
  - `mkdir file/z` prints `... 'file/z': Not a directory`. `mkdir -p file/z`
    prints `... 'file': Not a directory`, naming the failing prefix. Both exit
    1.
  - `mkdir a b c` with `a` present reports `a` and still creates `b` and `c`.
    The exit status is 1.
  - `mkdir -pv p/q/r` prints `mkdir: created directory 'p'`, then `'p/q'` and
    `'p/q/r'`, one per line, on stdout.
  - `mkdir -p a/./b/../c` creates `a/b` and `a/c`. `mkdir -p x/` and `mkdir y//`
    succeed.
  - `mkdir ''` prints `... '': No such file or directory`. `mkdir .` and
    `mkdir /` print `... File exists`.
  - No operand prints `mkdir: missing operand` and then
    `Try 'mkdir --help' for more information.`, exit 1. `mkdir -x` prints
    `mkdir: invalid option -- 'x'` and the same second line, exit 1.
  - **Quoting.** GNU quotes each name in the locale style: `'n\nl/q'`,
    `'it\'s/q'`, `'a\\b/q'`, `'\303\251/q'`, `'\001/q'`; a space, `"`, `$` and
    `?` are unescaped. The Spec contract `SPEC-TEXT-DIAGNOSTIC-OPERAND-QUOTING`
    is in flight. Write a local quoting function now and record the duplication
    as an authoring finding. The depth turn converts the tool once that package
    lands.
- **Out of scope:** `-m MODE`, `-Z`, `--context`, `--help`, `--version` and long
  options. Each exits 1 the way GNU does for an unknown option, and the literate
  file lists it as a divergence. Directory permission bits are the host's;
  record any difference from GNU as a divergence. `create_directory` refuses an
  absolute operand with `CapabilityDenied`; the tool reports that refusal and
  lists it as a divergence from GNU. The tool answers `''`, `.` and `/` itself
  with GNU's filesystem-independent messages and records that mapping as an
  authoring finding (Steward ruling evt_4b60panevdx6a). Do not add a capability
  path.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`examples/mkdir/mkdir.ken.md`, one CLI test file in `crates/ken-cli/tests/` and
its `scripts/ci-read-sets.d/<test-stem>.tsv` rows. No `catalog/`, `crates/*/src`
or `spec/` change.

## Acceptance

- **AC-1.** A test runs the tool under the checked interpreter and
  compares stdout, stderr, exit status and the resulting directory tree
  with every measured row above, byte for byte.
- **AC-2.** Two rows discriminate the `-p` walk. `mkdir -p file/z` must
  name `'file'`; a tool that reports the whole operand fails it.
  `mkdir a b c` with `a` present must leave `b` and `c` created and exit
  1; a tool that stops at the first failure fails it.
- **AC-3.** The quoting row with `'it\'s/q'`, `'n\nl/q'` and
  `'\303\251/q'` is byte-equal. A tool that uses shell-escape quoting
  (`sha256sum`'s style) fails it.

## Stop

Hand back if `create_directory` cannot be reached from `main` with a
write-capable `Cap`, or if `Path.Posix` cannot yield the prefixes without
a new catalog export. Do not add a primitive, a catalog export or a
second path splitter.

Checks: 4 fired: `create_directory` is bound in the prelude
(`crates/ken-elaborator/src/prelude.rs:3087`) over `Cap a`, and
`examples/tree_mirror/tree_mirror.ken` already calls it. 8 fired: the
`-p file/z` row gives `'file'` under GNU and `'file/z'` under a
whole-operand reporter. The `it's` row separates locale quoting from
shell-escape quoting.
