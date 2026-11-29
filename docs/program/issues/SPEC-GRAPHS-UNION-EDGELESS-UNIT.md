---
id: SPEC-GRAPHS-UNION-EDGELESS-UNIT
title: "Spec 62 proves that a union with an included graph adds no reachability (§19, graph_union_reachable_absorb) and states that the edgeless graph is the bottom of the inclusion order (§23), but no law says that a union with the edgeless graph on the right has the other operand's reachability: bool_or (edge q g s t) False does not reduce for an open edge, so a client removing a right edgeless operand must rebuild the inclusion itself. Rule from a checked D0 at zero trust that graph_union q g (graph_edgeless q) has the reachability of g, state that the left orientation holds by conversion, and give a seed whose accepted row is open"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Graphs follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). The unit law joining §19 and §23 is absent. Steward-filed per COORDINATION section 2."
---

# The edgeless graph is a unit for union reachability

## Objective

`Algorithm.Graphs.Dependency` exports a public checked law. For every
`q`, `fq : Finite q`, `g : Graph q`, `s : q` and `target : q → Bool`, it
states

`Equal Bool (graph_reachable q fq (graph_union q g (graph_edgeless q)) s
target) (graph_reachable q fq g s target)`.

It holds at zero trust, and spec 62 states it by its public type. With
`graph_edgeless q` as the left operand the two sides are convertible, so
that orientation needs no export; spec 62 says so.

## Settled inputs (main `9d304042b`; anchors re-checked at release)

- **The argument, for AC-0 to check.**
  - `graph_union_reachable_absorb` (`Dependency.ken.md:650`) with
    `h := graph_edgeless q`. Its inclusion premise holds by `absurd`,
    since `edge q (graph_edgeless q) u v` reduces to `False`.
- **Only the right side is not definitional.** `bool_or`
  (`LawfulClasses.ken.md:107`) matches on its first argument. So
  `bool_or False (edge q g s t)` reduces to `edge q g s t`, and the left
  orientation closes by `Refl`. `bool_or (edge q g s t) False` does not
  reduce for an open `g`, so the right orientation needs the law.
- **No such law exists.** Dependency has 40 public theorems. §19's absorb
  needs an inclusion argument, and §23 is about the edgeless graph alone.
  Neither names a union with `graph_edgeless`.
- **Spec and tests.**
  - Spec 62 ends at §24 (`62-graphs.md:2050`), with its roster sentence
    at `:2091`, so the new section is §25.
  - The seed directory is `conformance/stdlib/graphs/`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_graphs_union_reachable_absorb.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §25, the catalog laws with any private helper, a seed, the package
test rows and the status lines. No §1 to §24 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-GRAPHS-REACHABILITY-EDGE-EQUIV.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement;
  - the closing terms;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §25 states the law by its public type and the left side's
  conversion. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in the graph `g`, the start and the target.
    AC-0 shows that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    replaces `graph_edgeless q` with a graph that has one edge `V0 → V1`,
    and instantiates `g` as the edgeless graph. That claim must refuse:
    only the union reaches `V1` from `V0`.
  - AC-0 picks the closing terms and may strengthen the seed.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate with no name filter. Full-workspace CI is green on the exact
  candidate.

## Stop conditions

- The law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside Dependency; report it rather
  than widening Core.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §24 operation or law type.

Checks: 4 fired. I read `graph_union_reachable_absorb`,
`graph_edgeless` and `bool_or` on `9d304042b`; the right unit is absorb
with an `absurd` inclusion, and the left side reduces by `bool_or`'s first
argument. 3 fired. I grepped Dependency and spec 62 for a
union with `graph_edgeless` and found none; the roster is 40 public
theorems. 8 fired. `bool_or` does not reduce on an open first argument, so
an accepted row open in `g` needs the law, and the twin's one-edge operand
separates a unit from an arbitrary union.
