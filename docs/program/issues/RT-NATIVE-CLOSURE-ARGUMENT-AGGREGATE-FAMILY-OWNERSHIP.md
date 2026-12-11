---
id: RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP
title: "Re-issue the aggregate plan families of a declaration replaced by closure-argument specializations once per specialization, so line_service and supervisor build past the plan-ownership refusal"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-CLOSURE-ARGUMENT-RESPONSE-FAMILY-OWNERSHIP]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect rulings evt_3vhr0r39fw5m (PLAN-OWNERSHIP P0 STOP upheld, recut slice 3) and evt_p2gtqes7h1bv (per-S lineage placement). Steward, 2026-12-11."
---

# Closure-argument specializations own the aggregate families

## Objective

`line_service` and `supervisor` get past the closure-argument
plan-ownership refusal in native-build: both LSCA sentinels move to the
program's next first error, or to a build.

## Settled inputs (re-check on slice 2 landed)

- Slices 1 and 2 land the enumerator, the `ClosureArgument(S)` owner for
  both scopes, the validator law, and the continuation and response
  re-issue (Architect `evt_3vhr0r39fw5m`).
- P0 (`evt_5mg9eqexc8e9j`) counted excluded-owner records in
  `recursive_residual_dispositions` (1 line_service, 3 supervisor),
  `per_emitter_materializations` (1, 3) and
  `unclassified_materializations` (1, 3).
- The internal N0003 "a construct carrier Child has no governed lexical
  environment" (`aggregates.rs:11862`) reads
  `boundary_closure_crossing_environment(disposition.owner, origin)` off a
  `recursive_residual_dispositions` record; it is this predicate, not a
  further wall.
- Slice 2 Edit 5 (Architect `evt_p2gtqes7h1bv`) refuses by name
  (`CheckedIhEnvironmentTransports`) at K-call placement. That refusal is
  temporary; this slice replaces it.
- Observed placements: line_service source S10 to candidate destinations
  {S0, S1}; supervisor source S11 to {S1, S4}. The source root is not among
  the destination roots.

## Deliverable

First measure and write down the closure-argument lineage relation (which S
a source may place into), covering the two observed cases above. Do not use
shared source-origin geometry and do not assume same-root matching. Then
place each checked-IH environment per S within the source's lineage,
replacing the Edit 5 refusal.


The three families and the carrier environment lookup read only the
enumerator and re-issue each excluded-O record once per S, owner
`ClosureArgument(S)`, O as provenance. No cast to
`Predeclared(closure_argument_function(S))`.

## Acceptance

- **AC-1.** Both sentinels move: line_service and supervisor build with
  exec = run on their behaviour rows, or refuse with a named product
  refusal at the next first error. An internal invariant text does not
  satisfy AC-1. Reverting the re-issue returns both to the LSCA text;
  restore byte-identically.
- **AC-1b.** The Edit 5 refusal text is gone from both programs' paths;
  a mutation that places outside the lineage reddens a named row.
- **AC-2.** Touched targets pass by name; LSCA refusal rows keep their
  texts. Full CI green.

## Stop conditions

- A kernel, surface, runtime representation or durable plan byte change
  is needed.
- A family needs facts that are not per S.
- The lineage relation cannot be stated without source-origin geometry or
  same-root matching.

Checks: 2 fired: the N0003 at `aggregates.rs:11862` resolves to
`recursive_residual_dispositions.owner` (Architect), one of this slice's
families.
