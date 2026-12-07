---
id: RT-NATIVE-PREPARATION-STAGES-EXPLICIT
title: "prepare_native_program_from_elaborated sets main_has_host_effect to true after checked-main admission and still branches on it three times, including an alternate erasure call, and its normalization, erasure and planning, and artifact binding steps have no code-level boundaries. Make checked-host preparation unconditional and give the three stages boundaries, with closure membership, hashes and plan bytes unchanged"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 3. Steward-filed per COORDINATION section 2."
---

# Native preparation has explicit stages

## Objective

`prepare_native_program_from_elaborated` reads top-down as normalization,
erasure and planning, then artifact binding. The checked-host path is the
only path. Every artifact it produces is byte-identical to today's.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **The dead flag.** `let main_has_host_effect = true;`
  (`compiler_driver.rs:2706`) guards three branches (`:2740`, `:3053`,
  `:3078`). The last selects an alternate erasure call that cannot run.
- **The stages.** The normalized body writer (`:2884`), the executable
  view (`:3043`) and the preparation boundary (`:3131`). Preparation
  already returns an immutable object that emission consumes.
- **Keep.** The separate generic package API, the coupling of each body
  version to its positional erasure plan, and the meaning of the source
  package and executable-view identities.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

`compiler_driver.rs` preparation code and its unit rows. No kernel,
surface, spec, catalog, runtime-support or emitted-artifact change.

## Acceptance

- **AC-0 (Architect, before code).** Rule the stage boundaries and the
  identity each one carries.
- **AC-1.** For a `Ret`-only `HostIO` root and an effectful root, the
  selected closure membership, package hashes and plan bytes at each
  boundary are equal before and after. Both programs keep their
  observations, and a refused recursive source still fails before
  emission.
- **AC-2.** Named rows of `px4b_native_production` and
  `px8l_recursive_decl_native` pass.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- Any boundary changes a hash, plan byte or closure member.
- Removing the flag's dead branch exposes a live caller of the alternate
  erasure call.
