---
id: RT-NATIVE-A-CALLEE-WITH-TWO-ROOTS
title: "A recursive function whose body holds two folds or two steps one after the other builds natively, and the check that refuses it goes"
status: ready
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FOLD-IN-A-REPEATED-CALL]
blocks: []
github: null
origin: "verify-implementer 2026-12-30, evt_7501n6k4mzn7b: with the check switched off, 19 of 19 refused programs build and are right. Replaces RT-NATIVE-TWO-FOLDS-AFTER-A-RECURSIVE-CALL and RT-NATIVE-LOOPS-THAT-READ-TWICE-IN-ONE-ROUND. Steward-framed the same day. L1b."
---

# Two folds or two steps in one body

## Objective

A function that calls itself and folds two trees, or performs two steps in one round,
builds natively and equals `ken run`. Ordinary loops do this: read twice, add up two
trees.

## Fixed inputs

- **The check** is in `crates/ken-elaborator/src/erasure.rs`: more than one root of a
  called function is refused (E0079, `oriented_segment_split`) unless every two of
  them stand in different arms of one `match`.
- **What was built around it:** `performed_split_around_roots` finds such a pair
  ahead, and the caller lowers the whole program once more for each one. A program
  with 14 procedures that each read twice takes 52.5 s for 6.4 s
  (`/workspaces/ken/tmp/adversary-scratch/each-double-read-lowers-the-program-again/`).
- **With the check off** and the repair of `LANG-NATIVE-FOLD-IN-A-REPEATED-CALL` in,
  all of these build and equal `ken run` (`/workspaces/ken/tmp/fcall/p/`, `p2/`):

| Programs | Number |
|---|---|
| `int_two`, `two_folds`, `r5_two_after`, two more | 5 |
| loops that perform two steps in a round: `q_loop`, `x_app`, 12 random ones | 14 |

- **Not known:** why it is safe, and what the check protected when it was written.
- **Two programs lost since UNION-51:** `a_lost`, `a_lost_other_arm` in
  `/workspaces/ken/tmp/adversary-scratch/double-read-with-a-recursive-helper/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before the final code.** Which wrong program the check kept
  out, and what keeps it out now. If something still needs it, the check becomes
  exactly that.
- **AC-1.** The 19 programs, the two lost ones, `c_no_bind_around`, and
  `r5_two_after` with three folds, or with one fold before the call and one after,
  build and equal `ken run` for 0 to 3 words.
- **AC-2.** What was built around the check goes with it, if nothing else uses it:
  `performed_split_around_roots` and the further rounds. Then `a_14` takes one round,
  and the handoff gives its time. If it has to stay, the handoff says for what.
- **AC-3.** Random loops with two steps and random bodies with two folds, at least
  1,000 that the check refuses today: no wrong answer, no wrong order of effects, no
  crash.
- **AC-4.** Programs that build today give the same object, or the difference is
  shown and explained. `kv_service` is one of them.
- **AC-5.** The rows that hold the refusal change into rows that build
  (`rt_native_recursive_callee_multi_root_segment` and others: search by the text).
- **Mutation:** the check back in turns the rows of AC-1 red. CI is green.

## Stop

- One wrong answer or one lost effect that the check would have kept out and AC-0 did
  not foresee.
