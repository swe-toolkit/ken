---
id: APP-COREUTILS-UNEXPAND
title: "Data.Text.Unexpand has landed and no program uses it. Build examples/unexpand so unexpand [-a] [-t N] [--first-only] [FILE...] matches GNU byte for byte"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-UNEXPAND]
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 5 text slot; client of CAT-DATA-TEXT-UNEXPAND (landed bd02831d7). Steward measured GNU unexpand 9.7 here, LC_ALL=C, and ran the landed package on 49 rows, 2026-12-22. Steward-framed 2026-12-22."
---

# The unexpand client

## Objective

A new literate tool, `examples/unexpand/unexpand.ken.md`, that converts
blanks to tabs through `unexpand_step` and `unexpand_finish` from
`Data.Text.Unexpand` (spec section 81). The tool holds no column logic.

## Settled inputs (main `5cb6795ce`)

- **Model.** `examples/expand` for the option digits and the chunked read
  that carries a state; `examples/sort/sort.ken.md` and
  `examples/numfmt/numfmt.ken.md` at the routed batch `bab9018d6` for
  several operands and standard input. Copy from them; do not base on them.
- **One stream.** The operands are one input. The state passes from each
  file to the next and `unexpand_finish` runs once, after the last. No
  operand, or the operand `-`, reads standard input.
- **Options.** `-a`/`--all`, `-t N`/`-tN`/`--tabs=N`, `--first-only`,
  clustered (`-at4`) or apart, before or after operands; `--` ends them.
  `-t` turns `-a` on. `--first-only` turns it off wherever it stands. The
  size defaults to 8.
- **Rows (GNU 9.7, `LC_ALL=C`; `.` = SP, `T` = HT, `/` = LF).**

  | arguments | input | output |
  |---|---|---|
  | none | `........a........b/` | `Ta........b/` |
  | `-a` | `........a........b/` | `TaT.b/` |
  | `-t 4` | `........a........b/` | `TTaTT.b/` |
  | `-t 4 --first-only`, and reversed | `........a........b/` | `TTa........b/` |
  | `-a` | `1234567.x/` | `1234567.x/` |
  | `-a` | `1234567..x/` | `1234567T.x/` |
  | `-a` | `1234567.Tx/` | `1234567TTx/` |
  | `-a` | `ab......`, no LF | `abT` |
  | none | `.......Ta/` | `Ta/` |
  | `-a` | `a..`, BS, `.......x/` | `a..`, BS, `T.x/` |
  | `-a`, two files | `x...` and `.....y/` | `xT.y/` |
  | none, two files | `....` and `....` | `T` |

- **Failures.** The other operands are still converted and the exit is 1.
  `unexpand c nope c` prints `unexpand: nope: No such file or directory`,
  and the state passes over the missing file: `....`, `nope`, `....` prints
  `T`. A directory prints `unexpand: d: Is a directory`; an unreadable file
  prints `Permission denied`. Names go through `shell_escape_bytes`.
- **Sizes.** Each prints its line and exits 1:
  - `-t 0`: `unexpand: tab size cannot be 0`;
  - `-t 4x`: `unexpand: tab size contains invalid character(s): 'x'`. The
    quoted text starts at the first bad character;
  - `-t 9223372036854775808` and above: `unexpand: tab stop is too large
    '9223372036854775808'`.
- **One known fault, already repaired.** With `-t 1`, a line that starts
  with exactly one SP keeps it: `.a.b/` prints `.a.b/`, and GNU prints
  `Ta.b/`. The routed `CAT-DATA-TEXT-EXPAND-TAB-COST` `71232285b` prints
  GNU's bytes. Use the package's public names only, so that landing needs
  no edit here. Do not pin the wrong output and do not work around it.
- **Divergences**, recorded in the literate file: tab lists (`-t 2,4`), a
  second `-t`, the old `-4` form, `-t ''` and any other option print usage
  and exit 1; a failed write exits 3; a path outside the working directory
  is refused; a size below `2^63` that is too large to build as a `Nat`
  does not finish.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every row above matches GNU's bytes, stderr and exit, from a
  file and, for three of them, from standard input. Add one line longer
  than the read buffer whose run of SP crosses a read boundary, with `-a`.
  Expected bytes are recorded constants.
- **AC-2.** Mutations, each red on a named row and green on restore: call
  `unexpand_finish` after each file; start each file from
  `unexpand_start`; let `-t` leave `-a` off.
- **AC-3.** The file states usage, the laws behind the output
  (`unexpand_round_trip`, `unexpand_chunked`), divergences and authoring
  findings. Report code copied from `expand`, `sort` or `numfmt` as a reuse
  finding; do not factor it here. Each new test file has its
  `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- A row above other than `-t 1` is wrong through the landed package.
- The tool needs a new catalog component or a catalog change.

Checks: 4 fired: ran `unexpand_bytes` from main and from `71232285b`
against GNU on 49 rows; main differs only on the `-t 1` single-SP input,
and `71232285b` on none. 8 fired: finishing after each file prints eight
SP on the `....`, `....` row, and restarting each file prints
`x........y/` on the `x...` row, so both mutants change a named row.
