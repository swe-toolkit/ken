---
id: LANG-ELAB-SCOPE-RESTORE-ALL-PROFILES
title: "Ten active-split pops and eleven hidden-binder pops in elab.rs run only as debug_assert_eq! operands, so a build without debug assertions leaves the outer split on top and a hidden position recorded after the scope exits. Restore both stacks in ordinary code in every build profile, and pin each stack with assertions disabled"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 1. Steward-filed per COORDINATION section 2."
---

# Elaborator scope restores in every build profile

## Objective

Every exit of a scope that pushes `cx.active_splits` or
`cx.hidden_positions` pops it in ordinary code. A release build elaborates
nested and sibling scopes with the same visible names and the same top
split as a debug build.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **The defect.** In `crates/ken-elaborator/src/elab.rs`, 10 lines read
  `debug_assert_eq!(cx.active_splits.pop(), Some(split_id))` (for example
  `:2573`, `:2814`, `:11099` in `check_match_dependent`) and 11 read
  `debug_assert_eq!(cx.hidden_positions.pop(), ...)` (for example `:2468`,
  `:10119`, `:26646`). With debug assertions off, the pop is not
  evaluated. The release profile is left at defaults (`Cargo.toml:63`), so
  it has debug assertions off.
- **The readers.** Refinement reads the top active split (`:1087`), and
  surface-name lookup skips hidden positions (`:1256`).
- **The right shape exists.** The general pattern matrix pops
  unconditionally and asserts on the result (`:27747`).
- **Tests run debug.** CI and local tests build the dev profile, so no
  current row can see the defect.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The pop sites in `elab.rs`, any shared exit helper that consolidates them
where the invariants match, and the pins. Also the same mechanism in the
formatter, `layout.rs:2129` (`debug_assert!(names.insert(..))` in
`collect_let_segment`), with one row: a let chain that rebinds a
first-group name formats identically with debug assertions off
(Steward, on the Architect AC-0 `evt_7c5j7b3tn5n4d`). Retry snapshot semantics,
diagnostics and the recursive frame budget do not change. No kernel,
surface, spec or catalog change.

## Acceptance

- **AC-0 (Architect, before code).** Rule how a row observes each stack
  with debug assertions disabled, and which sites share one exit helper.
  Recount the sites on the base.
- **AC-1.** For each stack, a row with assertions disabled fails on the
  base and passes on the candidate. One row checks that a sibling or
  nested scope sees the original outer split after exit. Another checks
  that a binder hidden inside the scope is visible again after exit. Each
  also takes an error exit from the enclosed operation. The same rows pass
  with assertions enabled.
- **AC-2.** `lang_infer_if_split_demand_route` and the nested
  dependent-match rows of `elab_recursive_frame_budget` pass by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- A pop cannot move to ordinary code without changing a retry snapshot,
  a diagnostic or the frame budget.
- AC-1 needs a change to the release profile or to CI.
