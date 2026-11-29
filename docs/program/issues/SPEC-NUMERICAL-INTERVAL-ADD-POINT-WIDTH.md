---
id: SPEC-NUMERICAL-INTERVAL-ADD-POINT-WIDTH
title: "Spec 68 proves that the width of an interval sum is the sum of the widths (interval_width_add), that a point has zero width (interval_width_point), and that adding a point shifts membership exactly (§24, interval_add_point_exact), but no law says that adding a point leaves an interval's width unchanged: a client bounding the width of a translated enclosure must chain the sum law, the point law and a rational unit law itself. Rule from a checked D0 at zero trust that interval_add i (interval_point t) has the width of i, and state it with a seed whose accepted row is open"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Numerical follows Graphs in the L3 layer rotation (docs/program/06-catalog-campaign.md). The width twin of §24's exact point translation is absent. Steward-filed per COORDINATION section 2."
---

# Adding a point keeps an interval's width

## Objective

`Algorithm.Numeric.RationalInterval` exports a public checked law. For an
interval `i` and a rational `t`, it states

`rational_equiv (interval_width (interval_add i (interval_point t)))
(interval_width i)`,

under at most the ordered-endpoint premise that `interval_width_add`
already takes. It holds at zero trust, and spec 68 states it by its public
type.

## Settled inputs (main `3282aad61`; anchors re-checked at release)

- **The argument, for AC-0 to check.**
  - `interval_width_add` (`RationalInterval.ken.md:346`) gives the width
    of the sum as the sum of the widths, for ordered endpoints. A point
    `MkInterval t t` is ordered by reflexivity of `rational_leq`.
  - `interval_width_point` (`:341`) gives the point's width as
    `rational_zero`.
  - A rational right-unit law for `rational_add`, carried through
    `respect for rational_add` (used at `:387`) and equivalence
    transitivity, closes the chain.
  - AC-0 rules whether the premise is needed at all: the width is
    `(hi + t) - (lo + t)`, which may cancel unconditionally.
- **No such law exists.** RationalInterval has 65 public theorems. Its
  width laws cover a point, a sum, a product, inclusion, endpoint distance,
  zero width and a split. None takes a sum with a point.
- **Spec and tests.**
  - Spec 68 ends at §25 (`68-numerical.md:2121`), so the new section is
    §26. Its roster sentence is the file's last paragraph.
  - The seed directory is `conformance/stdlib/numerical/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_numeric_interval_add_point_exact.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 68 §26, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §25 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-NUMERICAL-INTERVAL-ADD-POINT-EXACT.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement, and whether the law takes
    an `Interval` or its endpoints;
  - whether the ordered-endpoint premise is needed;
  - the closing terms;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §26 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in the endpoints and in `t`. AC-0 shows that
    the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same for `interval_mul` with a point. That claim must
    refuse: `[1,3]` times the point `2` is `[2,6]`, width 4, not 2.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  beyond ordered endpoints.
- The proof needs a new public export outside RationalInterval; report it
  rather than widening Rational.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §25 operation or law type.

Checks: 4 fired. I read `interval_width_add`, `interval_width_point` and
the `respect for rational_add` use on `3282aad61`; the law is those two
laws plus a rational unit step. 3 fired. I listed RationalInterval's 65
public theorems and found no width law over a sum with a point. 8 fired.
The multiplication twin changes the width at `[1,3]` and `2`, so it
separates translation from scaling.
