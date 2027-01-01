# Runtime conformance — seed cases

Format: `../README.md`. These pin the runtime corrections (typed values, not
uniform f64), durable canonical bytes for closure-free canonical data, private
runtime representation, and the runtime-local opaque callable boundary.

## runtime/values/equal-canonical-values-same-durable-bytes
- spec: `spec/40-runtime/41-values.md §2,§4`
- given: two independently-constructed structurally-equal closure-free
  canonical compound values
- expect: they compare equal and produce identical durable canonical bytes;
  copying, sharing, and interning are not observed
- why: durable canonicity and extensional equality are independent of storage.
  Ordinary closures and aggregates containing them remain outside this
  canonical contract; `values/README.md` pins that boundary.

## runtime/values/scalars-retain-distinct-types
- spec: `spec/40-runtime/41-values.md §1`
- given: an `Int`, a `Bool`, a `Float`
- expect: each retains its declared type and behavior, not a uniform `f64`;
  boxing and immediacy are private
- why: the "every value is an f64" model is not Ken's.

## runtime/values/int-small-to-bignum
- spec: `spec/40-runtime/41-values.md §1`, `35 §1`
- given: an `Int` computation that grows past a machine word
- expect: the value stays exact and preserves its durable canonical bytes;
  the physical promotion form is not observed
- why: arbitrary-precision `Int` permits a private small-integer fast path.

## runtime/evaluation/canonicity
- spec: `spec/40-runtime/42-evaluation.md §1`, §3.6
- given: a closed inductive computation (or closed `Eq`/`cast` op), including
  C8 for formed `A / R / e` with `A : Type l`, `R : A → A → Ω_l`, checked
  `e : IsEquiv A R`, and a computing `R a b`.
- expect: **reduces** to a constructor form (resp. computes); C8 reduces to
  `R a b` (for `R := λ _ _. Top`, to `Top`). No listed closed, well-typed
  ground input in this computed population gets stuck. If `R` is opaque, its
  application may remain neutral after C8 reduces the outer `Eq`.
- why: canonicity (a soundness commitment), with opaque relation behavior
  following the relation's own reduction rules.

## runtime/evaluation/unknown-propagates
- spec: `spec/40-runtime/41-values.md §6`, `42 §4`
- given: a value depending on an open verification hole, combined via `∧`/`∨`
- expect: `unknown ∧ false = false`, `unknown ∨ true = true`, else `unknown`;
  the program **runs**
- why: partial verification runs and marks where the gap bites.

> **The capacity / addressing cases moved.** The store-capacity commitments —
> typed loud refusal (`CapacityExhausted`) for declared non-stack limits,
> native-program stderr reporting and Linux `SIGABRT` when such a failure ends
> a compiled program, fatal signal termination for control-stack exhaustion,
> profile-declared accounting, semantics-invisible reclamation, and no semantic
> lattice dependency — are now pinned at X2 rigor in
> `capacity/seed-capacity.md` (grounded on `44` + the landed `store.rs`). The
> two cases that lived here (`runtime/capacity/loud-refusal`,
> `runtime/addressing/no-lattice-on-hot-path`) are **subsumed** there (one home
> per property); see that file for AC1–AC5, native non-stack failure reporting,
> and the control-stack exception.
