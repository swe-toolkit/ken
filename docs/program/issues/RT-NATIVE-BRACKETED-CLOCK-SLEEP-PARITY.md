---
id: RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY
title: "Pin probe c1 (a clock sleep inside a counter bracket) as a durable native/interpreter parity row, tied by a single-mechanism revert to the N0003 seat refusal it used to hit"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: [RT-NATIVE-EVENT-COUNTER-TIMER-PARITY]
blocks: []
github: null
origin: "Architect ruling evt_74ny2k3qyw34v; Steward recut evt_5tffrbbwg81rm item 2, narrowed to c1. Recut test-only after Architect D0 premise return evt_3489zn52vm19m: c1 already passes native on main 7d738e3c0. Steward-filed per COORDINATION section 2."
---

# Pin c1 as a paired row and tie it to its mechanism

## Objective

The c1 probe (a `ClockSleepUntil` inside a counter bracket) stays native
with the same stdout, stderr and status as `ken run`, guarded by a durable
row whose failure mode is the old N0003 seat refusal.

## Settled inputs (Architect D0 return `evt_3489zn52vm19m`)

- **c1 already passes on main.** Measured on `7d738e3c0` (1/1, two runs),
  `1fb134288` and `7d345c485` (EC C r1 as landed). At `4f291a818` the same
  harness gives N0003 at the detached-result seat: "a projected causal call
  reached the detached-result seat with a unit result that is not a
  specialized constructor".
- **Fixture.** `4f291a818:crates/ken-cli/tests/fixtures/px12_clock_sleep_in_counter_bracket.ken`,
  copied byte-for-byte. Main has no copy.
- **Discharging mechanism unnamed.** Read-only candidates: the checked-IH /
  KCallPlacement transport (core.rs ~13468); `handler_resumption_at_vis`
  with `PlannedResumptionExecution::Transfer` (resumptions.rs:196); relay
  drive pairs (responses/relay_settlement.rs:262).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Test-only: the fixture and one row in
`crates/ken-cli/tests/px12_readiness_wait.rs`. No production change.

## Acceptance

- **AC-1.** Row `clock_sleep_inside_counter_bracket_matches_both_lanes`
  (body and MEASURED/CLAIMED/GAP comment as in `evt_3489zn52vm19m`) calls
  `assert_native_parity` on the fixture and passes.
- **AC-2 (scratch mutation).** On main, name the one mechanism that carries
  S990/S963 for c1 past the seat. Its single revert turns c1 red with N0003
  at the seat message above; restore it byte-identically. The cross-commit
  observation (red at `4f291a818`, green on main) does not substitute.
- **AC-3.** The touched package target passes by name, and Full CI is green
  on the exact candidate.

## Stop conditions

- No single-mechanism revert yields that N0003: stop and report to the
  Architect.
- Any production change appears necessary: return to the Architect.
