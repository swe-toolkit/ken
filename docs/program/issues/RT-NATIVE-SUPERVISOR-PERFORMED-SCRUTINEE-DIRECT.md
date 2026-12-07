---
id: RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT
title: "A performing member call with a closure argument, lowered on the value route beneath the host fallback scrutinee of a bracket, refuses R4 because the host spine is not carried there. Carry the host spine through the fallback scrutinee (Architect AC-0 rule 1), so v2, v3 and v0 build with exec equal to run and every base-building host_bind program keeps byte-identical artifacts"
status: draft
owner: verify
size: M
tier: T2
gate: architect
depends_on: [RT-NATIVE-HOST-SCRUTINEE-MEMBER-CERTIFY]
blocks: []
github: null
origin: "Architect SUPERVISOR AC-0 ruling evt_7dhm1z5wwhs4x sections 5 and 7(B): the supervisor's blocker is the bracket's value route, which needs its own design AC-0, after the scrutinee certification extension. Linux ABI section 6 exit on the native lane; operator: L1b handles every Linux ABI node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# The host spine reaches the fallback scrutinee

## Objective

Erasure carries the host spine while the host fallback lowers a
computational match's scrutinee on the value route (AC-0 ruling
evt_6w9gnyqnfm4x4, rule 1). v2, v3 and v0 build with exec equal to run.
Every program that built before keeps byte-identical artifacts.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The code is ruled.** Section 3 of the ruling gives the four edits in
  `crates/ken-elaborator/src/erasure.rs`: (a) the collector field at
  `:1431`, (b) the save and restore around the fallback at `:4590`-`:4603`,
  restored on the error path too, (c) the spine passed to
  `performed_bind_call` at `:4100`, and (d) the spine passed to
  `lower_emitted_member_call` at `:4173` only while classifying.
- **Fan-in.** Rule 1 reaches only R4 site `:646`, and `:467`, `:3709`,
  `:3750` and `:4798` are unchanged.
- **Out of this WP.** The supervisor stays at R4 run_actions formal 7 at
  main (site `:3750`). line_service stays at E0079
  `performed_call_scrutinee_not_direct`, a different producer, now
  RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY. Rule 2 needs Runtime
  planner support and is not shipped.
- **Fixtures.** `/workspaces/ken/.scratch/arch-scrut-run/fx/` (untracked;
  copy into the WP's fixtures). The D0 diff is at
  `.scratch/architect-rulings/scrutinee-direct-d0/erasure-d0-final.diff`;
  ship only rule 1, without its trace instrumentation.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Rule 1 in `erasure.rs`, its rows, fixtures and one erasure unit row. No
kernel, surface, spec, catalog, runtime-support or planner change, and
the px10 rows keep refusing.

## Acceptance

- **AC-1.** v2 (base R4 formal 6), v3 and v0 (base R4 formal 7) build
  with exec equal to run, exit 0, stdout `action`. v1_nobracket,
  multileaf0, p2, p8, line-wrap-control and the T2 witness keep exec
  equal to run with byte-identical object, entrypoint and starter.
- **AC-2.** The px10 rows and erasure unit rows pass by name. The
  sentinels hold the ruling's section 5 first errors exactly, the
  supervisor at R4 formal 7 at main and line_service at E0079 at
  run_actions. One unit row shows an erroring fallback scrutinee leaves
  `host_scrutinee_spine` as it was.
- **AC-M.** Reverting (b) alone, and (d) alone, each returns v2, v3 and
  v0 to R4. Restore each byte-identically.
- **AC-I (corpus identity).** Build all 206 `host_bind` programs
  (`.scratch/arch-scrut-run/sweep-all.txt`, runner `sweep.sh` in rule-1
  mode), base against candidate, one build at a time under the build
  lock. Every base-building program has an identical artifact hash, and
  every change is a base refusal that now builds, listed with its exec
  equal to run result.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- AC-I finds a base-building program whose artifact changes.
- A row needs rule 2, a planner change, or a change to which
  self-recursive shapes refuse.
