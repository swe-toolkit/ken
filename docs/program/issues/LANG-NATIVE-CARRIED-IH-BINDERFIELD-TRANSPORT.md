---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT
title: "A carried-loop IH stored into a host-effect constructor field (the BinderField seats (1714,1)/(1720,1) and (791,1)/(797,1) on px10 argv_pipe) still seals to trap 77, because the checked-IH environment transport only issues for continuation units and carried-loop eliminators are not continuation units. Reuse the checked-IH functional representation, with the NONTAIL carried recursor unit as its static target"
status: ready
owner: language
size: M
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
- **Rejected:** an invocation-local record stored into the aggregate.
  It escapes the invocation, and the transport rejects it with
  `source_record.meet > parent_record.meet`.
- Related contract input: SPEC-45-CLOSURE-IN-CONSTRUCTOR-EXCEPTION
  (ready, Spec enclave): a function value in a constructor field.

## Acceptance

- **AC-0 (D0, Architect, before code).** Can the continuation-unit plane
  (`checked_ih_coordinate_run`, K-call placement,
  `CheckedIhCapturedEnvironment`) issue for a declared carried recursor
  unit without changing the `OrientedSubcontinuationPlanV1` or
  `CheckedComputationalIHCallTemplateV1` bytes? Changing either is a
  durable-format stop.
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

- AC-0 needs a change to either durable plan or template byte format.
- A row passes only by jumping to the loop, or by an invocation-local
  record stored into the aggregate.
