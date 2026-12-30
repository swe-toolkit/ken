---
id: RT-NATIVE-LOOPS-THAT-READ-TWICE-IN-ONE-ROUND
title: "A loop that reads twice beside a helper that calls itself is refused, and each such loop makes a build lower the whole program once more"
status: closed
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOICE-BETWEEN-PAIRS-HOLDS-A-NESTED-FOLD]
blocks: []
github: null
origin: "Adversary 2026-12-30 on UNION-59, evt_7x1qjdt9a25m3 (the refusal, lost since UNION-51) and evt_6rpa5ft4yfr1 (the time). Steward reproduced the refusal, read the code and framed it the same day. L1b."
---

# Loops that read twice: the last lost build, and one round

## Objective

A program that UNION-50 built and that is refused since builds again. And a program
with N procedures that each read twice is lowered at most twice, not N + 1 times.

## Fixed inputs

**The place in the code,** for both: the loop in
`crates/ken-elaborator/src/erasure.rs` that ends at "takes one round". It lowers the
program and asks `performed_split_around_roots` for one bind that the next round
leaves as data.

**The refusal.** Programs and `run.sh KEN LIBSUPPORT_A CATALOG [NAME...]` in
`/workspaces/ken/tmp/adversary-scratch/double-read-with-a-recursive-helper/`:

| Program | UNION-50 | UNION-59 |
|---|---|---|
| `a_lost`, `a_lost_other_arm` | build, right | refused, `host_computation_as_data` |
| `b_flat_helper`: the helper does not call itself | builds | builds, right |
| `b_no_match_beside_the_helper`, `b_one_read_after` | build | build |
| `c_no_bind_around`: no bind around the pair | refused, `oriented_segment_split` | refused, `host_computation_as_data` |

By reading, not measured: the function takes the nearest performed bind around the
two roots. The next round lowers that one as data, but it holds a call of a procedure
that performs and calls itself, which cannot be data. That round ends in an error,
and the `?` hands it out. A bind further out could be data. The ruling
`evt_40zwecjf68n9v` counted on a next round here.

**The time.** Processor seconds of a native build, optimized compiler of UNION-59.
`a_N` has N procedures that each read twice, `b_N` the same without such a pair.
`/workspaces/ken/tmp/adversary-scratch/each-double-read-lowers-the-program-again/`:

| N | `a_N` | `b_N` |
|---|---|---|
| 3 | 4.1 | 1.9 |
| 6 | 10.1 | 2.9 |
| 10 | 25.7 | 4.4 |
| 14 | 52.5 | 6.4 |

The function sees every pair in every procedure and gives back one place. One
procedure with 2, 4 and 8 such arms takes 3.3, 6.8 and 18.8 s.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. A bind is left as data only if it can be data. If the nearest cannot, the next one
   outwards is taken. If none can, the refusal is the one about the two reads.
2. One round finds every place that does not depend on another: places in different
   procedures, and in different arms of one match.

## Acceptance

- **AC-0.** How the code knows that a bind can be data, to the Architect before the
  code is final.
- **AC-1.** `a_lost` and `a_lost_other_arm` build and equal `ken run` for 0 to 3
  words.
- **AC-2.** `c_no_bind_around` is refused with `oriented_segment_split` again.
- **AC-3.** `a_14` and the procedure with eight arms take two rounds. A row states
  the number of rounds.
- **AC-4.** The objects of `a_3` to `a_14` and of the rows of
  `RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD` are the same as before.
- **AC-5.** Random loops with a helper that calls itself: none that UNION-50 builds
  is refused. The handoff gives the number.
- **AC-6.** Mutations, each red on a named row: the nearest bind is taken always; one
  place is given back in a round. CI is green.

## Stop

- Whether a bind can be data is known only after it was lowered.
- Two places in different arms do depend on each other. Then take the procedures
  alone, and say what the arms cost.

Checks: 7 fired: `a_lost` was built here: UNION-50 7, 7, 7 as `ken run`, UNION-59
refused. 2 fired: the function has one caller, the loop. 9 fired: `b_N` has the same
loops and reads and needs no extra round.

**Closed 2026-12-30, not built:** `RT-NATIVE-A-CALLEE-WITH-TWO-ROOTS` removes the
check that both packages worked around, and takes over their programs.
