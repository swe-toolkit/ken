---
id: SPEC-GRAPHS-SYMMETRIC-REACHABLE-SWAP
title: "Spec 62 proves that reachability swaps its endpoints across graph reversal (§17) and that union reachability commutes, but no law says that in a graph joined with its own reverse, the undirected view, reachability is symmetric. Rule from a checked D0 at zero trust that s reaches t in the union of g and its reverse exactly when t reaches s there, and give a seed whose refused twin claims the swap on the directed graph"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Graphs follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Reversal swaps endpoints between two graphs; no law states symmetry within one. Steward-filed per COORDINATION section 2."
---

# Reachability is symmetric in a graph joined with its reverse

## Objective

`Algorithm.Graphs.Dependency` exports a public checked law. For every `q`,
`fq : Finite q`, `d : DecEq q`, `g : Graph q` and `s`, `t : q`, writing
`u` for `graph_union q g (graph_reverse q g)`:

`Equal Bool (graph_reachable q fq u s (d.eq t)) (graph_reachable q fq u t
(d.eq s))`.

It holds at zero trust with no premise, and spec 62 states it by its
public type.

## Settled inputs (main `be897ec6f`; anchors re-checked at release)

- **The parts are public.** `graph_reachable_reverse_swap`
  (`Dependency.ken.md:597`) swaps endpoints into `graph_reverse`;
  `graph_reachable_edge_equiv` (`:342`) transfers reachability across
  pointwise-equal edges; `graph_union_reachable_comm` (`:675`) swaps the
  union's arguments.
- **The reversed union computes.** `graph_reverse` (`:406`) and
  `graph_union` (`:625`) are both `MkGraph` over `edge`, so the edges of
  `graph_reverse q u` at `a`, `b` and of `graph_union q (graph_reverse q
  g) g` at `a`, `b` should both reduce to `bool_or (edge q g b a) (edge q g
  a b)`. Whether that holds by `Refl` on this base, and so whether the
  route is swap, then edge equivalence, then commutation, is an AC-0 call.
  `graph_union_edge_swap` is private (`:690`).
- **Spec and tests.**
  - Spec 62 ends at §27 (`62-graphs.md:2205`, file end `:2269`), so the
    new section is §28. §27 sets the roster at twenty-three public
    functions, forty-four public theorems and one public constant
    (`:2267`).
  - The seed goes in `conformance/stdlib/graphs/`, beside
    `seed-reachability-reverse-swap.md`, whose `Vertex3`, `DecEq Vertex3`,
    `vertex3_finite` and directed `chain` are the closed-control pattern.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_graphs_reachable_reverse_swap.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §28, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §27 operation or law type moves,
and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged
  as an identity set. It rules:
  - the law's name, binder order and placement;
  - the closing term, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including the
    public law count and every count-bearing sentence.
- **AC-1.** §28 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted rows must not close by computation
  alone.
  - Its accepted row is open in `q`, `fq`, `d`, `g`, `s` and `t`. AC-0
    shows whether `Refl` refuses it.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the swap on `g` itself rather than on its union with the
    reverse. On a directed chain, the first vertex reaches the last and
    the last does not reach the first. Closed controls show both values
    on `g` and show both directions `True` on the union.
  - Refusal rows must be grounded in the contract, not in a prover
    incompleteness.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or any premise.
- The proof needs a new public export outside Dependency.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §27 operation or law type.

Checks: 4 fired. I read `graph_reverse`, `graph_union`,
`graph_reachable_reverse_swap`, `graph_reachable_edge_equiv` and
`graph_union_reachable_comm` on `be897ec6f`. 3 fired. I listed
Dependency's public exports and spec 62's sections and found no symmetry
law; `graph_reachable_antisymmetric` is about dependency orders. 8 fired.
The twin keeps the same endpoints and drops the reverse; the directed
chain separates the two, and the union control shows the law's side is
not vacuous.
