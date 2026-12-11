---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC
title: "Slice BC of the carried-loop IH transport: give the class-B keys (1935, 1022, 1216) and class-C keys (1883, 970) carried units under the CarriedRecursor owner, so the px10 argv_pipe BinderField seats store the carried IH through the checked-IH functional representation and the rows native-build with exec = run"
status: ready
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT]
blocks: []
github: null
origin: "Split from LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT by Architect AC-0b ruling evt_18r0xfexzb9b6. Carries the former frame's native-run AC, NONTAIL's former AC-5 (tripwire T-b) and A+C GAP-2. Steward-filed per COORDINATION section 2."
---

# Carried-loop IH transport, slice BC

## Objective

At the BinderField seats (1714,1)/(1720,1) and (791,1)/(797,1), the
carried IH is stored into the host-effect `Vis` aggregate through the
existing checked-IH functional representation, and the px10 rows that
reach a seal native-build and run with exec = run.

## Settled inputs (anchors perishable)

- **Slice A** supplies the owner kind
  `CarriedRecursor(CarriedRecursorUnitId)` keyed on (origin, frame), the
  additive census issuance, the unit-sum transport fields, and the
  refusal `CaseScopeEmittedByOtherSpecialization` that B and C keys
  return after it.
- **Class B (1935 S10, 1022 S11, 1216 S11).** The class-A edge family,
  plus a second specialization (S0 or S1) holding a recursive carrier
  writer edge and a recursive residual disposition in case scope, plus
  generated-entry access admission under S12/S13. 1216 instead has S1
  transport plus static response and S2 relay drive/route.
- **Class C (1883 S12, 970 S13).** Case scope is emitted by 12
  specializations; for 1883, S1..S11 each hold a `CheckedIhForce` writer
  edge at origin 1889, child 1887, each with its own seat, record,
  context and label. The recursive position is specialized once per
  calling context.
- **Rejected** (as slice A): an invocation-local record, a closure
  carrier, a host in the unit identity, a `PredeclaredFunctionId`.

## Acceptance

- **AC-0 (read-only on NONTAIL `e82457262`; may run before slice A
  lands).** For 1883 and 970, diff the S_i case-scope emissions: are
  they identical in code shape, differing only in seat, record, context
  and label? For class B, enumerate what the S0/S1 carrier-writer
  specialization emits beyond the force edge. The Architect rules
  whether the per-context copies collapse into one carried recursive
  call with context carried as data, and sizes this slice. No code
  before the ruling.
- **AC-1.** At G-argv `u3:76` and live alternate `u3:74`, none of the
  eight seals records `CarriedLoopBinderFieldSealed`, and both rows
  native-build and match `ken run` in stdout, stderr and status.
- **AC-2 (tripwire T-b; Architect `evt_7xzyk8pnt78b0`).** Every match
  arm under `crates/ken-runtime/src/cranelift_backend/lowering/` that
  applies the transported IH prints, under an env gate (not
  `cfg(test)`): the checked `(origin: StaticOriginId, field)` pair, the
  physical Function, and the r5 entry instruction decoded from finished
  CLIF. The receipt lists every consuming arm. A call-free application
  in the Function holding that pair's sealed header is a stop. Each
  converted pair needs at least one application, otherwise "unmeasured".
  An undecodable r5 is a stop.
- **AC-3 (A+C GAP-2).** The same census partitions the call-free
  floor-Vis appliers `compose_continuation_locally`, dispatch_fusion and
  `resume_active_continuation` by activation.
- **AC-4.** Reverting the transport brings back the eight seals and
  NONTAIL's AC-5 pin; restore byte-identically. Full CI green on the
  exact candidate.

## Stop conditions

- A change to either durable plan or template byte format, including a
  driver application that needs a `CheckedComputationalIHCallTemplateV1`.
- A `PredeclaredFunctionId` for a specialization-owned body, or a host
  or calling context in the unit identity.
- A row passes only by jumping to the loop, a closure carrier, or an
  invocation-local record stored into the aggregate.
