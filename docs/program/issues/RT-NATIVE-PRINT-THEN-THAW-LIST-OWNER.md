---
id: RT-NATIVE-PRINT-THEN-THAW-LIST-OWNER
title: "A bracket body that performs a host step and then reads bytes_to_list, in its own code or inside thaw, fails to build natively with an internal planner error. Give the list its owner"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_6pstjzm5k0vad, found while hunting 993a8b235, which did not cause it. Reproduced by the Steward 2026-12-24. Fund only reachable shapes (operator 2026-08-29): the program is ordinary source."
---

# Print, then fill a buffer

## Objective

A bracket body that performs a console step and then calls `thaw` with bytes that
are not empty builds natively and agrees with `ken run`.

## Fixed inputs

Programs, with a `profile.json`: `/workspaces/ken/tmp/stw-thaw.gsYX/`. All seven
were measured on `993a8b235`.

| Body | Native |
|---|---|
| print, then `thaw` of a literal | refused |
| print, then `thaw` of bytes from an argument | refused |
| print, then `thaw`, no `match` on the answer | refused |
| print, then `thaw` of `b""` | builds, agrees |
| `thaw`, then print | builds, agrees |
| `thaw`, then `thaw` | builds, agrees |
| print, then print | builds, agrees |

- **The refusal:** `N0003`, `synthesized aggregate use has no planned ownership
  record for owner Specialization(ContinuationSpecializationId(1))`, root
  `PrimitiveResult`, step `Alternative(0)`, role `Constructor(Fixed(ListNil))`.
- In these programs the list is not in the user's source: `thaw` takes its budget
  from `bytes_to_list` of the bytes (`crates/ken-elaborator/src/prelude.rs`).
- **The user's own `bytes_to_list` fails too** (`evt_5njhe46fx43fq`). In
  `/workspaces/ken/tmp/listhead/p/`, `br_dir`, `br_num` and `br_num2` read the
  clock in a `with_event_counter` body and then match on `bytes_to_list` of an
  argument. The text, role and path are the same. Main `72dba250f` refuses all
  three. With `bytes_length` in place of the list, or without the bracket, the
  program builds and agrees.
- **Likely place, not confirmed.** That `Nil` is emitted while a composed return
  closes out (`emit_composed_return_ret_kmatch_closeout`, `lowering/core.rs`).
  `inline_synthesized_seat_emission_owners` (`planning/static_transition.rs`)
  does not list that owner for the seat.
- `RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP` repaired the same text for
  operation arguments. This program fails with that repair in place.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** List every place in lowering that emits a
  synthesized aggregate, and say for each whether the planner's list of owners
  has it. The Architect rules whether one source should feed both. Ruled:
  `evt_3yt5dgghsmqkz`, one planner function for the owners and the callees.
- **AC-1.** The three refused programs, and `br_num` and `br_num2`, build and
  agree. The four others still do. `br_dir` meets a second refusal, `N0004`, once
  this one is gone, so it is a row of
  `RT-NATIVE-PRIMITIVE-ELEMENT-LIST-BORROWED-LANE` (`evt_77zvvqnm7m5zh`).
- The same two places also lack the function's callees: a recursive call there is
  refused with `DeclarationRef has no planner-derived declaration call target`.
  `br_num` and `br_num2` need that repaired too, so it is in scope.
- **AC-2.** Rows also cover a print between two `thaw` steps, two prints before a
  `thaw` (only this one fails without the repair), and any other place
  that AC-0 finds missing and that a source program reaches.
- **AC-3.** Undoing the repair makes the first row fail with `N0003`. CI is green.

## Stop

- A program that builds today is refused, answers differently or changes its
  object size.

Checks: 4 fired: the refused program and one control were built and run here with a
compiler of an older main; both answers match the report. 7 fired: the merged repair
of the same text is present and does not cover this program.
