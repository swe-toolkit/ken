---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT
title: "A carried-loop IH stored into a host-effect constructor field (the BinderField seats (1714,1)/(1720,1) and (791,1)/(797,1) on px10 argv_pipe) still seals to trap 77, because the checked-IH environment transport only issues for continuation units and carried-loop eliminators are not continuation units. Declare a unit for a specialization-owned carried eliminator under its own owner kind, and reuse the checked-IH functional representation with that unit as its static target"
status: ready
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NONTAIL-IH-RETURNING-CALL]
blocks: []
github: null
origin: "Architect ruling evt_4e8h4fqhhetgv on the NONTAIL AC-5 transport stop (branch b, split), accepted by the Steward evt_2n9cq2bw4j56n. Carries NONTAIL's former AC-5 (tripwire T-b) and A+C GAP-2. Steward-filed per COORDINATION section 2."
---

# Carried-loop IH stored into a constructor field

## Objective

At the BinderField seats, the carried IH value is stored into the
host-effect `Vis` aggregate through the existing checked-IH functional
representation, and the px10 rows that reach a seal native-build and
run with exec = run. No trap 77 seal remains for those seats.

## Settled inputs (NONTAIL base `c868d2192`; anchors perishable)

- **Why the seal is there.** The value's first arrival is a store, not
  an application: it reaches `transfer_constructor_operands` and is
  refused by `ObjectEmission/checked_process_object` (rc101, measured by
  the Language sentinel). The `Vis` at fields (1720,1) and (797,1)
  crosses the process boundary, so the stored IH outlives the invocation
  that made it.
- **The representation exists.** RT-CHECKED-IH-FUNCTIONAL-REPRESENTATION
  (merged) stores an escaping functional IH into a constructor field via
  a planner-issued `SynthesizedAggregateRole::CheckedIhCapturedEnvironment`
  record, `CheckedIhEnvironmentTransport` and a static K-call target. Do
  not build a second representation; the `boundary.rs:1258` closure arm
  forbids a closure carrier here.
- **Why it does not issue today.** `build_checked_ih_environment_transports`
  (c868 `aggregates.rs:6824-7041`) issues only for
  `plan.continuation_units()` with a `checked_ih_coordinate_run` and a
  `KCallPlacement::Transported` destination. The 1714 and 791
  eliminators are carried-loop eliminators, outside that population.
- **Both px10 keys have no unit (Architect AC-0 `evt_4r3ss2ym22sr0`,
  NONTAIL `e82457262`).** `CarriedRecursorKey{origin: 1704 | 791}` are
  ineligible (`EmissionOwnerNotPredeclared`): their case bodies emit under
  `Specialization(13)` and `Specialization(12)` (eligibility ruling
  `evt_2kkk91e06fzfx`; `px10_plan_census_tests.rs:248`).
- **Rejected:** an invocation-local record stored into the aggregate.
  It escapes the invocation, and the transport rejects it with
  `source_record.meet > parent_record.meet`.
- Related contract input: SPEC-45-CLOSURE-IN-CONSTRUCTOR-EXCEPTION
  (ready, Spec enclave): a function value in a constructor field.

## Acceptance

- **AC-0 (answered, Architect `evt_4r3ss2ym22sr0`).** Bytes: no change
  needed; the plane's records are planner-internal and the stored IH
  needs no `CheckedComputationalIHCallTemplateV1`. Enabler: absent, so
  deliverable 0 declares a unit for a specialization-owned carried
  eliminator under its own owner kind, keyed by (key, enclosing
  specialization), with every owner-keyed fact for its subtree issued
  under that owner; the plane generalizes from continuation
  specializations to a unit sum; the descriptor keeps the lexical
  environment's per-binding source authority, not its length (design
  items 3a-3c).
- **AC-0b (D0 part 2, before code).** On `e82457262`, for the G-argv and
  live rows, the implementer lists each `ineligible_carried_recursors`
  entry with reason and owner, and per key every owner-keyed fact issued
  for an origin in its subtree under `Specialization(s)`, by family. The
  Architect rules the owner-kind design on it. A family outside the five
  in `evt_2kkk91e06fzfx`, or more than the two keys, grows the size.
- **AC-1.** At G-argv `u3:76` and live alternate `u3:74`, none of the
  eight seals records `CarriedLoopBinderFieldSealed`, and both rows
  native-build and match `ken run` in stdout, stderr and status.
- **AC-2 (tripwire T-b, carried from NONTAIL's former AC-5; Architect
  `evt_7xzyk8pnt78b0`).** Every match arm under
  `crates/ken-runtime/src/cranelift_backend/lowering/` that applies the
  transported IH prints, under an env gate (not `cfg(test)`): the
  checked `(origin: StaticOriginId, field)` pair, the physical Function,
  and the r5 entry instruction decoded from finished CLIF. Rust
  exhaustiveness over the carrier is the fan-in, and the receipt lists
  every consuming arm. A call-free application in the Function holding
  that pair's sealed header is a stop. Each converted pair needs at least
  one application, otherwise it is "unmeasured". An undecodable r5 is a
  stop.
- **AC-3 (A+C GAP-2).** The same census partitions the call-free
  floor-Vis appliers `compose_continuation_locally`, dispatch_fusion and
  `resume_active_continuation` by activation.
- **AC-4.** Reverting the transport brings back the eight seals and
  NONTAIL's AC-5 pin. Restore byte-identically. Full CI green on the
  exact candidate.

## Stop conditions

- A change to either durable plan or template byte format, including a
  driver application that needs a `CheckedComputationalIHCallTemplateV1`.
- Issuing needs a `PredeclaredFunctionId` for a specialization-owned
  body (`continuations.rs:93`).
- A row passes only by jumping to the loop, a closure carrier, or an
  invocation-local record stored into the aggregate.
