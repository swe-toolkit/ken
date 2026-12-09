---
id: RT-INTERP-LAZINESS-WITNESS
title: "The ken-interp branch-laziness oracle tests use store absence as their witness, and since RT-INTERP-INTERN-COMPOUND-COST evaluation never interns, so an interpreter that evaluates every eliminator method passes all of them. Give them a witness that eager evaluation of an untaken arm changes"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-INTERP-INTERN-COMPOUND-COST]
blocks: []
github: null
origin: "Measured product defect: Adversary mutation evt_63aynf25w9qp7 on 2e160e4ae (2 of 3 laziness tests caught eager methods at the base, 0 of 3 at the tip). Steward-filed per COORDINATION section 2."
---

# Laziness oracles fail on an eager interpreter

## Objective

The three `runtime/evaluation` laziness rows in ken-interp fail when the
interpreter evaluates an untaken eliminator method, and pass on the
current lazy interpreter.

## Fixed inputs (main `cb86a88c4`; anchors perishable)

- **Contract.** `conformance/runtime/evaluation/seed-evaluation.md`,
  rows `lazy-if-taken-arm-only`, `lazy-match-taken-branch-only` and
  `shortcircuit-and-or`: the untaken method `Y` is **not evaluated** and
  is absent from the evaluation trace (`42 §2`, `§3.3`).
- **Defect.** The tests in `crates/ken-interp/src/lib.rs`
  (`lazy_if_taken_arm_only` near `:786`, `lazy_match_taken_branch_only`
  near `:874`, `shortcircuit_and_or` near `:944` and `:986`) assert
  `store.intern(&Y) == New`. Since `2e160e4ae` no evaluation path calls
  `k3.intern`. Its two non-test callers are the raw `EvalStore::intern`
  wrapper (`crates/ken-interp/src/eval.rs:190`) and `EvalStore::publish`
  (`eval.rs:194`), and neither has an evaluator caller (implementer
  stop, approved `evt_1k7wqq8zvvdjs`). The remaining calls are tests. So
  the witness is `New` whether `Y` ran or not.
  `lazy_match_taken_branch_only` was already blind at the base: its
  untaken arm is a lambda, which evaluates to a closure.
- **Mutation** (Adversary `evt_63aynf25w9qp7`): one line in the Elim arm
  before `elim_reduce` (`eval.rs` near `:3012`),
  `for m in methods.iter() { let _ = eval(env, m, globals, store); }`.
  At the tip the ken-interp lib suite is 118/118 green.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

`crates/ken-interp` (the three tests, plus any test-visible witness the
fix needs in `eval.rs`). Must not move: the evaluation semantics, and the
INTERN cost rows (no per-step work added to the production eval path).

## Deliverable

A witness that a wrongly evaluated untaken arm changes, used by all four
assertion sites. Best current hypothesis: a test-observable evaluation
trace or counter keyed to the untaken subterm, or an untaken arm whose
evaluation is itself observable. The choice is the ring's, inside the
scope above.

## Acceptance

1. **Red on eager.** With the mutation above applied, each of the three
   rows fails at its laziness assertion (all four sites, including the
   lambda arm of `lazy_match_taken_branch_only`). Revert, and all pass.
2. **Discriminating witness.** For each site, name the witness value on
   the lazy run and on the mutated run; they differ.
3. **No production cost.** The witness adds no work to `eval` outside
   test configuration, or the INTERN growth rows still pass on the tip
   (QA measures).

## Stop condition

If no witness can observe evaluation of an untaken arm without changing
evaluation semantics or adding production cost, hand back with the
attempted witnesses and why each fails.
