---
id: RT-RECURSION-GRAPH-ONCE
title: "add_admitted_recursion_metadata builds the whole reverse reference graph inside its per-component loop. Build it once per package, with component order, deterministic symbols and package hashes unchanged and each traversal's edge selection preserved"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 6. Steward-filed per COORDINATION section 2."
---

# The recursion metadata graph is built once

## Objective

`add_admitted_recursion_metadata` builds its reverse reference graph once
per package. Emitted group membership, symbols and package hashes are
unchanged.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- The reverse graph is built at `compiler_driver.rs:4153`, inside the
  per-component loop of `add_admitted_recursion_metadata` (`:4130`).
- The package walker (`:4224`) skips type positions, while the kernel's
  transparent-reference index (`ken-kernel/src/env.rs:852`) includes them.
  Each keeps its own edge selection; a shared helper is out of scope
  unless a second consumer has the same edge contract.
- Proof and termination authority stays with the kernel's admission gate.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`add_admitted_recursion_metadata` and its unit rows. No kernel, surface,
spec or catalog change.

## Acceptance

- **AC-1.** On an acyclic set, a self-cycle and a mutual group, emitted
  group membership, deterministic symbols and package hashes are equal
  before and after. A mixed graph with more than one component shows the
  reverse graph is built once.
- **AC-2.** The recursive-closure row of `px8l_recursive_decl_native`
  passes by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- Hoisting the graph changes component order or symbol assignment.
