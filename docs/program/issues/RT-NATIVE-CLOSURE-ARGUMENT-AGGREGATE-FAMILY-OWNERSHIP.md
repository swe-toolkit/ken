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
origin: "Architect rulings evt_3vhr0r39fw5m (PLAN-OWNERSHIP P0 STOP upheld, recut slice 3), evt_p2gtqes7h1bv (per-S lineage placement), AC-0 evt_7rzwcbpfgxfqe (chain ancestry), evt_3y83j2trwfxzq (re-issued record identity; slice widened to the reader closure), evt_1xjke9za39d5p (P1 census ruled: size L, no recut), evt_6xhzk3x09s541 (members re-key; map census), evt_3gbjshkfp43e1 (§1b shared predicate), evt_4bf34n3epdqqm (stop 3 ruled: reading (b), closed worker key at interning), evt_43ap16xv8serv (D0 return: step 0 coordinate lookup, S4). Steward, 2026-12-11."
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
- **Re-issued record identity** (Architect `evt_3y83j2trwfxzq`). A
  re-issued record is identified by its source coordinates plus its
  emission root. Every selector over a re-issued population also filters on
  the record's emission root equal to the reading row's
  (`continuation_emission_root`), through one shared selector helper, not
  per-site predicates. K-call placement is the one exception: it crosses
  roots and keeps the chain-ancestry relation above. For Predeclared and
  Fusion roots the filter is the identity, so non-CA output stays
  byte-identical. This is record identity, not a lineage relation; the
  same-root stop condition governs placement only.
- The family has three sites, all owned here: the K-call placement
  (Edit 5), the input-claim refusal in
  `build_checked_ih_environment_transports`, and the validator row (moved
  from `unowned` to the scope_context re-issue law).

## Deliverable

**First, P1 (non-advancing, disposable WIP).** Census every selector that
filters by a `StaticOriginId` equality over continuation_units and
continuation_contexts, `bracket_settlements.regions`,
static_response_continuations, the deferred and returned-Vis candidate
rows, and the three aggregate families. For each: file:line, the
instrumented maximum match multiplicity in line_service and in supervisor,
and whether the reading row carries its emission root on its own plane.
Count it; do not infer it from grep (about 45 sites in 15 files at
53545b6e4). Ruled `evt_1xjke9za39d5p`: no representation stop; size L,
no recut, no slice 3b.

**Then** apply the record-identity filter at every census site with
multiplicity above 1 or on a re-issued population, starting with
`carried_invocation_context` (closure.rs:1766, reading row `unit` at the
:1675 caller) and `returned_bracket_settlement` (returned_vis.rs:846,
reading row the response owner, region root from its `context` key). This
slice owns the reader closure; there is no slice 3b.

The closure as ruled (`evt_1xjke9za39d5p`, `evt_6xhzk3x09s541`; the
rulings carry the site lists and stop triggers):

- **Selectors.** One shared helper filters on the reading row's
  emission root at the Group I sites. The named set folds, existence
  booleans and issuance sites stay unfiltered.
- **Unreached re-issued sites** (selected_pending_calls.rs and
  responses.rs:5228): unique-or-refuse by name, with no root added. They
  are listed in the handoff as guarded, unpinned residuals.
- **Aggregate ownership folds** (aggregates.rs:6039 and :6107): a
  permanent per-owner verdict guard. A sentinel reaching it is a STOP.
- **Maps.** `PendingVisRecordProtocol.members` is re-keyed to
  `PendingVisMemberKey { origin, root }` through one `member_root`
  constructor shared by the planner insert and the lowering read; the value
  type is unchanged. Census the 38 bare-`StaticOriginId` maps under
  planning/: a single-record map with inserts from more than one root takes
  the same re-key. A needed value-type change is a STOP.
- **Handoff measurements:** mint root match counts (A), CA-root key count
  (B), the map census (C), every :852 caller with its root, and the
  aggregates.rs:10987 owner arm count on both sentinels.

**Closed worker key** (ruled `evt_4bf34n3epdqqm`, reading (b); (a) and (c)
rejected). The shared predicate (`evt_3gbjshkfp43e1`): a fact consumed
under a ClosureArgument emission root is read from the source-keyed (O)
plane instead of S's own specialization record. Fix it once at interning,
not per consumer:

