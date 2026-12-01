---
id: RT-CONVOY-MOTIVE-GATE-SCOPE
title: "RT-NATIVE-INDEXED-CONVOY-LOWERING widened the index-only motive gate past the convoy: a non-convoy recursive match whose arms return a function now passes admission as IndexDependent and reaches native object emission, which refuses it with an internal closure-arity N0003 instead of the named E0075 admission refusal. Restore the admission refusal for every function-valued motive the convoy lane does not lower, so a closure-arity disagreement is not reachable from checked source"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_614png0dh80ds on 0229a9496 (RT-NATIVE-INDEXED-CONVOY-LOWERING): the gate widened past the frame's 'index-convoy motive admission' scope, fail-closed today, and whether an arity coincidence executes is unmeasured. L1 Linux ABI program, native lowering. Steward-filed per COORDINATION section 2."
---

# Function-valued motives outside the convoy refuse at admission

## Objective

A recursive match whose motive is a function type, and which the convoy
lane does not lower, refuses at admission with the named
`unsupported_dependent_motive` (E0075) refusal again. The convoy rows the
indexed-convoy node admitted stay admitted and keep their parity.

## Settled inputs (main `235ce43d2`; Adversary `evt_614png0dh80ds`)

- **The widening.** `index_only_type` (`checked_core.rs:4934`) accepts any
  Π telescope whose dependence is index-only, and
  `inspect_non_dependent_motive` (`:4953`) classifies such a telescope as
  IndexDependent when no `Eq` leads it. On the node's base a function-valued
  body was classified Dependent and refused E0075 (`:699`; the refusal
  test `body_view_rejects_unsupported_dependent_motive` is at `:7827`).
  The node pins the new classification in
  `decoded_function_valued_vec_motive_without_equation_is_index_dependent`
  (`:7753`).
- **The repro.** The convoy issue's `Vec` and `sumV`, plus
  `addAll (n : Nat) (v : Vec Int n) : Int -> Vec Int n`, which returns
  a lambda from each arm and recurses through `addAll m xs x`. The
  interpreter returns (0, ""). The native build refuses N0003:
  "ObjectEmission/checked_process_object: unsupported runtime-IR
  lowering: Call: closure expects 2 args but call provides 3".
- **Unmeasured.** Results with two lambdas, a recursive call that swaps its
  arguments, and non-recursive variants. Whether any arity coincidence
  builds and executes is open.
- **Controls.** Convoy zips that consume the second vector's elements
  agree natively with the interpreter.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The motive classification and its pins in `checked_core.rs`, the addAll
row and the unmeasured shapes as tests. No change to convoy lowering, and
no IH-arity raising or partial-IH lane.

## Acceptance

- **AC-0 (D0, then Architect, before code).**
  - Run the repro and the three unmeasured shapes natively on the base,
    and report for each: built, executed, or refused, with the cause.
  - The Architect rules the exact admission predicate: which
    function-valued motives the convoy lane lowers, and which refuse
    E0075.
  - If any shape builds and executes with output different from the
    interpreter, stop and report it as a soundness finding first.
- **AC-1.**
  - addAll and every shape AC-0 rules out refuse at admission with E0075.
  - The convoy node's W1, W2', W3 and W4' rows keep their outcomes.
  - The re-pinned classification test states the ruled predicate.
- **AC-2.** Revert the predicate: addAll again reaches emission and the
  N0003 text. Restore byte-identically.
- **AC-3.** Each touched test target passes on the exact candidate by
  name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- A shape executes natively with output that differs from the
  interpreter (report it first).
- The predicate needs a kernel, surface or trust change.
- Restoring E0075 would refuse a row the convoy node admitted and
  pinned.

Checks: 6 fired. The finding names one measured repro and three
unmeasured shapes; AC-0 measures all four before the ruling. 8 fired.
AC-2's revert returns addAll to the emission-time N0003, so a fix that
only rewrites the pin fails it.
