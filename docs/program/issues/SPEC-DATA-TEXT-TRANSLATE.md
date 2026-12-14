---
id: SPEC-DATA-TEXT-TRANSLATE
title: "The coreutils tr client needs byte translation, deletion and squeezing over a chunked stream, and no spec chapter contracts them. Contract the three operations with Completion laws, including that chunked squeeze equals whole-input squeeze"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [CAT-DATA-TEXT-TRANSLATE]
github: null
origin: "Operator 2026-12-11: verified coreutils, starting with wc, head, sort, uniq. Those and tail/cut are landed or routed; tr is the next client. Steward-framed, 2026-12-13."
---

# Byte translation, deletion and squeezing

## Objective

Contract the byte operations behind `LC_ALL=C tr`, with a `Completion
laws` list. Client: `examples/tr` (`APP-COREUTILS-TR`), which reads its
input through `readRange` in chunks, so squeezing is contracted over a
carried state. The operations work on `List UInt8` with the `Bytes`
views of §37.2.6, as §77 does. Set syntax (ranges, escapes, classes) is
client parsing, not part of the contract: the operations take the two
sets as already-expanded byte lists.

## Settled inputs (main `97e986a70`)

- §77 (`Data.Text.Lines`) is the model: a left-fold chunk step, a state
  with a stated bound, and a `_chunked` law (`head_chunked`,
  `tail_chunked`). Its classifiers compare bytes by `eq_int` on
  `uint8_to_int`, never `uint8_deceq_eq`; the new operations do the
  same.
- GNU meaning to match: a byte of SET1 maps to the byte of SET2 at the
  position of its last occurrence in SET1, with SET2 extended by its
  final byte when shorter. `-d` removes every byte of SET1. `-s`
  replaces each run of one repeated byte of the squeeze set by a single
  byte; with translation, the squeeze set is SET2 and squeezing follows
  translation.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `translate_map`: a byte in SET1 maps as stated above; any other byte
   is unchanged. Translation is a per-byte map, so it distributes over
   append.
2. `delete_filter`: deletion keeps exactly the bytes not in the set, in
   order.
3. `squeeze_chunked`: a squeeze state fed `a` then `b` emits, in total,
   the squeeze of `a ++ b`. The state is at most one byte.
4. `squeeze_no_repeat`: the output has no two adjacent equal bytes that
   are in the squeeze set, and squeezing it again changes nothing.

## Acceptance

- **AC-0 (Architect).** Rules the home (a §77 subsection in
  `Data.Text.Lines` or a new chapter and package), the names, and the
  squeeze state shape that makes law 3 hold within its bound.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed where squeezing `b` over `"abbb"` fed whole or as
  `"ab"` then `"bb"` yields `"ab"`. Refused twin: a state that forgets
  the last byte at a chunk boundary yields `"abb"` on the split.

## Stop

Hand back if law 3 needs a state larger than one byte, or a change to a
primitive byte operation.

The catalog child goes to Foundation on landing. The `tr` client goes to
Ergo after its `tail` and `cut` clients.