- **Key.** A continuation unit interned under a CA root R with
  `closure_arguments.workers[(scope_context(R), defining_origin)] = W`
  carries W's shape in `key.worker`: `function =
  closure_argument_function(W)`; `captures` = the retained dynamic captures
  in source order with static slots removed, then each `W.arguments[i]`
  run's words in order. With no W the key is unchanged.
- **Provenance.** `ContinuationWorkerCaptureProvenance.ordinal` becomes W's
  ABI ordinal; add `source_capture: Option<u32>` (`None` for a run word) and
  `ContinuationWorkerCaptureSource::StaticArgumentRun { argument, word }`,
  whose coordinate is S's entry coordinate taken from
  `closure_argument_continuation_inputs` (not recomputed).
- **Consumers.** Each new exhaustive-match arm reads the run word's
  S-entry coordinate or refuses by name. An ordinal used as a source child
  position (aggregates.rs:5972-5980) switches to `source_capture` and
  refuses on `None`. The census emits one `PerEmitterCaptureResult` per W
  word; delete the 11-word-run refusal.
- **Retain** the members re-key, the meet guard, item 2's
  unique-or-refuse families, item 6, the `argument.worker.is_some()`
  refusal (continuations.rs:4965) and every passing row.
- **D0 first** (non-advancing): (i) whether the CA-rooted and Shared-root
  keys at the wall are distinct; (ii) the count of
  `ContinuationWorkerCaptureSource` match sites and ordinal-as-child-position
  uses; (iii) at the wall, `specialized_capture_count(W)` and the lowered
  closure length at core.rs:14967. D0 returned (`evt_3zhdsz2ktkttw`): (i)
  distinct; (ii) 13 match sites, one ordinal-as-child use; (iii) W = 23
  (12 retained + 11 run, mid-list slot), lowering not reached. The
  lowering-length comparison at core.rs:14967 is still owed when a sentinel
  reaches it; a planner formula does not stand in for it.
- **Step 0 before the key** (`evt_43ap16xv8serv`). Add
  `closure_argument_static_index` beside `closure_argument_entry_position`
  (closure_arguments.rs), keyed by parameter position (Declaration scope)
  or capture ordinal (CapturingClosure scope), and use it in
  `closure_argument_continuation_inputs` in place of the ABI-position
  lookup, keeping the internal error text. Unit test: a CapturingClosure
  record with non-zero parameters expands its static capture slot to
  exactly `argument.captures` words; comparing against the ABI position
  again reddens it. Then re-run the 121-unit probe: all expand, each length
  equals `argument.captures`, `specialized_capture_count(W) == retained +
  sum(runs)` per unit, and the line_service wall W is 23.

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
- **AC-1b.** Retired from this slice into
  `RT-NATIVE-STATIC-CLOSURE-RESPONSE-ARGUMENT` (Architect
  `evt_4pndc84qvrje8` Q2, outcome (b)): the first-geometric-hit mutation
  reddens 0 committed rows at `1b85ac2d2` (`evt_343w21t01tm8w`), because
  phase A refuses before the sentinels reach those sites.
- **AC-1c.** Closed key: under a CA root, no unit key or per-emitter
  record names a static formal by its source coordinate. A validator after
  the per-emitter build refuses by name ("a closure-argument emission names
  a static formal by its source coordinate") on any `EntryAbi` coordinate
  with `closure_argument_entry_position(replacement, position) == None`.
  Interning the CA-rooted key with the source capture list reddens it.
  Restore byte-identically.
- **AC-2.** Touched targets pass by name; LSCA refusal rows keep their
  texts. Full CI green.

## Stop conditions

- A kernel, surface, runtime representation or durable plan byte change
  is needed.
- A family needs facts that are not per S.
- The lineage relation cannot be stated without source-origin geometry or
  same-root matching.
- A census site's reading row has no emission root on its own plane (for
  example a region whose context is `BracketResponseContextKey::Inline`).
  That is a representation change.
- Closed key (`evt_4bf34n3epdqqm`): (S1) the D0 (i) keys are shared between
  roots (do not fork the key); (S2) any D0 (iii) count disagrees, or the
  expansion's length differs from `argument.captures`; (S3) the next first
  family reads another per-S fact from the source plane: report it as an
  instance of the same predicate, do not special-case it; (S4) any of the
  83 generated-context units for which `closure_argument_static_index`
  returns `None` after step 0 (a genuine absence): report the unit, the
  source descriptor and the record's argument positions.

## Symptom inventory

1. `carried_invocation_context` (closure.rs:1766) and
   `returned_bracket_settlement` (returned_vis.rs:846) refuse because they
   select a per-S re-issued record by source-origin coordinates alone.
   Keyed on source origin. (STOP `evt_4v2zb5bd8v026`, ruled
   `evt_3y83j2trwfxzq`.)
2. `PendingVisRecordProtocol.members` (returned_vis.rs:88) collides on two
   per-S successor rows of one returned Vis — keyed on source origin.
   (STOP `evt_473nwnxcfdwtg`.)
3. The per-emitter census (`per_emitter_availability.rs`) reads a worker's
   captures off the source worker key (`unit.key.worker.captures`, in O's
   entry coordinates) under a ClosureArgument emission root. O's static
   formal `next` arrives as one capture, but S's entry expands it to an
   11-word static run, so one `PerEmitterCaptureResult` cannot classify it.
   Keyed on the source worker (O) coordinates. (STOP `evt_2jwvvqawfj6rz`.)

§1b (`evt_3gbjshkfp43e1`): entries 1-3 share one predicate, closed by the
worker key ruling `evt_4bf34n3epdqqm`. §1a count 3; the next re-trigger is
the 6th.

Checks: 2 fired: the N0003 at `aggregates.rs:11862` resolves to
`recursive_residual_dispositions.owner` (Architect), one of this slice's
families.
