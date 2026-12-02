---
id: SPEC-NUMERICAL-INTERVAL-INVERTED-WIDTH-ZERO
title: "Spec 68 relies on an inverted interval having width zero by truncation in four sections (§16, §22, §26, §27) but never states it as a law, so a client holding an empty enclosure must unfold interval_width and re-derive the truncated difference through private helpers. Rule from a checked D0 at zero trust that an interval whose lower endpoint is not at most its upper has width equivalent to zero, and give a seed whose refused twin claims the same for an ordered interval"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Numerical follows Graphs in the L3 layer rotation (docs/program/06-catalog-campaign.md). Spec 68 uses inverted-width truncation in prose at :1614, :1999 and :2186 with no public law. Steward-filed per COORDINATION section 2."
---

# An inverted interval has width zero

## Objective

`Algorithm.Numeric.RationalInterval` exports a public checked law. For
every `lo`, `hi : Rational` with `Equal Bool (rational_leq lo hi) False`,
`interval_width (MkInterval lo hi)` is `rational_equiv` to
`rational_zero`. It holds at zero trust, and spec 68 states it by its
public type.

## Settled inputs (main `1f3452170`; anchors re-checked at release)

- **The premise form exists.** `interval_inverted_empty`
  (`RationalInterval.ken.md:225`) states inversion as
  `Equal Bool (rational_leq lo hi) False` on `MkInterval lo hi`; the new
  law uses the same form.
- **The proof route exists privately.** `interval_width` is
  `rational_sub hi lo` (`:683`). `(proof total for rational_leq)` turns
  the inverted premise into `hi ≤ lo` (pattern at `:2018`), and the
  private `rational_leq_sub_zero` (`:1966`) equates the truncated
  difference with zero. `Rational` is non-negative and subtraction
  truncates (spec 68 §27, `68-numerical.md` ~`:2226`).
- **No public law exists.** Spec 68 says an inverted interval has width
  zero by truncation at `:1614`, `:1999` and `:2186`, and the catalog
  exports nothing that states it. `interval_width_zero_equiv` (`:495`) is
  the converse direction's neighbour: zero width fixes the members.
- **Spec and tests.**
  - Spec 68 ends at §27 (`:2210`, file end `:2277`), which sets the
    public theorem count at sixty-seven; the new section is §28.
  - The seed goes in `conformance/stdlib/numerical/`, beside
    `seed-interval-width-zero-members-equiv.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_numeric_interval_width_zero_equiv.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 68 §28, the catalog law with any private helper, a seed, the
package test rows and the status lines. No §1 to §27 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public theorem count and every count-bearing sentence.
- **AC-1.** §28 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted rows are open in `lo` and `hi` under the inverted
    premise. AC-0 shows that `Refl` refuses them and that their closing
    term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims width zero for the ordered `[1, 3]`: it must refuse. Closed
    controls show width zero at `[3, 1]` and width two at `[1, 3]`.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond inversion.
- The proof needs a new public export outside RationalInterval.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read `interval_inverted_empty`, `interval_width`,
`rational_leq_sub_zero` and the totality pattern on `1f3452170`. 3 fired.
I grepped RationalInterval and spec 68 for an inverted-width law and
found only prose. 8 fired. The ordered twin is false at `[1, 3]`, whose
width is two, so it separates the law from one that answers zero for
every interval.
