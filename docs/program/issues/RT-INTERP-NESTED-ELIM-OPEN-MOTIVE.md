---
id: RT-INTERP-NESTED-ELIM-OPEN-MOTIVE
title: "Since KERNEL-NESTED-IOTA, ken check admits a nested-family match whose motive mentions an outer variable, but the interpreter still builds the method type with the closed wrapper and goes Neutral: ken run fails H0003 where native-build exits 33. Make ken run reduce these matches as native does"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-NESTED-IOTA-OPEN-CONTEXT-METHODS, RT-INTERP-CONSTANT-STACK-RECURSION]
blocks: []
github: null
origin: "Adversary post-merge report evt_5jg27bc47xa2s F1 on 5d8ad64ca (2026-12-10). Backend divergence on a program the merge newly admits. Steward-framed."
---

# The interpreter reduces nested matches with an open motive

## Objective

A program that `ken check` accepts gives the same result under `ken run`
as under `ken native-build`, for a match on a nested inductive whose
motive mentions an outer variable. KERNEL-NESTED-IOTA made the kernel
accept these; the interpreter was left behind.

## Fixed inputs (measured by the Adversary on `5d8ad64ca`)

- **Repro:** `p5_openret_noih.ken` (no IH) and `p4_openret.ken` (lifted
  IH) in `/workspaces/ken/tmp/adv-niota-5d8ad64ca/`. Both run from
  `crates/ken-cli/tests/fixtures/`. `pick (a : Type) (x : a) (y : a)
  (r : LiftRose) : a` over `data LiftRose = LiftLeaf | LiftNode (Bag
  LiftRose)`.
- **Before the merge:** `ken check` rc 1, K0001. **At `5d8ad64ca`:**
  `ken check` rc 0; `ken run` rc 1, H0003 "malformed ExitCode::Failure
  payload"; native-build exits 33.
- **Control:** `c5.ken` has the same shape with return type `Nat`. It
  exits 33 under `ken run` before and after. Motive openness is the only
  varied axis.
- **Site:** the interpreter's Elim-on-Ctor arm calls
  `method_type(globals, ind, k, motive, params, level_args)` with an
  empty context and maps `Err` to `EvalVal::Neutral`. It uses the result
  for the arity check and for the IH domain's head former (support
  sort). On main this is `crates/ken-interp/src/eval.rs:1252`; after
  RT-INTERP lands it is `eval/machine.rs:860`. Start from the RT-INTERP
  landing.
- This is the A4 stop condition of the kernel node: a consumer that has
  no typing context for its motive. The interpreter holds values in its
  env, not types.

## D0 (Architect, before code)

Rule how the interpreter gets the method arity and each IH domain's
head former without a typing context for the motive. Two shapes are
visible: derive both from the constructor declaration and
`recursive_shapes`, which do not depend on the motive; or carry enough
context into the arm. Rule one.

## Acceptance

- **A1.** `p5` and `p4` as pinned CLI rows: `ken run` exits 33, equal
  to native-build. Reverting the fix reddens both with H0003.
- **A2.** `c5`, and the existing interpreter and nested-iota rows, stay
  green.
- **A3.** `git grep 'method_type(\|iota_reduct('` outside `ken-kernel`
  and `ken-elaborator` at the candidate. Each caller that is given a
  runtime or open motive is named and either fixed or shown closed.

## Stop conditions

- The ruled shape changes what `ken check` accepts: return it to the
  Architect.
- The interpreter needs a typing context that D0 did not give.

## Not in scope

Adversary F2 (same report): a polymorphic match on a parameterized
nested family (`PRose a`) is still refused, now with K0004 `Type 0` vs
`Type u0` at the elaborator's motive-level check. It fails closed.
Receipts are `p1_poly.ken`, `p3_noih.ken` and the control
`p2_closedpar.ken` in the same directory. It is a residual of the
kernel node, not part of this fix.

Checks: 3 fired: `git grep 'method_type('` over `crates/ken-interp` at
`f21041db7` gives one caller, `eval/machine.rs:860`, still the closed
wrapper; A3 covers the other crates. 4 fired: the obligation the
interpreter needs is the method arity and the head former of each IH
domain. It has values, not a typing context, so D0 rules the source
before code.
