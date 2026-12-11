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
origin: "Architect rulings evt_3vhr0r39fw5m (PLAN-OWNERSHIP P0 STOP upheld, recut slice 3), evt_p2gtqes7h1bv (per-S lineage placement), AC-0 evt_7rzwcbpfgxfqe (chain ancestry). Steward, 2026-12-11."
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
- Lineage relation (Architect AC-0 `evt_7rzwcbpfgxfqe`, superseding the
  truncated S10/S11 observation): for a source whose emission root is
  `ClosureArgument(_)`, the destination is the unique geometric candidate D
  with `Specialization(D.id())` on the source's emission-owner chain
  (`continuation_emission_chain_contains`). Measured: 83 CA-rooted sources,
  exactly 1 on-chain hit each, plus 12 Predeclared. Zero or several on-chain
  hits refuse by name (`CheckedIhEnvironmentTransports`), not as an
  invariant. Predeclared and Fusion roots keep today's behaviour.
- The family has three sites, all owned here: the K-call placement
  (Edit 5), the input-claim refusal in
  `build_checked_ih_environment_transports`, and the validator row (moved
  from `unowned` to the scope_context re-issue law).

## Deliverable

Place each checked-IH environment of a CA-rooted source at its on-chain
destination (relation above), replacing the Edit 5 refusal, and admit the
other two family sites per `evt_7rzwcbpfgxfqe`. Post with the handoff the
input-claim arm counts for CA-rooted sources and the count of non-CA
sources whose single candidate is CA-rooted (nonzero is a STOP).

The three families and the carrier environment lookup read only the
enumerator and re-issue each excluded-O record once per S, owner
`ClosureArgument(S)`, O as provenance. No cast to
`Predeclared(closure_argument_function(S))`.

## Acceptance

- **AC-1.** Both sentinels move: line_service and supervisor build with
  exec = run on their behaviour rows, or refuse with a named product
  refusal at the next first error. An internal invariant text does not
  satisfy AC-1. The LSCA text is shared with `ContinuationLowering`, so each
  sentinel asserts the recorded family; reverting returns the family to the
  slice-2 value. Restore byte-identically. Stopping at
  `ContinuationLowering` is the expected next wall (post it; the Steward
  scopes it). Stopping at one of this slice's families is a STOP to the
  Architect.
- **AC-1b.** Selecting the first geometric hit instead of the on-chain one
  reddens a named row through the validator, family
  `CheckedIhEnvironmentTransports`. Restore byte-identically.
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
