---
id: RT-INTERP-FUNCTION-TYPE-CAST
title: "ken run stops with \"program evaluated to an open hole\" on a closed, checked program whose indexed match returns a function that takes an indexed argument. The kernel and the native build give the right value. Evaluate a cast between two function types"
status: ready
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding 1, evt_2cp4kdpghc88f, on LANG-CONVOY-PARAMETER-PREMISE-ARROW-GOAL (de1b1030c). Reproduced by the Steward at 3ce2bbccd. L3 foundation. Steward-framed 2026-12-22."
---

# A cast between function types evaluates

## Objective

`ken run` gives the value the kernel computes for a closed checked program
whose match arms are cast at a function type. The interpreter is the oracle
for the native backend, so it must not fail where the backend is right.

## Settled inputs (main `3ce2bbccd`)

- **The program.** With the usual `Fin : Nat → Type` family:

  ```ken
  fn s (n : Nat) (x : Fin n) (y : Fin n) : Fin n → Nat =
    match x {
      FZero m ↦ match y { FZero _ ↦ λz. Suc Zero; FSuc _ j ↦ λz. Suc Zero };
      FSuc m i ↦ match y { FZero _ ↦ λz. Suc Zero; FSuc _ j ↦ λz. Suc Zero }
    }
  ```

  Printing `s 3 f0 f0 f2` in ticks: `ken run` exits 1 with `X0002`, "program
  evaluated to an open hole (Unknown)". The native program prints one tick.
  The same program at goal `Nat → Nat` runs in both.
- **The site.** `cast_reduce_in` (`ken-interp/src/eval.rs`) returns
  `Unknown` unless the endpoints agree. `values_agree` has an arm for
  `SigmaTy` and none for `PiTy`, and there is no push through a function type.
- **The rule.** Spec 16 §3.2 gives the function-type reduction, and spec 42
  §3.6 requires a canonical value for a closed program. Treat returning the
  function unchanged as unproven: the Adversary's switch that did so gave the
  right count on 12 programs, but it ignores the domain and codomain casts.
- `LANG-REFINEMENT-SUBSET-SIGMA` recorded the gap as carried; no WP owns it.

## Deliverable

A cast between two function types evaluates as the kernel reduces it, on every
path that uses `cast_reduce_in`.

AC-0 is ruled in `evt_2hynfknb2qg5v`: push function types as an ordinary
closure, add a `PiTy` arm that says only "not refuted", and cast a
constructor field whose types differ without being refuted. Casts between
pair types are out; they belong to `RT-INTERP-PAIR-TYPE-CAST`. The kernel gap
is `KERNEL-CAST-REDUCE-INDUCTIVE-SCRUTINEE`. Neither holds this WP.

## Acceptance

- **AC-1.** The program above, its `Nat → Fin n` twin, and a row where the
  argument or result must itself be cast at a changed index run to the
  kernel's value. The last row is z01 and must be red if the cast is
  dropped. r10, r17 and p05 cover a function inside `Opt`. h01 is pinned as
  `Unknown`.
- **AC-2.** An applied function whose cast is truly stuck still reports the
  hole; it does not return a wrong value.
- **AC-3.** The native build of each AC-1 row except z01 gives the same
  output, and CI is green. Native cannot show a parameter, which is what z01
  reads.

`METADATA` `793c07bb1` and `INTERP` `33e575f11` also edit `eval.rs`. Expect
one rebase.

## Stop conditions

- The kernel does not reduce the cast either: stop to the Architect.
