---
id: SPEC-DATA-TEXT-TAIL-FIELDS
title: "The coreutils `tail -n` and `cut -d -f` clients need the last n records of a chunked stream and delimiter field selection over a record. Contract both in Data.Text.Lines with Completion laws, including that chunked tail equals whole-input tail"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils, starting with wc, head, sort, uniq. Their components are routed; tail and cut are the next pair. Steward-framed."
---

# Last records and delimited fields

## Objective

Extend spec §77 (`Data.Text.Lines`) with a `Completion laws` list for
two operations. `tail n` returns the last n newline records of the input.
`fields d sel` returns the chosen `d`-delimited fields of one record.
Clients: `tail -n` and `cut -d -f`. Each reads its input through
`readRange` in chunks, so tail is contracted over a carried state.

## Settled inputs (main `1c5f275d0`)

- §77 contracts `split_lines`, `lines`, `head_list` and the chunked
  `head_step` with the law `head_chunked`. `CAT-DATA-TEXT-LINES`
  (`a3ff42a86`, routed) implements them. This contract extends §77 on
  main; only its catalog child waits for that package to land.
- Record boundaries follow §77 §2: an unterminated tail is a record.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `tail_suffix`: `tail n xs` is a suffix of `xs` made of whole records.
   It holds `min n (record count)` records.
2. `tail_chunked`: a tail state fed `a` and then `b` yields `tail n
   (a ++ b)`. The state holds at most n complete records plus one
   partial record.
3. `fields_join`: joining all fields of a record with `d` reproduces the
   record.
4. `fields_select`: `fields d sel r` returns field i of `r` for each i in
   `sel` that is in range, in increasing order, without duplicates. This
   is the `cut -f` meaning; out-of-range indices yield nothing.

## Acceptance

- **AC-0 (Architect).** Rules names, the tail state shape that makes law
  2 hold within its bound, and the field-index type.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed where `tail 2` of `"a\nb\nc"` yields `"b\nc"` whether
  fed whole or as `"a\nb"` then `"\nc"`. Refused twin: a state that
  drops the partial record at a chunk boundary yields `"\nc"` on the
  split.

## Stop

Hand back if law 2 needs a state that is not bounded by n records plus
one partial, or a change to a primitive byte operation.

The catalog child goes to Foundation on landing. The `tail` and `cut`
clients go to Ergo after its `wc` and `head` clients.
