---
id: RT-NATIVE-WRAPPED-EFFECT-KEEPS-ITS-NUMBER
title: "A native program stops with 'malformed borrowed process input' after it writes, opens a file in a bracket inside a buffer bracket, and writes again: one pending effect has two numbers, and the wrong one is written"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LANG-PRELUDE-BOOL-OPERATIONS-DERIVED]
github: null
origin: "runtime-implementer evt_3nmbq5tmzj4t5, from the red CI run of LANG-PRELUDE-BOOL-OPERATIONS-DERIVED. L1 (operator 2026-08-09). Steward-framed 2026-12-25."
---

# One pending effect keeps one number

## Objective

A program that writes inside a bracket, opens a resource there, and goes on with more
I/O runs natively to its end and equals `ken run`.

## Fixed inputs (main `fe37bfba2`)

- **The program:** `/workspaces/ken/tmp/bool-red/stops_on_main.ken`, with
  `src/a.txt` beside it. In a buffer bracket it writes a line, opens a file in an
  inner bracket that calls `sync`, and writes a line. `ken run` ends with exit 0.
  The native program prints up to `sync ok` and stops, exit 1. It stops on
  `9c0391a0f` and on the older language union too (Architect).
- **Cause** (`evt_3nmbq5tmzj4t5`). The inner bracket's continuation returns a console
  write, which the owner that reads it knows as member 11. An outer bind wraps the
  same effect as relay 17. `record_pending_vis_construct` writes a relay's number if
  any owner in the program lists its place, so 11 is overwritten. The owner then
  refuses 17. It fails closed.
- **The Boolean package** settles a range check while the program is elaborated,
  which puts more effects into this position. That is why 44 rows of
  `rt_parity_native` went red with it, and `buffered_copy` stops.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled** (`evt_6mb250zbwd77s`). The planner decides for each copy, from the
  contexts that read it, whether the copy keeps the member's number. The ruling gives
  the table, the three planner errors, the place and the field `kept_members`. The
  numbering does not change, and lowering takes no decision of its own.
- **AC-1.** `stops_on_main` equals `ken run`. So does `buffered_copy` with the
  conversion as the Boolean package writes it. `sh_wrapped.ken`
  (`/workspaces/ken/.scratch/arch-member/`) still builds and is equal. One row where
  a shared function's effect is read bare in one place and under a bind in another,
  or a statement that it cannot be written.
- **AC-2.** Two mutations: `kept_members` left empty stops `stops_on_main` again; the
  test over the whole program in place of the reader's, with the row that reddens, if
  any.
- **AC-3.** The sweep of the 739 programs against the base: none newly refused,
  stopped or different. The same sweep counts the copies that no reader lists, as
  section 3 of the ruling asks. CI is green.
- **AC-4.** The 44 rows are rerun with the repair and the Boolean package together,
  and the handoff lists each row that is still red. Those go to the Boolean package,
  by section 4 of the ruling.

## Not in this package

- `r1_readat_zero`, which the Boolean package turns into a refusal (`E0079`,
  `checked_computational_ih_slot_unconsumed`), is a separate question, on the thread
  of that package.

## Stop

- One of the three planner errors appears on a program.
- A program changes for the worse.

Checks: 3 fired: the merged packages with the same message were searched; each had
another cause. 7 fired: the program stops on main without the Boolean package.
