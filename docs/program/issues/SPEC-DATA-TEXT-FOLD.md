---
id: SPEC-DATA-TEXT-FOLD
title: "The coreutils fold client needs line breaking at a width over a chunked stream, and no spec chapter contracts it. Contract width folding, with and without breaking at blanks, with Completion laws including that chunked folding equals whole-input folding"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: breadth over new laws on completed packages. Next Foundation component after CAT-DATA-BINARY-BASE64. Steward-framed, 2026-12-15."
---

# Folding lines at a width

## Objective

Contract the byte operation behind `LC_ALL=C fold -b [-s] -w N`, with a
`Completion laws` list. The client is `examples/fold`, which reads its
input through `readRange` in chunks, so folding is contracted over a
carried state. It works on `List UInt8` as §77 (`Data.Text.Lines`) and
§78 (byte translation) do. The catalog child goes to Foundation on
landing, and the client to Ergo.

## Settled inputs (main `afb667096`)

- §77 and §78 are the models: a left-fold chunk step, a state with a
  stated bound, a `_chunked` law, and byte classifiers that compare by
  `eq_int` on `uint8_to_int`.
- **GNU meaning (measured, coreutils 9.7, `LC_ALL=C`).** LF ends a line
  and resets the count. Within a line, a break (an inserted LF) goes
  before the byte that would make the line longer than N; a line of
  exactly N bytes gets no extra break. `-w 5` folds `abcde` LF `abcdef`
  LF to `abcde/abcde/f/` (`/` stands for LF). With `-s`, the break goes
  after the last blank among those N bytes if there is one, and at N
  otherwise: `-s -w 4` folds `ab  cdefgh` to `ab  /cdef/gh`, and `-s -w
  5` folds `abcdefghij klm nopq` to `abcde/fghij/ klm /nopq`.
- Column mode (GNU without `-b`: TAB advances to the next multiple of 8,
  BS steps back, CR resets) is not in scope unless the Architect admits
  it at AC-0 within the same state bound.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `fold_erase`: removing the inserted LFs from the output gives the
   input. Stated so that an inserted LF is distinguishable from an input
   LF, for example as segments whose concatenation is the input line.
2. `fold_width`: every output line has at most N bytes, for N at least 1.
3. `fold_maximal`: without `-s`, every line that ends at an inserted LF
   has exactly N bytes. With `-s`, it ends at the last blank among the
   first N bytes of what remains, or has N bytes when there is no blank.
4. `fold_chunked`: a fold state fed `a` then `b` emits, in total, the
   fold of `a ++ b`. The state holds at most N bytes.

## Acceptance

- **AC-0 (Architect).** Rules the home (a §77 subsection or a new
  chapter and package), the names, the state shape that makes law 4 hold
  within its bound, and column mode.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed where `-s -w 4` folds `ab  cdefgh` to `ab  /cdef/gh`,
  fed whole or split as `ab  c` then `defgh`. Refused twin: a state that
  drops its pending bytes at a chunk boundary.

## Stop

Hand back if law 4 needs a state larger than N bytes, or a change to a
primitive byte operation.

Checks: 4 fired: §77 has `head_chunked` and `tail_chunked` and §78 has
`squeeze_chunked` on main `afb667096`; each GNU example above was run on
coreutils 9.7. 6 fired: the state bound is claimed over `-s` as well,
where the pending bytes are the current line up to N, not one byte.
