---
id: SPEC-GRAPHS-EDGELESS-ORDER-FOUND
title: "Spec 62 §29 makes the order-or-cycle decision exact given a supplied order or cycle, and §23 says an edgeless graph reaches only its start, but no law says the decision finds an order for an edgeless graph: a client must build a TopoOrder by hand to learn it. Rule from a checked D0 at zero trust that the decision on graph_edgeless returns the order arm, and give a seed whose refused twin claims the same of a self-loop graph"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program.\" Operator 2026-09-13: every catalog package fully proved. L3 rotation after L3b took Optimization, Geometry and Linear algebra: Graphs, Numerical, Time, Symbolic algebra. Steward-filed per COORDINATION section 2."
---

# The decision finds an order for an edgeless graph

## Objective

`Algorithm.Graphs.Dependency` exports a public checked law. For every
`q : Type`, `fq : Finite q` and `d : DecEq q`:

`Equal Bool (order_found q d (graph_edgeless q)
(dependency_order_or_cycle q fq d (graph_edgeless q))) True`.

It holds at zero trust with no premise beyond the displayed evidence,
and spec 62 states it by its public type. The name and binder order are
AC-0 calls.

## Settled inputs (main `6693bb1d4`; anchors re-checked at release)

- **The vocabulary is public.** `Cycle` (`Dependency.ken.md:82`) needs
  a first edge `Equal Bool (edge q g s next) True`. `graph_edgeless`
  (`:771`) has every edge `False`. `order_found` (`:1164`) and
  `dependency_finds_cycle` (`:1178`) are §29's.
- **The likely route.** Match the decision as written in the goal; the
  `HasCycle` arm's first edge reduces to `Equal Bool False True`, which
  `absurd` eliminates, as §23's private `edgeless_walk_start` already
  does. Whether that helper or a new private one carries the step is an
  AC-0 call.
- **Spec and tests.**
  - Spec 62 ends at §29 (`62-graphs.md:2336`, file end `:2391`), so
    the new section is §30. §29 sets the roster at twenty-four public
    functions, forty-seven public theorems and one public constant.
  - The seed goes in `conformance/stdlib/graphs/` beside
    `seed-dependency-order-exact.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_graphs_dependency_order_exact.rs`.
- **The catalog child goes to the Foundation ring** (L3), built from
  landed main once SHIFT-MERGE lands, and assembled by the Spec Leader.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §30, the catalog law with any private helper, a seed, the
package test rows and the count lines. No §1 to §29 operation or law
type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    roster count and every count-bearing sentence.
- **AC-1.** §30 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `q`, `fq` and `d`. AC-0 shows whether
    `Refl` or `Proved` refuses it; if the row computes on this base,
    AC-0 rules the row set.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims `True` for a graph on `Bool` whose only edge is a self-loop.
    Closed controls show the edgeless result `True` and the self-loop
    result `False`.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.

## Stop conditions

- The law needs a premise beyond the displayed evidence.
- It needs an export outside Dependency, or a §1 to §29 type moves.
