---
id: RT-NATIVE-LARGE-INTEGERS-SEARCHED-ONE-BY-ONE
title: "Each new integer of more than 64 bits is compared with every earlier one in native code, so a loop over large integers takes quadratic time"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_7xaqvv9rra3cq. L1. Steward-framed 2026-12-28."
---

# A loop over large integers takes linear time

## Objective

A native loop over integers beyond 64 bits is at least as fast as `ken run`, and
its time grows with the number of steps.

## Fixed inputs (Adversary, on `96d5ec64f`; older than UNION-25)

`x := (x*x + 1) mod M`, tail recursive, whole-process time. `large` has
`M = 10^30 + 57`, `small` has `M = 10^9 + 7`. Programs and `run.sh KEN LIB_A
[LETTERS...]` are in
`/workspaces/ken/tmp/adversary-scratch/large-integers-are-searched-one-by-one/`.

| Steps | native, large | native, small | `ken run`, large |
|---|---|---|---|
| 2,000 | 0.79 s | 0.54 s | 2.63 s |
| 8,000 | 3.87 s | 0.52 s | 3.59 s |
| 16,000 | 29.92 s | 0.57 s | 4.28 s |

- **Every value is right.**
- **Cause, read by the Steward too:** `define_intern` in
  `crates/ken-runtime/src/native_int_clif.rs` walks the arena's whole list for an
  equal value before it adds one. By the Adversary's reading `define_resolve`
  walks the same list to find an operand by its slot.
- **A library has it too:** the integers live in the caller's activation, so each
  call makes the later ones slower (10,000 calls 3.5 s, 5,000 calls 0.4 s).

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: how an integer is found by its slot and whether
equal integers must share one at all. Then the change. **Freeing integers that
nobody uses any more is not in this package**, unless the ruling finds it is the
smaller change.

## Acceptance

- **AC-1.** 32,000 steps of `large` take at most 2.5 times as long as 16,000, with
  the start-up time taken off. A row in CI counts the work and does not measure
  time.
- **AC-2.** Equality and order of large integers are as before, also for two equal
  values that were made in two ways and for values from both sides of a library
  call. The digest of the runtime's layouts changes if a layout does.
- **AC-3.** The `small` loop takes no longer than before. CI is green.

## Stop

- Somewhere the equality of two large integers is decided by their slots, and the
  change would alter that.

Checks: 4 fired: the search in `define_intern` was read in the source. 8 fired:
`small` differs from `large` only in `M`, and its time does not grow.
