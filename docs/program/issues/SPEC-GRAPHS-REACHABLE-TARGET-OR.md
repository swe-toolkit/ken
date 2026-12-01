---
id: SPEC-GRAPHS-REACHABLE-TARGET-OR
title: "Spec 62 proves that reachability is monotone in its target (§6), but no law says how it treats a disjunctive target: a client that searches for either of two vertex kinds must rebuild the witness argument to split the answer into one search per kind. Rule from a checked D0 at zero trust that graph_reachable g s (λv. bool_or (p v) (r v)) is bool_or (graph_reachable g s p) (graph_reachable g s r), and give a seed whose refused twin claims the same for bool_and"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Graphs follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Reachability has laws in its graph and its endpoints but none splitting a target. Steward-filed per COORDINATION section 2."
---

# Reaching either target is reaching one of them

## Objective

`Algorithm.Graphs.Dependency` exports a public checked law. For every
`q`, `fq : Finite q`, `g : Graph q`, `s : q` and `p`, `r : q → Bool`, it
states

`Equal Bool (graph_reachable q fq g s (λv. bool_or (p v) (r v)))
(bool_or (graph_reachable q fq g s p) (graph_reachable q fq g s r))`.

It holds at zero trust, and spec 62 states it by its public type.

## Settled inputs (main `083c35044`; anchors re-checked at release)

- **Both directions have parts.** `graph_reachable_target_monotone`
  (`Dependency.ken.md:209`, spec 62 §6) widens a target, which gives the
  right-to-left direction from each disjunct. Its proof shows the witness
  route for the other direction: `graph_find_walk_some` (`:172`) gives a
  `ReachWitness` whose end vertex `t` satisfies the target, and
  `graph_reachable_complete` (`:161`) turns a walk to `t` into
  reachability. Casing on `p t` picks the disjunct. `bool_eq_from_iff` is
  already imported (`:42`). AC-0 rules the route.
- **No such law exists.** Dependency has forty-one public theorems. Its
  reachability laws vary the graph (§§7, 16 to 19, 24, 25), the endpoints
  (§§5, 11, 12, 18) or widen the target (§6). None splits a target.
- **Spec and tests.**
  - Spec 62 ends at §25 (`62-graphs.md:2094`), and its roster sentence is
    the file's last paragraph ("twenty public functions, forty-one public
    theorems and one public constant"), so the new section is §26.
  - The seed directory is `conformance/stdlib/graphs/`, beside
    `seed-reachability-edgeless.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_graphs_reachability_target_monotone.rs`.
  - `bool_finite` (`Data/Finite/Finite.ken.md:71`) is available for a
    closed instance on `Bool` vertices.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §26, the catalog law with any private helper, a seed, the package
test rows and the status lines. No §1 to §25 operation or law type moves,
and there is no kernel or surface change.

## Deliverable

One candidate carrying the spec, seed and catalog halves, as for
SPEC-GRAPHS-UNION-EDGELESS-UNIT.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the name, the binder order and the placement, applying the catalog
    style guide's attached-membership rule (§6 and §9) if the law has one
    owning subject;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §26 states the law by its public type. CV and the Architect
  review it, with a Decision.
- **AC-2.** The seed's accepted block must not close by computation alone.
  - Its accepted row is open in the graph and both targets. AC-0 shows
    that the row's closing term needs the law.
  - Its refused twin, on a fresh accepted prefix and in the same form,
    claims the same for `bool_and`. On `Bool` vertices with one edge from
    `False` to `True`, start `False`, `p v = v` and `r v = not v`, each
    target is reachable but no vertex satisfies both, so the conjunctive
    search answers `False` while the conjunction of the two searches
    answers `True`, and the claim must refuse. Closed controls show the
    three answers.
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
  than widening Core or LawfulClasses.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §25 operation or law type.

Checks: 4 fired. I read `graph_reachable_target_monotone`,
`graph_find_walk_some` and `graph_reachable_complete` on `083c35044`; the
witness route already exists inside the §6 proof. 3 fired. I listed
Dependency's public theorems and the §§1 to 25 headings and found no law
splitting a target. 8 fired. Reachability is existential over the reached
vertex, so it distributes over a disjunction but not a conjunction, and
the twin's two targets are each reached at different vertices.
