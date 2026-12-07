---
id: SPEC-GRAPHS-ORDER-DECISION-EXACT
title: "Spec 62 gives dependency_order_or_cycle, which returns an order or a cycle, but no law says it reports an order whenever the graph has one: a client holding a TopoOrder cannot conclude that the decision answers HasOrder. Rule from a checked D0 at zero trust that the decision is exact, an order found exactly when one exists, and give a seed whose refused twin claims the decision reports a cycle for an orderable graph"
status: active
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Graphs follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Dependency's decision has a type but no law relating its answer to the existence of an order. Steward-filed per COORDINATION section 2."
---

# The order-or-cycle decision is exact

## Objective

`Algorithm.Graphs.Dependency` exports a public checked law. For every
`q`, `fq : Finite q`, `d : DecEq q`, `g : Graph q` and
`order : TopoOrder q d g`, the decision
`dependency_order_or_cycle q fq d g` answers `HasOrder`, and for every
`cycle : Cycle q g` it answers `HasCycle`. It holds at zero trust with no
premise beyond the witness, and spec 62 states it by its public type.

## Settled inputs (main `d5a807141`; anchors re-checked at release)

- **The decision.** `dependency_order_or_cycle` (`Dependency.ken.md:1144`)
  matches the private `graph_cycle_decision` (`:2148`): `Cycled` gives
  `HasCycle`, and `NoCycle` builds `HasOrder` from the private ordered list.
- **The refutation exists.** `cycle_refutes_order` (`:1053`) gives
  `TopoOrder q d g → Cycle q g → Bottom`, so the `Cycled` arm is absurd
  under an order and the `NoCycle` arm is absurd under a cycle.
- **No classifier.** `OrderOrCycle` (`:1137`) has no public projection to
  `Bool`. Whether the law is stated through a new public classifier
  (`HasOrder ↦ True`, `HasCycle ↦ False`), as two laws or one, and the
  classifier's name, are AC-0 calls.
- **Spec and tests.**
  - Spec 62 ends at §28 (`spec/50-stdlib/62-graphs.md:2271`, file end
    `:2334`), so the new section is §29.
  - The package currently exports 45 laws and 23 functions; the count
    sentences start at `Dependency.ken.md:3755`.
  - The seed goes in `conformance/stdlib/graphs/`. The test pattern is a
    `crates/ken-elaborator/tests/cat_graphs_*.rs` file.
  - The worked example's `forward_result` (`:1265`) is an orderable graph
    on `Bool`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §29, the catalog law and any classifier AC-0 rules public, any
private helpers, a seed, the package test rows and the status lines. No
§1 to §28 operation or law type moves, and there is no kernel or surface
change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the statement form, names, binder order and placement;
  - the proof route through `graph_cycle_decision` and
    `cycle_refutes_order`, and the helpers;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including public
    law and function counts and every count-bearing sentence.
- **AC-1.** §29 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation alone.
  - Its accepted row is open in `q`, `g` and the witness. AC-0 shows
    whether `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the decision reports a cycle for the orderable worked-example
    graph. Closed controls show the decision's answer on that graph and on
    a graph with a two-vertex cycle.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise
  other than the order or cycle witness.
- A public export is needed outside Dependency.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §28 operation or law type.

Checks: 4 fired. I read `dependency_order_or_cycle`, `OrderOrCycle`,
`cycle_refutes_order` and the head of `graph_cycle_decision` on
`d5a807141`. 3 fired. I listed Dependency's public exports (45 laws, 23
functions) and spec 62's sections; no law relates the decision's answer to
an order or cycle witness. 8 fired. The twin keeps the orderable graph and
claims the cycle answer; the cyclic control shows the classifier is not
constant.
