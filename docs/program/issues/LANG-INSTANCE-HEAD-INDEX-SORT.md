---
id: LANG-INSTANCE-HEAD-INDEX-SORT
title: "An instance head variable is always bound at Type0, so `instance DecEq (Fin n)` is refused (K0004, expected Nat, found Type 0). Bind each head variable at the sort its position in the head demands"
status: ready
owner: language
size: M
tier: T2
gate: architect
depends_on: []
blocks: [CAT-VECTOR-FIN-DECEQ]
github: null
origin: "CAT-VECTOR-FIN-DECEQ AC-0 stop (foundation-implementer evt_14h1n05mtj4g0, foundation-leader evt_2y2n3fjf6dpxy), routed to Language per Architect evt_5q0twye3n90tg; Spec confirms no /spec gap (evt_43r23yzgw525f). Steward-framed, 2026-12-15."
---

# Instance head variables at their positional sort

## Objective

An instance whose head has a value-indexed variable, such as
`instance DecEq (Fin n)` with `n : Nat`, elaborates and resolves. Heads
whose variables sit only in `Type` positions behave as they do today.

## Settled inputs

- **Measured refusal** (base `1181381ba`, evt_14h1n05mtj4g0). The real
  head in Vector and a law-free scratch `instance Probe (Idx n)` both fail
  with `K0004 KernelRejected { TypeMismatch { expected: Dg70, found: Type 0 } }`
  over the instance span. The closed head `Probe (Idx (Suc Zero))` checks.
- **Mechanism.** `crates/ken-elaborator/src/resolve.rs:244-245`:
  `head_params` are "implicitly bound at `Type0`". `push_type0_params`
  does the binding in `elab.rs` (about :21776, :21836, :21933).
- **Spec.** `spec/30-surface/33-declarations.md` §5.3-5.4 and
  `39-elaboration.md` §6.1-6.3 give no sort for head variables, so the
  Type0 default is an implementation choice, not a contract. Spec-leader
  evt_43r23yzgw525f: no `/spec` work is needed.
- **Consumer.** CAT-VECTOR-FIN-DECEQ, then APP-COREUTILS-TSORT.

## Acceptance

- **AC-0. Architect design ruling.** Choose between inferring each head
  variable's sort from the constructor telescope position it fills, and
  an explicit binder form. A new surface form is a Spec amendment first
  (stop condition). The ruling names where resolution (§6.2) matches a
  value-indexed argument, for example `DecEq (Fin 3)` against
  `DecEq (Fin n)`.
- **AC-1.** Pins in `crates/ken-elaborator/tests`:
  - `instance Probe (Idx n)` over `data Idx : Nat → Type` checks, and a
    use at `Idx (Suc Zero)` resolves to it;
  - a variable used at two different sorts in one head is refused with a
    diagnostic that names it;
  - an existing type-parameterised head, such as `DecEq (Pair a b)`,
    still checks and resolves unchanged.
- **AC-2.** Mutation: forcing every head variable back to `Type0` turns
  the first AC-1 row red on its K0004 assertion. Restore turns it green.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The ruled form needs new surface syntax: stop, and the Steward routes
  the Spec amendment first.
- The fix changes the kernel or the trusted base.

Checks: 4 fired: the obligation `instance Probe (Idx n)` with
`n : Nat` was written and refused on 1181381ba, and the closed head
checks, so the gap is the head variable's sort. 3 fired: `head_params`
reaches `resolve.rs`, `modules.rs` (:4505) and `elab.rs` (:21030 onward),
and all of them are in scope. 8 fired: the AC-1 pin uses a fresh
family, so a fix that special-cases `Fin` stays red.
