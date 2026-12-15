---
id: APP-COREUTILS-TAC
title: "The coreutils tac tool does not exist. Build examples/tac over Data.Text lines and Derived reverse so its output matches tac byte for byte"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-COMM]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. L3b interim client while APP-COREUTILS-JOIN waits on CAT-SORTING-MERGE-JOIN; reuses landed components only. Steward-framed, 2026-12-14."
---

# The tac client

## Objective

A new tool, `examples/tac/tac.ken`, with a README in the shape of
`examples/sort/README.md`. `tac FILE...` prints each file's records in
reverse order, file by file, as GNU `tac` does with its default
newline separator.

## Settled inputs

- **Base.** Stack on the COMM exact tip `7abf2c6a2`, because both add
  `scripts/ci-read-sets.tsv` rows.
- **Records.** Records are cut as `examples/sort` cuts them, with
  `lines`. Each record keeps its LF.
- **Reversal.** Use `reverse` from `Data.Collections.Derived`, which
  carries `reverse::perm` and `reverse::involutive`. The README names
  those laws as the tool's proved properties. No new catalog law.
- **The unterminated last record.** GNU `tac` does not add a newline,
  so `printf 'a\nb' | tac` prints `ba\n` (measured). Pin that.

## Acceptance

- **AC-1.** For a multi-record file, a file whose last record is
  unterminated, and an empty file, the output is byte-equal to GNU
  `tac` on the same bytes. Each file is reversed on its own, in
  argument order.
- **AC-2.** Exit codes follow head's scheme: usage 2, an unreadable
  file 1 naming it, and a failed write 3.
- **AC-3.** Mutations: drop the reverse (identity output) and append a
  newline to an unterminated record. Each must fail a named row and
  pass when restored.
- **AC-4.** CI is green.

## Stop conditions

- The tool needs a new catalog component or law.
- A 64 KiB file does not finish or runs out of memory. Record it as a
  GAP with its size and time, as COMM did.
