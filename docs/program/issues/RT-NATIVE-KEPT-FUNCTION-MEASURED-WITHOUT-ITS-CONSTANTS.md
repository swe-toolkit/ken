---
id: RT-NATIVE-KEPT-FUNCTION-MEASURED-WITHOUT-ITS-CONSTANTS
title: "A native build that took 4 seconds does not end any more, or is refused for its size: a function is written out for every value of an argument that each caller gives as a constant"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-NEEDS-ITS-ARGUMENT]
blocks: []
github: null
origin: "Adversary evt_10hpma4tt1q7f on UNION-24 (5fb93405b), a regression. Steward-framed 2026-12-27."
---

# Choosing what to compile once costs no more than the program

Merged as `592dee0eebf2130cd2adeb1349afa8060afddc40` (PR #6511).

## Objective

A program that built before `RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL`
builds again, in about the time it took then, and `env` still builds.

## Fixed inputs

- **The program:** a chain of small functions hands a constant `m` down. Each link
  answers `Option Int`, and `top` turns the last answer into an `Int`:

```text
fn c1 (m : Mode) (n : Int) : Option Int = match m {
  Fast ↦ c0 m (add_int n 1);
  Slow ↦ match leq_int n 1 { True ↦ c0 m (add_int n 2); False ↦ c0 m n } }
fn top (m : Mode) (n : Int) : Int = match c12 m n { None ↦ 0; Some x ↦ x }
... top Fast n ...
```

- **Measured** by the Adversary; programs and `run.sh KEN LIB_A` in
  `/workspaces/ken/tmp/adversary-scratch/kept-function-is-written-out-whole/`:

| Program | Build on `e83cf08a1` | Build on `5fb93405b` |
|---|---|---|
| `chain6`, `top Fast n` | 3.4 s | 9.7 s |
| `chain12`, `chain20` | 3.5 s | not ended after 120 s |
| `chainslow8`, `top Slow n` | 4.8 s | N0002 after 58 s, "too large for Cranelift register allocation" |

- **The repair of the first regression does not cover it.** With the compiler of
  `RT-NATIVE-KEPT-FUNCTION-NEEDS-ITS-ARGUMENT`, `chain6` builds in 10 s and
  `chainslow8` had not ended after 90 s (Steward).
- **Cause, from reading:** `kept_functions` in
  `crates/ken-elaborator/src/omega_erasure/kept_functions.rs` measures `top` by
  its normal form with `m` unknown. Every arm of every link is written out, three
  times as many for each link. With `m` known, a link is one line. The links
  answer `Option Int`, so none is kept, and measuring callees first does not help.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule. Two costs are to be bounded: the
  time of the measurement itself, and the size of a function that is kept although
  each of its calls would be small. Say what happens to such a chain when `m` is
  known only at run time, which was so before too.
- **AC-1.** The four programs build and equal `ken run`. `chain20` takes no more
  than a quarter longer than on `e83cf08a1`.
- **AC-2.** The functions kept in `env`, `mv` and `cp` stay the same by name, or
  each one lost is explained. `env` builds.
- **AC-3.** A row with a chain long enough that the build would not end without
  the repair, with a limit that CI can hold. The repair undone turns it red. The
  rows of the two packages before this one stay green. CI is green.

## Stop

- `env` is refused again.

Checks: 9 fired: the constant and the length of the chain are the only things that
vary. 7 fired: the repair of the first regression was tried on two of the
programs.
