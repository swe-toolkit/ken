---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT
title: "Slice A of the carried-loop IH transport: declare a carried-recursor emission owner kind, issue case-scope records to it additively through the census, and give the class-A keys 1704 and 791 (px10 argv_pipe) carried units with their own in-case incoming checked-IH edge"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NONTAIL-IH-RETURNING-CALL]
blocks: [LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC]
github: null
origin: "Architect ruling evt_4e8h4fqhhetgv on the NONTAIL AC-5 transport stop (branch b, split), accepted by the Steward evt_2n9cq2bw4j56n. Split into A (this node) and BC by Architect AC-0b ruling evt_18r0xfexzb9b6. Steward-filed per COORDINATION section 2."
---

# Carried-loop IH transport, slice A

## Objective

The class-A carried keys `CarriedRecursorKey{origin: 1704}` (host S12)
and `{origin: 791}` (host S13) on px10 argv_pipe become carried units
under a new `CarriedRecursor` emission owner. The other five census keys
refuse with a new, named reason. No px10 row flips native in this
slice: each row also holds class B or C keys, which are slice BC
(`LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC`). That is expected, not a
failure.

## Settled inputs (NONTAIL `e82457262`; anchors perishable)

- **Why the seal is there.** The carried IH's first arrival at the
  BinderField seats (1714,1)/(1720,1) and (791,1)/(797,1) is a store
  into a host-effect `Vis` that crosses the process boundary. The
  existing representation (RT-CHECKED-IH-FUNCTIONAL-REPRESENTATION:
  `CheckedIhCapturedEnvironment`, `CheckedIhEnvironmentTransport`,
  static K-call target) only issues for continuation units.
- **Census (AC-0b, `evt_4v4dfn92gs1av`; ruling `evt_18r0xfexzb9b6`).**
  Seven keys. Class A (1704, 791): case scope emitted by the host plus
  one outside owner whose case-scope facts are one edge family (bracket
  row by base owner, one checked-IH transport source, the synthesized
  aggregate at that seat). Class B (1935, 1022, 1216) and class C (1883,
  970, 12 emitters) are slice BC.
- **Owner kind (binds both slices).** Add
  `ContinuationEmissionOwner::CarriedRecursor(CarriedRecursorUnitId)`,
  keyed on `CarriedRecursorKey` (origin, frame) only. No host in the
  identity. No `PredeclaredFunctionId` is minted. Every match on the
  owner gets an explicit arm, no `_ =>`; Fusion owners stay ineligible.
- **Transport fan-in.** The builder (aggregates.rs ~6900) requires a
  `Specialization` destination and rejects `destination == source`;
  lowering resolves by `checked_ih_environment_transport_at` (core.rs
  ~8451). Records are issued by seat containment in
  `emission_owners_containing` (static_transition.rs ~884).
- **Rejected:** an invocation-local record stored into the aggregate,
  a closure carrier (`boundary.rs:1258`), and a `{key, host}` identity
  (dynamic context naming static code; RT-NATIVE-FNSPLIT).

## Deliverable

Items 1-5 of `evt_18r0xfexzb9b6`: the owner kind; a third
`emission_owners_containing` arm issuing additively through
`carried_recursor_owns_scope` (every current owner keeps every record);
the receiving-unit fields widened to a unit sum
(`KCallPlacement::Transported.destination_unit`,
`CheckedIhEnvironmentTransport.source_specialization`, the input of
`checked_ih_coordinate_run`), with the self-transport refusal relaxed
only for the same `CarriedRecursor(u)` on both sides; the recursive
activation's own in-case incoming edge with destination
`CarriedRecursor(u)`; and eligibility refusing every other shape with
`CaseScopeEmittedByOtherSpecialization { origin, owner }`.

## Acceptance

- **AC-1.** 1704 and 791 are carried units under `CarriedRecursor`.
  1935, 1022, 1216, 1883 and 970 refuse with
  `CaseScopeEmittedByOtherSpecialization`. On unchanged code all seven
  refuse with `EmissionOwnerNotPredeclared`, so the receipt names both
  results per key.
- **AC-2.** The first in-place activation is unchanged: every
  pre-existing owner's records, and the host's lexical-only transports
  (landing outside case scope, e.g. 2405/2427/2462), are identical in
  the plan before and after.
- **AC-3.** Reverting the owner arm restores the seven-key
  `EmissionOwnerNotPredeclared` result; restore byte-identically. Named
  targets pass; Full CI green on the exact candidate.

## Stop conditions

- 1704 or 791 needs any family beyond the in-case edge family
  re-destined (advancing stop 1).
- A change to either durable plan or template byte format.
- A `PredeclaredFunctionId` for a specialization-owned body
  (`continuations.rs:93`), or a host in the unit identity.
