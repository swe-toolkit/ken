---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC
title: "Slice BC of the carried-loop IH transport: at a host-carried key, the BinderField self-resumption returns through the landed carried resume site instead of sealing, so the px10 argv_pipe rows native-build with exec = run"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT]
blocks: []
github: null
origin: "Split from LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT by Architect AC-0b ruling evt_18r0xfexzb9b6. Carries the former frame's native-run AC, NONTAIL's former AC-5 (tripwire T-b) and A+C GAP-2. Restated on landed R2-prime by Architect AC-0 ruling evt_691txrvrje1gq. Steward-filed per COORDINATION section 2."
---

# Carried-loop IH transport, slice BC

## Objective

At G-argv `u3:76` and live alternate `u3:74`, neither row records any of
the eight `CarriedLoopBinderFieldSealed` seals (4 at (1704,1710,1), 4 at
(791,797,1)), and both rows native-build and match `ken run` in stdout,
stderr and status.

## Settled inputs (anchors perishable)

- **Landed owner model (R2-prime, main `8ca854ba6`).** Host-route
  membership: `install_host_carried_recursors` (carried_recursor.rs,
  called at core.rs:2956), the typed `HostRouteInlineReason`, and the
  returning resume site `lower_carried_resume_site` (core.rs:16868).
  `ContinuationEmissionOwner` is `Predeclared | Specialization`; there is
  no `CarriedRecursorUnitId` and no `CaseScopeEmittedByOtherSpecialization`.
- **Mechanism (Architect evt_691txrvrje1gq section 3).** The only seal
  emitter is the `CarriedSelfResumption::BinderField` arm (core.rs:16657),
  which traps unconditionally. When `has_carried_recursor(eliminator)`
  holds, BinderField takes the same `returns` path the `LiveSuffix` arm
  already takes; the answer returned through the invocation-return frame
  fills the field and is stored into the Vis aggregate as today. When the
  key is not host-carried, the seal stays exactly as it is (fail-closed).
- **Keys stay as ruled.** 1935 and 1022 are already host-carried. 1883 and
  970 (ComposedForwardRet) and 1216 (OuterTransportOwner) stay inline.
- **No collapse** of the class-C caller-side writers (census
  evt_5xms869qmtb34: 7 widths, 17-29 fields, distinct outer body).
- **Rejected:** an invocation-local record, a closure carrier, a host or
  calling context in the unit identity, a `PredeclaredFunctionId`.

## Acceptance

- **AC-0 (done).** Census evt_5xms869qmtb34; ruling evt_691txrvrje1gq.
- **AC-0b (read-only plus one uncommitted probe, before any commit).** One
  row per seal: the lowering Function/specialization and its emission
  owner; whether `CarriedRecursorKey{origin 1704|791, frame}` is in
  `host_carried_recursors` on main; whether the seal is lowered inside the
  host route's frame or in a case scope emitted by another
  specialization; any inline-reason key on the path. Probe the arm change
  and report seal count, emission result, dominance verifier and `ken run`
  parity for both rows, then revert (cmp). The Architect sizes on this
  table; size M holds only if all 8 seals are in host-route Functions and
  the probe builds with parity.
- **AC-1.** The objective, on the exact candidate.
- **AC-2 (tripwire T-b; Architect `evt_7xzyk8pnt78b0`).** The converted
  BinderField arm prints, under an env gate (not `cfg(test)`): the checked
  `(origin: StaticOriginId, field)` pair, the physical Function, and the r5
  entry instruction decoded from finished CLIF. A call-free application in
  the Function holding that pair's sealed header is a stop. Each converted
  pair needs at least one application, otherwise "unmeasured". An
  undecodable r5 is a stop.
- **AC-3 (A+C GAP-2).** The same census partitions the call-free
  floor-Vis appliers `compose_continuation_locally`, dispatch_fusion and
  `resume_active_continuation` by activation.
- **AC-4.** Reverting the arm change brings back the eight seals and
  NONTAIL's AC-5 pin; restore byte-identically. Full CI green on the
  exact candidate.

## Stop conditions

- A new owner kind, unit kind or emitted unit for a carried key.
- A seal lowered in a Function other than the host's (no live control
  stack), a seal that needs 1883/970 or 1216 host-carried, or 1704 or 791
  absent from `host_carried_recursors` on main: return the AC-0b table
  for a ruling.
- A change to either durable plan or template byte format, including a
  driver application that needs a `CheckedComputationalIHCallTemplateV1`.
- A row passes only by jumping to the loop, a closure carrier, or an
  invocation-local record stored into the aggregate.

## Residual (Architect `evt_1kgmbe0pbtbrx`)

Landed `bd4255897`. Converted BinderField pairs are dynamically
unmeasured. No public-surface producer was found: the px10 and pipe rows
plus the fs-write differential execute 0 pushes, the runtime-chosen body
P1 is refused natively, and the recursive body P2 builds without
converted pairs. This is "not found", not "unreachable": the edge's
source is the `Ok resource` arm of `private_with_buffer_after_allocate`
(`ITree::Vis` field 1), which is not proved dead. Receipts:
`/workspaces/ken/tmp/language-bc-reach.h0b1G0/{d0,producer}/`.
