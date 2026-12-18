---
id: LANG-ELAB-NESTED-PATTERN-ARITY-PANIC
title: "Elaborator repair: a nested constructor pattern with the wrong arity, or a scrutinee type with an under-applied family, panics ken check instead of returning a diagnostic"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Found by the foundation implementer during CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE (repros /workspaces/ken/tmp/fi-readrange/); routed out of that WP at foundation-leader's request evt_1f46rp525xkmv. Architect triage evt_jts50xrd2g5z: elaborator defect, kernel unaffected. L1b language. Steward-framed 2026-12-18."
---

# Nested pattern arity mismatches panic `ken check`

## Settled inputs (measured with a debug `ken` built at `18306cbf6`)

Repro files are in `/workspaces/ken/tmp/fi-readrange/`. Copy them into
the WP as test inputs; the directory is scratch.

- `arity_nested.ken`: `Err (MkTriple _)` against a three-field
  constructor, nested under `Err`. `ken check` exits 101: panic at
  `crates/ken-elaborator/src/elab.rs:27021` (`real_pats[0]` in
  `prepare_current_or_rows`, so an empty pattern row is reached).
- `arity_nested_type.ken`: scrutinee type `Result (Triple Bool) Int`, where
  `Triple` takes two parameters, plus a nested match. Exits 101: panic at
  `crates/ken-kernel/src/subst.rs:264` (`params[p_idx]` out of bounds in
  `subst_outer`).
- Controls: the same arity error at top level (`arity_pattern.ken`) gives
  E0060 `Internal("dependent match (AC4): constructor arity mismatch")`,
  and the under-applied type without a match (`arity_type.ken`) gives
  K0004 `TypeMismatch`. Neither panics.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- **Repair (Architect triage `evt_jts50xrd2g5z`, at `417c6abce`):** the
  elaborator does not kind-check signature binder types before using them.
  Check each signature binder type against a sort when the signature is
  elaborated, before the body, so every downstream `peel_app` consumer sees
  only well-kinded types. Do not guard the 29 `peel_app(` sites one by one.
  The subst.rs panic is reached from `build_ctor_buckets_once`
  (elab.rs:27956) via unchecked `params0` (elab.rs:27583-27598, and
  `&args[..m0]` at :27702).
- The elab.rs:27021 panic (`arity_nested.ken`, pattern arity, not a type
  arity) may have a separate cause in OR-row preparation. Name it first and
  repair it at its owner in the same WP.
- **Must not move:** `ken-kernel` (its checker already guards
  `subst_outer`, check.rs:742); `trusted_base()`; the outcome of any
  program that checks today.

## Deliverable

Both repros return a non-panicking diagnostic from `ken check` (exit 1).
Name each panic's cause first, then repair at the owner.

## Acceptance

1. **No panic.** Each of `arity_nested.ken` and `arity_nested_type.ken` is
   a ken-cli test row asserting exit 1, a diagnostic naming the arity or
   type mismatch, and no `panicked` in stderr. Both rows are red at base.
2. **Root check bites.** The non-nested twin (`arity_type.ken`) gives the
   same rejection it gives today. Mutation: remove the new signature kind
   check; `arity_nested_type.ken` panics again. Restore.
3. **Siblings.** One row each for: a nested arity error with too many
   subpatterns, a nested error under a second constructor (`Ok`), and an
   under-applied family in a match's annotated return type. Each exits 1
   without a panic. Well-formed nested matches over the same types check,
   with output unchanged.

## Stop condition

Stop and report if the signature-time kind check rejects a program that
checks today, or if the 27021 panic needs a kernel change.

Checks: 4 fired: both panics reproduced with a built `ken` (rc 101 at
elab.rs:27021 and subst.rs:264); both controls give rc 1 diagnostics. 7
fired: AC-3 names the sibling shapes (too many subpatterns, second
constructor, return-type position).
