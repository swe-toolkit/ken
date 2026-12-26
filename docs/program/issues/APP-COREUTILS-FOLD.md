---
id: APP-COREUTILS-FOLD
title: "The coreutils fold tool does not exist. Build examples/fold over the proved byte folding so `fold -b [-s] [-w N] FILE` matches GNU byte for byte, reading in bounded chunks"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-FOLD]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-DATA-TEXT-FOLD (landed 46b7213db, L3b). Steward-framed, 2026-12-15."
---

# The fold client

## Objective

A new tool, `examples/fold/fold.ken`, with a README in the shape of
`examples/tr/README.md`. `fold -b [-s] [-w N] FILE` folds FILE's lines
at N bytes through `fold_step` and `fold_finish` from `Data.Text.Fold`.

## Settled inputs

- **Release.** Release now: CAT-DATA-TEXT-FOLD landed at `46b7213db`.
- **Model.** `examples/tr/tr.ken` reads FILE through `readRange` one
  buffer at a time and writes each chunk's result before the next read;
  copy that loop, carrying the `FoldState` between chunks. Its test
  `crates/ken-cli/tests/cat_coreutils_tr.rs` is the harness model. There
  is no standard input; FILE is required.
- **Proved properties.** The README names the laws behind the output:
  - `fold_chunked` and `fold_stream`: chunk boundaries do not change the
    output, and the emissions plus `fold_finish` equal `fold_list`;
  - `fold_bounded`: the carried state never exceeds N bytes, so memory
    does not grow with line length;
  - `fold_erase`, `fold_fits`, `fold_maximal`: no byte is lost, a line of
    at most N bytes is not broken, and a longer line is cut at the last
    blank in its first N bytes with `-s`, or at N.
  Option parsing and the chunk loop are the tool's own. No new catalog
  law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`, `/` = LF).**
  - `-b -w 5` on `abcde/abcdef/` prints `abcde/abcde/f/`.
  - `-b -s -w 4` on `ab  cdefgh` prints `ab  /cdef/gh`.
  - `-b -s -w 3` on `abc def` prints `abc/ /def`; on `abcdefgh` (no blank)
    `abc/def/gh`.
  - `-b -w 3` on `abcdefg` (no final LF) prints `abc/def/g` with no final
    LF.
  - `-b -w 8` on `a` HT `bcdefghij/` prints `a` HT `bcdefg/hij/`: HT is
    one byte.
  - Default width is 80: a 200-byte line prints lines of 80, 80, 40.
  - An empty file prints nothing.
  - A missing file prints `fold: NAME: No such file or directory` and
    exits 1.
- **Divergences.** The README records each:
  - Without `-b`, GNU counts display columns (HT to the next multiple of
    8, BS back, CR to 0). The tool has no column mode: a missing `-b`
    exits 2 with usage.
  - GNU exits 1 for `-w 0`, a non-numeric width and any unknown option.
    The tool exits 2 with usage, keeping head's scheme.
  - GNU refuses widths beyond its size type
    (`-w 99999999999999999999`). The width is a `Nat`; the tool accepts
    any positive decimal.
- **Seed follow-ups from the catalog WP** (preserved by Decision
  `dec_14ptkb91h82n1`). In
  `crates/ken-elaborator/tests/cat_data_text_fold.rs`, read the seed's
  shared block from `conformance/stdlib/text/seed-text-fold.md` by its
  heading instead of restating it, and add the seed's
  `scripts/ci-read-sets.d/<test-stem>.tsv` row for that test.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `fold` on the same bytes for
  every GNU row above, plus:
  - a line longer than the read buffer, folded with and without `-s`, so
    a fold and a blank cut both cross a chunk boundary;
  - a file of all 256 octet values in order at `-w 16`.
  Record the constants from GNU.
- **AC-2.** Exit codes follow head's scheme: 2 for usage, 1 for an
  unreadable file (named), and 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - reset the `FoldState` at each chunk boundary;
  - pass `False` for `at_blanks` when `-s` is given;
  - default the width to 72.
- **AC-4.** The seed follow-ups above are done, and every new test file
  has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Data.Text.Fold`.
- A 64 KiB file does not finish or runs out of memory. Record it as a GAP
  with its size and time, as COMM did.

Checks: 4 fired: `fold_step`, `fold_finish`, `FoldState` and the six
laws are public in `catalog/packages/Data/Text/Fold.ken.md` at
`46b7213db`; tr's chunk loop through `readRange` is at
`examples/tr/tr.ken:45`; the seed is
`conformance/stdlib/text/seed-text-fold.md`. 1 fired: each GNU row was
run on coreutils 9.7 under `LC_ALL=C` and read back with `od -c`. 8 fired:
each AC-3 mutation changes bytes on an AC-1 row (the chunk-crossing
lines, an `-s` row, the 200-byte default row).
