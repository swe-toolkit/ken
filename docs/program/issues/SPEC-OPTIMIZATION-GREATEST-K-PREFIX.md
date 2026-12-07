---
id: SPEC-OPTIMIZATION-GREATEST-K-PREFIX
title: "Spec 72 §4.5 makes least_k at bound k the first k of least_k at bound k + m, but §5's greatest_k has no such law: a client that widens a greatest-cost shortlist cannot conclude the narrower one is its prefix. Rule from a checked D0 at zero trust that greatest_k k equals take k of greatest_k (add k m), with a seed whose refused twins claim the narrower list is the wider one or its tail"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-05: the L3b catalog lane (Ergo ring: Optimization, Geometry, Linear algebra), rotating; operator 2026-09-13: every catalog package fully proved. Follows SPEC-LINEAR-ALGEBRA-DOT-ADD-SELF-EXPAND. Steward-filed per COORDINATION section 2."
---

# A narrower greatest-cost shortlist is a prefix of a wider one

## Objective

`Algorithm.Optimization.Argmin` exports a public checked law
`greatest_k_prefix`, the §5 mirror of §4.5:
`greatest_k a cost k xs` equals
`take a k (greatest_k a cost (add k m) xs)` as lists, at zero trust, and
spec 72 states it as §5.4 by its public type.

## Settled inputs (main `ddee00d42`)

- **The model law.** §4.5 (spec 72 `:1988`) and `least_k_prefix`
  (`Argmin.ken.md:543`): both calls expand over the same stable sort,
  the public `prefix for take` closes it with
  `leq_nat_add_left_bound k m`, and `sym` orients it.
- **The target.** `greatest_k` is `take` of `sort` by `cost_ge`
  (`Argmin.ken.md:937`). §5.3 `greatest_k_cost_order_invariant`
  (`:1131`) is the last §5 law; §5.3 records 63 public theorems and 71
  public declarations.
- **Tests and seeds.** The pattern is
  `crates/ken-elaborator/tests/cat_optimization_least_k_prefix.rs` and
  `conformance/stdlib/optimization/seed-least-k-prefix.md`; the §5 rows
  live in `cat_optimization_greatest_k.rs` and `seed-greatest-k.md`.
- **The catalog child goes to the Ergo ring** (L3b), not Foundation.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 72 §5.4, the catalog law, a seed, the package test rows and the
count-bearing sentences. No §1-§5.3 operation or law type moves; no
kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, rc 0, no `Axiom`, `trusted_base()` unchanged as an
  identity set. It rules the name, binder order and placement, the closing
  term, and every consumer root of the touched exports and counts across
  `catalog/`, `conformance/`, `crates/`, `spec/` and `library/`.
- **AC-1.** §5.4 states the law by its public type; CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted row is open in `cost`, `k`, `m` and `xs`.
  On §5.2's input (`[A, B, C, D]`, costs `[2, 1, 2, 3]`) at `k = 2`,
  `m = 1`, the closed control gives `[D, A]` for both sides. Two refused
  twins, each on a fresh accepted prefix: the narrower list equals the
  wider one `[D, A, C]`, and it equals the wider one's last two `[A, C]`.

## Stop conditions

- The law needs a premise or a private helper beyond §4.5's route.
- Closing it needs a new public Data lemma or a change to a §5 type.
