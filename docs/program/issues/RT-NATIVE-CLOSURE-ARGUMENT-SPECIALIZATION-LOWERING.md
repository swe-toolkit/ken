---
id: RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING
title: "After SCRA, line_service refuses at the closure-argument continuation-lowering family and supervisor at the producer-alternative-set family. Own the alternative sets per specialization and lower closure-argument specializations as their own units"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "SCRA AC-1 measurement evt_59b1sz0nr0e9b and QA evt_1z2wep41xapm8, reported by runtime-leader evt_43krq4nhpyq0 (thr_7ck71nt8tgprv). Steward-framed, 2026-12-12."
---

# Lower closure-argument specializations

## Objective

`line_service` and `supervisor` pass the closure-argument owner
validation and reach native lowering, which emits each closure-argument
specialization. Each program then builds and runs with the reference
result, or stops at a named first error past this WP's families.

## Settled inputs (main `2b517c49e`)

- **line_service.** Population 0 for
  `responses.static_closure_response_arguments`. It now refuses at
  `lowering.closure_argument_continuations`: the loop after the family
  scan in `closure_arguments.rs` (~1430) refuses every re-issued
  continuation whose emission root is `ClosureArgument(S)`. The source
  comment states why: native lowering still defines each unit as
  `Predeclared(unit.function)` and declares no call that a
  closure-argument specialization emits.
- **supervisor.** Population 0 for the same response family. It refuses
  at `aggregates.producer_alternative_sets`: the family scan at
  `closure_arguments.rs` ~1405 finds a producer-alternative set whose
  `emission_owner` is a replaced declaration.
- **Precedent.** AGGREGATE-FAMILY (`348fbb5fa`) and SCRA (`2b517c49e`)
  re-key a family's records to the `ClosureArgument(S)` owner. The
  StaticWorker lowering stop that the Architect carried to the first
  slice reaching it applies here.

## Acceptance

- **AC-0 (Architect).** Rule how a closure-argument specialization is
  lowered as a unit, and its calls declared. Rule whether the supervisor
  family is the same re-key as AGGREGATE-FAMILY or needs its own design.
  Split into slices if the two do not share a mechanism.
- **AC-1.** On both sentinels, the population of both families is 0.
  Each program builds and runs with the reference result, or its first
  error past these families is named, with code, site and population.
- **AC-2.** Mutation: restore the continuation-lowering refusal, or drop
  the alternative-set re-key. The matching sentinel row goes red, and
  restoring it byte-identically turns it green.
- **AC-3.** CI is green.

## Stop conditions

- A kernel, surface, catalog or example change is needed.
- Lowering a specialization needs a new value representation.
- A sentinel's next first error is in a family that this WP's mechanism
  should have closed.

## Residuals

Recorded under the Architect's stop-3 rulings (evt_4261f3h6w33wc,
evt_3etsx6ed206zz, evt_2rgcz27b0dhm).

- **Relay lineage (C3).** Relay drive pairs and routes are admitted by
  lineage from semantic provenance. No corpus row reaches the
  `ClosureArgument`-rooted arm: 0 such relay keys across the
  plan-ownership, hostio-answer-member, static-closure, nontail,
  supervisor and network-service rows. An origin with no function owner
  gets empty provenance and is admitted, as `UnclassifiedMaterializations`
  is today.
- **Closure-argument worker x continuation template (C4).** The follow-on
  is an override filter, not a re-key. Continuation contexts whose
  enclosing specialization is rooted at `ClosureArgument(_)` were measured
  in both programs: the one-specialization fixture (worker bodies 958 and
  1025) and supervisor (99 contexts). So the closure-argument calls into
  those bodies did retarget.
- **Supervisor's checked-template ledger.** The ledger mismatch (template
  24, body 3237) sits behind the C4 refusal and comes back when these
  workers are lowered.
- **m2/m4 debt.** It carries on the line_service, supervisor and
  one-specialization tripwire rows and on both CLI pins. No row defines a
  closure-argument body that emits a re-issued continuation, so neither
  mutation can change an observed outcome yet.

## Symptom inventory

Append one line per hard stop; never rewrite history.

```text
SYMPTOM INVENTORY
1. static-worker member validator selects the source ClosureBody for a
   capturing-worker-keyed specialization — keyed on worker.closure_origin
   (source identity) instead of the key's capturing_worker (evt_3df386gsqx0d6)
2. carried-recursor eligibility reads an aggregate-ownership
   BoundaryClosureEnvironment row under the replaced declaration's raw owner
   (Predeclared(6) at CA1's seat 966) — keyed on the source declaration owner
   instead of the specialization root (evt_g8psk81hxwcr)
3. per-unit census records issued under Predeclared(unit.function()) for a
   closure-argument unit lowered under ClosureArgument(S) — keyed on the
   unit's function instead of its emission owner (evt_4261f3h6w33wc)
```

As built: symptom 2 was retired by `8ca854ba6`. The live boundary is C4's
`closure_arguments.rs:1312`.
