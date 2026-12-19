---
id: APP-COREUTILS-EXPAND
title: "The coreutils expand tool does not exist. Build examples/expand over the proved tab expansion so `expand [-i] [-t N] FILE` matches GNU byte for byte, reading in bounded chunks"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-EXPAND]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-DATA-TEXT-EXPAND (Foundation exact tip 089af8c1b, in QA). Successor for L3b while TSORT and BASE64 wait. Steward-framed, 2026-12-15."
---

# The expand client

## Objective

A new tool, `examples/expand/expand.ken`, with a README in the shape of
`examples/fold/README.md` if FOLD has landed, else
`examples/tr/README.md`. `expand [-i] [-t N] FILE` expands FILE's tabs
through `expand_step` from `Data.Text.Expand` (spec §80).

## Settled inputs

- **Release.** Release when CAT-DATA-TEXT-EXPAND lands on main.
- **Model.** `examples/tr/tr.ken` reads FILE through `readRange` one
  buffer at a time and writes each chunk's result before the next read.
  Copy that loop, carrying the `ExpandState` between chunks, with
  `initial` and `tab_size` fixed (§80 §2). Its test
  `crates/ken-cli/tests/cat_coreutils_tr.rs` is the harness model. There
  is no standard input; FILE is required.
- **Proved properties.** The README names the laws behind the output:
  `expand_chunked` (chunk boundaries do not change the output),
  `expand_stops` (a converted HT emits one to N blanks and lands on a
  stop), `expand_no_tab` (input without HT is unchanged), and
  `expand_newline` / `expand_backspace` (LF resets the column, BS steps
  back one). Option parsing and the chunk loop are the tool's own. No
  new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`; `.` = SP,
  `T` = HT, `/` = LF).**
  - Default `-t 8`: `aTb/` prints `a.......b/`.
  - `-t 4`: `aTb/` prints `a...b/`; `abcdTe/` prints `abcd....e/` (a tab
    at a stop emits a full N).
  - `-i -t 4`: `TxTy/` prints `....xTy/`; `.T.x/` prints `.....x/`.
  - `-t 4` with BS and CR: `ab` BS `cTd/` prints `ab` BS `c..d/`;
    `abc` CR `Tz/` prints `abc` CR `....z/`.
  - `-t 3` on `aTb` (no final LF) prints `a..b` with no final LF.
  - An empty file prints nothing.
  - A missing file prints `expand: NAME: No such file or directory` and
    exits 1.
- **Divergences.** The README records each:
  - GNU accepts a tab list (`-t 2,5` on `aTbTc/` prints `a.b..c/`). The
    tool takes one positive decimal and exits 2 with usage on a list.
  - GNU exits 1 for `-t 0` ("tab size cannot be 0"), a non-numeric size
    and any unknown option. The tool exits 2 with usage, keeping head's
    scheme.
  - GNU refuses `-t 99999999999999999999` ("tab stop is too large").
    The size is a `Nat`; the tool accepts any positive decimal.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `expand` on the same bytes
  for every GNU row above, plus:
  - a line longer than the read buffer with an HT straddling a chunk
    boundary, with and without `-i`;
  - a file of all 256 octet values in order at `-t 4`.
  Record the constants from GNU.
- **AC-2.** Exit codes follow head's scheme: 2 for usage, 1 for an
  unreadable file (named), and 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - reset the carried `ExpandState` to `expand_start` at each chunk;
  - ignore `-i`.
  Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is
  green on the exact candidate.

## Stop conditions

- A GNU row above is not derivable from §80 on the landed catalog:
  report it to the Architect.
- The tool needs a catalog change.

Checks: 4 fired: §80 on main `a2a1eb3eb` declares `expand_byte`,
`expand_step`, `expand_list` and the six laws named above; the
Foundation tip 089af8c1b implements them. 8 fired: the chunk-reset
mutant passes every row shorter than the buffer, so AC-1 requires the
straddling row.
