---
id: RT-NATIVE-RECURSIVE-RESULT-SHARED
title: "A recursive result used twice in a match arm runs once per use in a native build, so the work doubles at every level. Bind it once at the start of the arm's method"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-NODES-DOUBLE-PER-CONNECTION]
blocks: [LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT, RT-NATIVE-CHILDREN-RESULTS-SHARED, LANG-NATIVE-BIND-OVER-A-LISTED-RESULT]
github: null
origin: "Architect evt_3nj5q11qskac0, review of RT-NATIVE-NODES-DOUBLE-PER-CONNECTION. L1b (operator 2026-11-27). Steward-framed 2026-12-22."
---

# A recursive result is evaluated once

## Objective

In a native build, `recursive result for rest` runs once per level, however
many times the arm uses it.

## Fixed inputs (measured by the Architect)

- **The program.** `/workspaces/ken/tmp/arch-nodes-rows/fold/r3.ken`. Its
  `count` passes `recursive result for rest` to `keep`, which uses that
  argument twice. On the 65,536-node profile the native program exits 1 at
  depth 14. `ken run` completes 19.
- **The control.** `h2.ken` uses the recursive result once and runs to 40.
- **NODES-DOUBLE neither causes nor repairs this.** The base and its reference
  build both fail at 14. It binds repeated calls to recursive functions, not
  the result of a fold.
- **A program that does not end** (compiler of UNION-53):
  `/workspaces/ken/tmp/stw-choicename.x6NY/i_let.ken`. An arm has
  `let down : Int = recursive result for k`, and a function that is called twice
  reads `down`. With 15 levels native and `ken run` agree. With 30 levels `ken run`
  answers at once, and the native program was stopped after 30 s.
- **The same without a `let`:** `c_top_level_30.ken` in
  `/workspaces/ken/tmp/adversary-scratch/recursive-result-as-an-argument/` calls a
  function at the top level twice, each time with the recursive result. It does not
  end with the compilers of UNION-57 and UNION-58 (`evt_3er0s24nvkvh1`).
- **Still so with the compiler of UNION-71** (Steward, 2026-12-31): both programs
  ran natively for more than 14 s of processor time without an end, and `ken run`
  answers `i_let.ken` with exit 112.
- **Not tested:** the likely repair, one binding at the start of the method.
- A value that is a function or a host computation is outside this package;
  `LANG-NATIVE-ARGUMENT-EVALUATED-ONCE` covers copied arguments in general.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: where the second evaluation is created,
and the binding rule. Then the repair.

## Acceptance

- **AC-1.** `r3.ken` at depths 0, 1 and 19 equals the interpreter on the
  65,536-node profile. It fails at 19 on the base.
- **AC-1a.** `i_let.ken` with 30 levels ends natively and equals `ken run`. The row
  limits the processor time of the native program. A second row reads the result in
  one arm of the function only, and no call takes that arm.
- **AC-2.** Node counts at three depths grow by a constant per level, and
  `h2.ken`'s counts do not rise.
- **AC-3.** The rows of `rt_native_repeated_call_sharing` stay green.
  Reverting the repair reddens AC-1. CI is green.

## Stop

- The binding changes the order of effects, or makes an unused recursive
  result run.

Checks: 8 fired: one use against two uses, all else alike, separates 40 from
14.
