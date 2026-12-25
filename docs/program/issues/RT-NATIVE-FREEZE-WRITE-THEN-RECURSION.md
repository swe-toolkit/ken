---
id: RT-NATIVE-FREEZE-WRITE-THEN-RECURSION
title: "native-build refuses a program that takes octets from a buffer, performs one more step, and then calls a recursive function: a check of the finished code says that a call's result may have been overwritten"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_3x4xbt0mk6jeg, hunt of 8f1564fb8; older than that landing. Reduced by the Steward 2026-12-25. L1b. Steward-framed 2026-12-25."
---

# Take octets, write, then loop

## Objective

A program that calls `freeze`, performs another step, and then calls a recursive
I/O function builds natively and equals `ken run`.

## Fixed inputs (main `8f1564fb8`)

The refusal is `N0004`, "a call-result obligation's Result load is reachable without
the current producer or after a clobber", from `verify_all_paths_memory_current`
(`crates/ken-runtime/src/cranelift_backend/lowering/units.rs`). Programs, `run2.sh`
and `res.txt` are in `/workspaces/ken/tmp/stw-freeze.JVi7`. All run inside
`withBuffer`; `spin` is a recursive function that writes its arguments.

| Program | Steps | Native |
|---|---|---|
| `a_orig` | `thaw`, `freeze`, write, `spin` | refused |
| `b_put_frozen` | the same, and the write prints the octets | refused |
| `i_freeze_twice` | `thaw`, `freeze`, `freeze`, `spin` | refused |
| `f_quiet_loop` | as `a_orig`, and `spin` writes nothing | refused |
| `g_loop_then_nothing_in_err` | as `a_orig`, without a match on what `freeze` gave | refused |
| `c_no_write` | `thaw`, `freeze`, `spin` | builds, equal |
| `d_no_loop`, `e_two_writes_no_loop` | `thaw`, `freeze`, one or two writes | builds, equal |
| the Adversary's `control_thaw_twice` | `thaw`, `thaw`, write, `spin` | builds, equal |

- So it takes three things in this order: a `freeze`, one more step, a call of a
  recursive function.
- **Not known:** whether the code really overwrites that result, or the check is too
  strict. In the first case the check prevents a wrong answer.
- The language union (`afbe5fd6c`), BRACKETS (`c15208dc6`) and LIST-HEAD
  (`b04107808`) refuse it too. `RT-NATIVE-PRINT-THEN-THAW-LIST-OWNER` was not tried.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which instruction the check takes for the
  clobber, whether it can write to that place at run time, and the repair on the side
  that is wrong.
- **AC-1.** The five refused programs build and equal `ken run`, with no argument and
  with two. The others still do.
- **AC-2.** One row reads a file in pieces through one buffer, prints each piece, and
  calls the reading function again. If something else refuses it, quote that.
- **AC-3.** If the check changes, a finished body in which the result is really
  overwritten is still refused, by a unit test. CI is green.

## Stop

- The repair takes a store out of the check without showing that it cannot reach the
  result.

Checks: 9 fired: each of the three steps has a program without it that builds. 7
fired: the reported program is an AC-1 row. 3 fired: no node in `docs/program/issues/`
names this text for a source program.
