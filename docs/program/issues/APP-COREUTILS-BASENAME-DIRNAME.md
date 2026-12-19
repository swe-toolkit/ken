---
id: APP-COREUTILS-BASENAME-DIRNAME
title: "The coreutils basename and dirname tools do not exist. Build examples/basename and examples/dirname over the proved last-component and parent-prefix operations so they match GNU byte for byte"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-FILESYSTEM-PATH-NAME]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client pair of CAT-FILESYSTEM-PATH-NAME (Foundation r3 d99df8cab, publishing). Steward-framed, 2026-12-17."
---

# The basename and dirname clients

## Objective

Two new tools, `examples/basename/basename.ken` and
`examples/dirname/dirname.ken`, each with a README in the shape of
`examples/tac/README.md`. Each output is computed by `base_name`,
`strip_suffix` or `dir_name` from `Capability.Filesystem.Path.Name`
(spec §83). Neither tool reads the filesystem.

## Settled inputs

- **Release.** Release when CAT-FILESYSTEM-PATH-NAME lands on main.
- **Model.** `examples/tr/tr.ken` gets its operands as `List Bytes`
  from `MkProcessInput argv`. Take the invocation parsing from there and
  the README and exit scheme from `examples/tac`. The harness model is
  `crates/ken-cli/tests/cat_coreutils_tac.rs`.
- **Proved properties.** The README names the laws behind the output:
  `name_split`, `name_bare`, `name_root`, `trailing_slash_inert` and
  `suffix_strip`. Option parsing and the terminator are the tool's own.
  No new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`; `/` in an output
  column means LF).**
  - Every §83 §4 row, as the tool's output followed by LF.
  - `basename /a/b.txt .txt` prints `b/`. `basename .txt .txt` prints
    `.txt/`. A second operand is the suffix.
  - `basename -s .c a.c /x/b.c` prints `a/b/`. `basename -a x/y /z`
    prints `y/z/`. `-s` implies `-a`.
  - `basename -s '' a.c` prints `a.c/`. `basename ''` prints `/`, a lone
    LF.
  - `basename -- -a` prints `-a/`.
  - `basename x y z` exits 1 with `basename: extra operand 'z'`.
  - `dirname a/b /c/d e` prints `a/` `/c/` `./`, one line each.
    `dirname ''` prints `./`.
  - With `-z`, each result ends in NUL instead of LF:
    `basename -z a/b` prints `b` NUL, and `dirname -z a/b` prints `a` NUL.
  - No operand: both tools exit 1 with `NAME: missing operand`.
- **Divergences.** The README records each:
  - GNU exits 1 for a missing operand, an extra operand and an unknown
    option. The tools exit 2, keeping the tac scheme. Stderr names the
    problem. The two "Try ... --help" lines are not reproduced.
  - `--help`, `--version` and the long option spellings
    (`--multiple`, `--suffix=`, `--zero`) are not supported.

## Acceptance

- **AC-1.** The output is byte-equal to GNU on the same argv for every
  row above. The test runs every operand of the three §83 §4 tables
  through the tool, with LF and with `-z`.
- **AC-2.** Exit codes: 0 on success, 2 for an invalid invocation, and
  3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - apply `strip_suffix` before `base_name`: `/x/y.c/` with `.c` is red;
  - in `-a` mode, drop the suffix: `-s .c a.c` is red;
  - emit LF under `-z`: the `-z a/b` row is red.

  Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is
  green on the exact candidate.

## Stop conditions

- A GNU row above is not derivable from §83 on the landed catalog:
  report it to the Architect.
- The tools need a catalog change.

Checks: 4 fired: §83 on main declares `base_name`, `dir_name` and
`strip_suffix` over `Bytes`, and `examples/tr/tr.ken:56` takes argv as
`List Bytes`, so an empty operand reaches the operation. 8 fired: the
strip-before-base mutant passes every row without a trailing slash, so
AC-3 names the `/x/y.c/` row.
