---
id: RT-NATIVE-RELAY-COPIES-CARRY-EVERY-ARM
title: "Every relay copy in an owner loop carries all of the handler's arms, so a native program with several brackets or handlers grows by megabytes. Share the arms between the copies, or stage only the copies that can reach the loop"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS]
blocks: []
github: null
origin: "Architect evt_731jc3mt4h790, a known cost of the ruled accept repair. L1b verify, operator 2026-11-27. Steward-framed 2026-12-25."
---

# One set of handler arms for an owner loop

## Objective

The size of a native program follows the code in it, not the number of relay
copies times the number of handler arms.

## Fixed inputs

- Each relay copy in an owner loop carries every arm of its handler. The first
  fixture below has 69 arms and, with the accept repair, 28 staged copies.
- Object sizes in bytes, measured by the Architect at `dc7ba0690` and with the
  accept repair `c3fb78ba6`. Not rerun by the Steward.

| Fixture | Before the repair | With it |
|---|---|---|
| `rt_checked_ih_fresh_result_population_p2` | 7,714,664 | 17,047,232 |
| `px11_option_inline` | 4,852,584 | 6,067,392 |
| `px11_stream_invocation_return` | 4,108,032 | 4,951,264 |
| `px12_monotonic_timer_native_replace` | 2,265,224 | 3,146,720 |

- **The accept repair is withdrawn** (2026-12-26): `main` cures that trap
  another way. So the right-hand column is no program that `main` will build.
  Measure the four fixtures on `main` first. If none is more than a tenth larger
  than on the left, close this package; there is nothing to repair.
- **Do not stage only the copies whose record is already written.** The
  Architect tried it, and it refuses the first fixture.
- The code is `emit_pending_vis_owner_loop` and
  `stage_static_response_owner_bodies` in `lowering/units.rs`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** For each fixture: the number of staged
  copies, the number that some path can reach, and the share of the object that
  the arms take. Then which of the two repairs, or both. If the arms take less
  than half of the growth, report that instead of a repair.
- **AC-1.** The four fixtures answer as before, and each object is no larger
  than in the "before" column. AC-0 may set another bound, with its reason.
- **AC-2.** A row builds one program with two brackets in a row and one with
  four, and compares the object sizes. The ruling fixes the bound. Undoing the
  repair breaks it.
- **AC-3.** Every row of `RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS` still
  passes. CI is green.

## Stop

- A program that builds today is refused or answers differently.

Checks: 3 fired: `docs/program/issues/` was searched for the two functions and
for relay copies; no node covers this. 8 fired: the size bound in AC-2 compares
two programs of one build, so a change elsewhere in the compiler does not
satisfy it.
