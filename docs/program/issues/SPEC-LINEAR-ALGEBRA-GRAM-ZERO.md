---
id: SPEC-LINEAR-ALGEBRA-GRAM-ZERO
title: "Spec 65 proves that a zero Gram trace forces the zero matrix (§22) and that the zero matrix has zero trace (§24), but no law says that a zero Gram product forces the zero matrix: a client that knows a times its transpose is the zero matrix must route through trace itself. Rule from a checked D0 at zero trust that matrix_product a (transpose a) = matrix_zero gives a = matrix_zero, and give a seed whose refused twin claims the same for an arbitrary product"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Linear algebra follows Geometry in the L3 layer rotation (docs/program/06-catalog-campaign.md). The Gram family detects zero through its trace and its kernel, not through the product itself. Steward-filed per COORDINATION section 2."
---

# A zero Gram product forces the zero matrix

## Objective

`Algorithm.LinearAlgebra.NatMatrix` exports a public checked law. For every
`m`, `n` and `a : Vec (Vec Nat n) m`, it states

`Equal (Vec (Vec Nat m) m) (matrix_product m n m a (transpose m n a))
(matrix_zero m m) → Equal (Vec (Vec Nat n) m) a (matrix_zero m n)`.

It holds at zero trust, and spec 65 states it by its public type.

## Settled inputs (main `46d59a481`; anchors re-checked at release)

- **Both halves exist.** `matrix_zero_of_trace_gram_zero`
  (`NatMatrix.ken.md:2305`, spec 65 §22) concludes `a = matrix_zero m n`
  from a zero Gram trace. `trace_zero` (`:2240`, §24) gives
  `trace n (matrix_zero n n) = Zero`. A predicted route is congruence of
  the premise through `trace m`, then `trace_zero m`, then the §22 law.
  AC-0 rules the route.
- **No such law exists.** The Gram laws are `matrix_zero_of_trace_gram_zero`,
  `transpose_gram` (`:2338`) and `matrix_vector_zero_of_gram_vector_zero`
  (`:2358`, §25), and none takes the product itself as zero. The roster is
  twelve operations, sixty-nine laws and eighty-one public names.
- **Spec and tests.**
  - Spec 65 ends at §26 (`65-linear-algebra.md:2112`), and its roster
    sentence is the file's last paragraph, so the new section is §27.
  - The seed directory is `conformance/stdlib/linear-algebra/`, beside
    `seed-gram-trace-zero.md` and `seed-gram-kernel.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_linear_algebra_gram_kernel.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 65 §27, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §26 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-LINEAR-ALGEBRA-GRAM-KERNEL.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §27 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in `a` and takes the zero-product premise.
    AC-0 shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same for an arbitrary product: `matrix_product a b` zero
    gives `a` zero. At `a = [[1, 0]]` and `b = [[0], [1]]`, the product is
    `[[0]]` while `a` is not zero, so the claim must refuse. A closed
    control shows the product and `a`.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond the zero product.
- The proof needs a new public export outside NatMatrix; report it rather
  than widening Core.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `matrix_zero_of_trace_gram_zero`, `trace_zero` and
the §25 kernel law on `46d59a481`; the Gram family stops at trace and
kernel forms. 3 fired. I read the §26 roster sentence and found no law
taking the Gram product itself as zero. 8 fired. The twin's product is
zero with both factors nonzero, so it separates the Gram law from a claim
that natural matrix products have no zero divisors.
