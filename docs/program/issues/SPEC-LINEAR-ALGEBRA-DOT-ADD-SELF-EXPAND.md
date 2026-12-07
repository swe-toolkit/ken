---
id: SPEC-LINEAR-ALGEBRA-DOT-ADD-SELF-EXPAND
title: "Spec 65 has bilinearity (§§9, 15) and Cauchy-Schwarz (§29) for the natural dot product, but no public law expands the self-dot of a vector sum: a client bounding the length of a sum must re-derive it from four laws. Rule from a checked D0 at zero trust that the self-dot of xs + ys equals the two self-dots plus twice the cross dot, and give a seed whose refused twin drops the cross term"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: \"Once the CI changes have landed, let's open a second lane for catalog work\" (L3b takes Optimization, Geometry and Linear algebra). Operator 2026-09-13: every catalog package fully proved. NatMatrix exports no such law; its private `mul_add_expand` is the scalar analogue. Steward-filed per COORDINATION section 2."
---

# The self-dot of a vector sum expands

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For
every `n : Nat` and `xs ys : Vec Nat n`:

`Equal Nat (dot n (vector_add n xs ys) (vector_add n xs ys)) (add (add
(dot n xs xs) (mul (Suc (Suc Zero)) (dot n xs ys))) (dot n ys ys))`.

It holds at zero trust with no premise, at every dimension including
zero, and spec 65 states it by its public type. The exact summand order
and spelling of the factor two are AC-0 calls.

## Settled inputs (main `6693bb1d4`; anchors re-checked at release)

- **The ingredients are public.** `dot_comm` (`NatMatrix.ken.md:111`),
  `dot_distrib` (`:145`) and `dot_distrib_right` (`:236`) give the four
  cross products; spec 65 states them at `65-linear-algebra.md:163-171`
  and §15.
- **Private neighbours.** `mul_add_expand` (`:3824`),
  `dot_two_leq_self_sum` (`:3660`) and `two_mul_leq_squares` (`:3692`)
  support Cauchy-Schwarz. Whether one of them carries the step, and
  which stay private, are AC-0 calls.
- **Spec and tests.**
  - Spec 65 ends at §31 (`:2473`, file end `:2540`), so the new
    section is §32. §31 and the module summary near `:6235` carry the
    public-name and law counts.
  - The seed goes in `conformance/stdlib/linear-algebra/` beside the
    Cauchy-Schwarz seed.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_dot_cauchy_schwarz.rs`.
- **The catalog child goes to the Ergo ring** (L3b), built from landed
  main once the Ergo ring is free, and assembled by the Spec
  Leader (sibling assembly, as for AREA-TRANSLATE).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §32, the catalog law with any private helper, a seed, the
package test rows and the count lines. No §1 to §31 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order, summand order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including every
    count-bearing sentence.
- **AC-1.** §32 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `n`, `xs` and `ys`. AC-0 shows whether
    `Refl` refuses it; if the row computes on this base, AC-0 rules the
    row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the cross term. On `n = 1`, `xs = ys = [1]` the self-dot of the
    sum is four, while the two self-dots sum to two. Closed controls
    show both values.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.

## Stop conditions

- The law needs a premise.
- It needs a public Nat lemma outside NatMatrix, or a §1 to §31 type
  moves.
