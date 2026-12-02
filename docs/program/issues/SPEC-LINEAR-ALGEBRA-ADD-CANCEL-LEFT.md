---
id: SPEC-LINEAR-ALGEBRA-ADD-CANCEL-LEFT
title: "Spec 65 §20 gives vector and matrix addition right cancellation, but no left form, so a client holding zs + xs = zs + ys must commute both sides itself before it can cancel. Rule from a checked D0 at zero trust that vector_add and matrix_add cancel on the left at every dimension, and state both with a seed whose refused twin has no shared summand"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). NatMatrix has vector_add_cancel_right and matrix_add_cancel_right and no left form. Steward-filed per COORDINATION section 2."
---

# Vector and matrix addition cancel on the left

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports two public checked laws. For
every `n` and `xs`, `ys`, `zs : Vec Nat n`, `Equal (Vec Nat n)
(vector_add n zs xs) (vector_add n zs ys)` gives `Equal (Vec Nat n) xs
ys`. For every `m`, `n` and `a`, `b`, `c : Vec (Vec Nat n) m`, the same
holds for `matrix_add m n c a` and `matrix_add m n c b`. Both hold at zero
trust with the sum equality as their only premise, and spec 65 states them
by their public types.

## Settled inputs (main `1adf6731f`; anchors re-checked at release)

- **The right forms exist.** `vector_add_cancel_right`
  (`NatMatrix.ken.md:967`) and `matrix_add_cancel_right` (`:1194`) take
  the dimension binders before the colon and the vectors and the sole
  sum premise after it. Spec 65 states them in §20 (`65-linear-algebra.md`
  ~`:1754`).
- **The expected route.** `vector_add_comm` (`:799`) and
  `matrix_add_comm` (`:730`) rewrite each side of the premise, and the
  right law closes it. AC-0 rules the route.
- **No left form exists.** `git grep cancel_left` over NatMatrix finds
  only the scalar `mul_cancel_left`.
- **Spec and tests.**
  - Spec 65 ends at §27 (`:2182`, file end `:2225`), so the new section
    is §28.
  - The seed goes in `conformance/stdlib/linear-algebra/`, beside
    `seed-add-cancel.md`.
  - The right forms' test rows are in
    `crates/ken-elaborator/tests/cat_linear_algebra_nat_matrix.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §28, the two catalog laws with any private helper, a seed, the
package test rows and the status lines. No §1 to §27 operation or law type
moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the names, the binder order and the placement in the law sequence;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §28 states both laws by their public types. CV and the
  Architect review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted rows are open in the vectors (and matrices). AC-0 shows
    that `Refl` refuses them and that their closing terms need the laws.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    drops the shared summand: at length 1, `[1] + [0] = [0] + [1]` holds,
    but `[0] = [1]` is false, so a claim that equal sums give equal right
    operands without a shared left summand must refuse. Closed controls
    show both sums equal to `[1]`.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- A law needs an `Axiom`, a kernel or surface change, or a premise beyond
  the sum equality.
- The proof needs a new public export outside NatMatrix.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read both right-cancellation laws and both commutativity
laws on `1adf6731f`; commuting each side of a left premise gives the right
premise. 3 fired. I grepped NatMatrix for `cancel_left` and found only the
scalar law. 8 fired. The twin's sums are equal with no shared summand and
its operands differ, so it separates the law from a claim that equal sums
have equal operands.
