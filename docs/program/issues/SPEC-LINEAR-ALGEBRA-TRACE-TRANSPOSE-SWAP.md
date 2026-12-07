---
id: SPEC-LINEAR-ALGEBRA-TRACE-TRANSPOSE-SWAP
title: "Spec 65 proves trace(AB) = trace(BA) and uses trace(A Bt) as the trace inner product, but states no law moving the transpose: for two m by n matrices, trace_m(A Bt) and trace_n(At B) are the same pairing computed on opposite sides. Rule from a checked D0 at zero trust that they are equal, and give a seed whose refused twin pairs A with itself on one side"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3b rotation (docs/program/06-catalog-campaign.md). NatMatrix's trace laws are trace_add, trace_scale, trace_transpose, trace_product_comm and trace_cauchy_schwarz. Steward-filed per COORDINATION section 2."
---

# The trace pairing moves its transpose

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For
every `m`, `n` and `a b : Vec (Vec Nat n) m`,

`Equal Nat (trace m (matrix_product m n m a (transpose m n b)))
(trace n (matrix_product n m n (transpose m n a) b))`.

It holds at zero trust with no premise, including `m` or `n` zero, and
spec 65 states it by its public type.

## Settled inputs (main `622aa86e1`; anchors re-checked at release)

- **The laws that compose it.** `trace_product_comm`
  (`NatMatrix.ken.md:2541`, rectangular: `a` m by n, `b` n by m),
  `trace_transpose` (`:2423`, square) and `transpose_product` (`:503`).
  The likely route is `trace_product_comm` at `transpose m n b`, then
  `trace_transpose` and `transpose_product` on the n by n side; whether
  that closes without a new helper is an AC-0 call.
- **The left side is the trace inner product** used by
  `trace_cauchy_schwarz` (`:2698`) and `matrix_vector_frobenius_bound`
  (`:2734`).
- **Spec and tests.**
  - Spec 65 ends at §32 (`65-linear-algebra.md:2542`, file end `:2592`),
    so the new section is §33.
  - The seed goes in `conformance/stdlib/linear-algebra/`. The test
    pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_trace_product_comm.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §33, the catalog law with any private helpers, a seed, the
package test rows and the status lines. No §1 to §32 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules the law's name, binder order and
  placement; the proof route and any helper; the discriminating closed
  terminal; and every consumer root, including public law counts and
  count-bearing sentences.
- **AC-1.** §33 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `m`, `n`, `a` and `b`.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    pairs `a` with itself on the right. On `m = 1`, `n = 2`,
    `a = [[1, 2]]` and `b = [[3, 4]]`, both sides of the law are `11`;
    the twin's right side is `5`. Closed controls show the two `11`s.
  - Refusal rows are grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Catalog-only CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- A public export is needed outside NatMatrix.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §32 operation or law type.
