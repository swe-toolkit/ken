---
id: SPEC-GRAPHS-REACHABILITY-CONSTANT-TARGETS
title: "Spec 62 gives reachability laws for every target shape except the two constant ones, so a client that needs reachability of a never-satisfied target to be False, or of an always-satisfied target to be True, must extract a walk or build one itself. Rule from a checked D0 at zero trust that graph_reachable of the never target is False and of the always target is True for every graph and start, and state both with a seed whose refused twin swaps the constants"
status: active
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-10-08: \"start l3 on the establish catalog program\"; operator 2026-09-13: every catalog package fully proved. Graphs follows Linear algebra in the L3 layer rotation (docs/program/06-catalog-campaign.md). Dependency has target monotonicity (§6) and target disjunction (§26) but no constant-target law. Steward-filed per COORDINATION section 2."
---

# Reachability of the never and always targets

## Objective

`Algorithm.Graphs.Dependency` exports two named constant targets and two
public checked laws. For every `q`, `fq : Finite q`, `g : Graph q` and
`s : q`, `graph_reachable q fq g s` of the never-satisfied target is
`False`, and of the always-satisfied target is `True`. Both hold at zero
trust with no premise, and spec 62 states them by their public types.

## Settled inputs (main `7d85490c4`; anchors re-checked at release)

- **Witness extraction is public.** `graph_find_walk_some`
  (`Dependency.ken.md:172`) and `graph_reachable_complete` (`:161`) give
  both directions; `graph_reachable_edgeless` (`:746`) is the pattern for
  a `bool_eq_from_iff` closing with a `require_some` witness.
- **Targets need names.** The type grammar has no lambda (spec 62 §25,
  `62-graphs.md` ~`:2022`, ~`:2177`), which is why §25 exports
  `graph_edgeless` as a public constant (`:744`). The constant targets
  follow that form.
- **No constant-target law exists.** Dependency has
  `graph_reachable_target_monotone` (§6, `:209`) and
  `graph_reachable_target_or` (§26, `:232`) and nothing for a constant
  target.
- **Spec and tests.**
  - Spec 62 ends at §26 (`:2140`, file end `:2203`), so the new section
    is §27.
  - The seed goes in `conformance/stdlib/graphs/`, beside
    `seed-reachability-target-or.md`.
  - The test pattern is
    `crates/ken-elaborator/tests/cat_graphs_reachability_target_or.rs`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Spec 62 §27, the two constants and two catalog laws with any private
helper, a seed, the package test rows and the status lines. No §1 to §26
operation or law type moves, and there is no kernel or surface change.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on the
  landed base, with rc 0, no `Axiom`, and `trusted_base()` unchanged as an
  identity set. It rules:
  - the constants' and laws' names, binder order and placement;
  - the closing terms, and which helpers stay private;
  - every consumer root of the touched exports, swept across `catalog/`,
    `conformance/`, `crates/`, `spec/` and `library/`, including any exact
    export roster and count-bearing sentence.
- **AC-1.** §27 states both laws by their public types. CV and the
  Architect review it, with a Decision.
- **AC-2 (amended by Architect AC-0 `evt_59zhb4myesavd`).** The seed's
  accepted law rows are open in `q`, `fq`, `g` and `s`, and each cites its
  law.
  - The never row closed by `Refl` refuses; with `q` and `fq` open the
    search is stuck. It is the only computation refusal.
  - The always side has no computation row of either outcome: the search
    tests the start vertex first, so the row computes, and that order is
    not contract. The seed states this as its residual.
  - Two twins, each on a fresh accepted prefix, swap the constants on a
    closed one-vertex loop graph: always claimed unreachable by the never
    law, and never claimed reachable by the always law. Both refuse
    against closed controls that cite neither law.
- **AC-T.** The package test asserts `trusted_base()` unchanged as an
  identity set on the assembled candidate. No Decision opens until it
  passes.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- A law needs an `Axiom`, a kernel or surface change, or a premise.
- The proof needs a new public export outside Dependency.
- AC-T finds `trusted_base()` changed as an identity set.
- A change to an existing §1 to §26 operation or law type.

Checks: 4 fired. I read `graph_reachable_edgeless`, the witness
extraction and completeness laws, and §25's constant on `7274dfe4a`. 3
fired. I grepped Dependency and spec 62 for a constant target and found
only the edgeless graph constant. 8 fired. The swapped twin is false on a
one-vertex graph whatever its edges, so it separates the law from one
that answers every constant target the same way.
