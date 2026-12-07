---
id: RT-NATIVE-BRACKETED-CLOCK-SLEEP-PARITY
title: "A clock sleep inside a counter bracket (probe c1) still refuses N0003 natively: the carried resume of a planned Vis K whose result path crosses a planned CarrierWord join has no route. Design and build that carried resume so c1 runs native with interpreter parity"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-EVENT-COUNTER-TIMER-PARITY]
blocks: []
github: null
origin: "Architect ruling evt_74ny2k3qyw34v (missing capability, not a fourth edit on EVENT-COUNTER); Steward recut evt_5tffrbbwg81rm item 2, narrowed to c1. Steward-filed per COORDINATION section 2."
---

# Carried resume across a planned CarrierWord join

## Objective

The c1 probe (a `ClockSleepUntil` inside a counter bracket) native-builds
and runs with the same stdout, stderr and status as `ken run`.

## Settled inputs (EVENT-COUNTER increment C; anchors re-checked at release)

- **The refused path.** B2's exact path `[(S990,0),(S790,1)]`. The
  predicate is keyed on planned join tokens, so a ComputationalMatch
  counts, not only an ordinary Match or If.
- **Prefusion groups.** B4 measured three Single-over-CarrierWord
  prefusion groups, with one refusal observed.
- **Nearest existing drive.** The S986 relay membership.
- **What C already carries.** The carried ClockSleepUntil deadline
  reader, the bare Sleep matcher and the AC-0a owner-planted endpoint.
  The periodic timer row passes without this WP.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The carried resume route for this shape, with c1 restored as a paired
row (its fixture was dropped from increment C). No timer or clock
behavior change.

## Acceptance

- **AC-0 (D0, Architect, before code).** Design the carried resume of a
  planned Vis K across a planned CarrierWord join, from the inputs above.
  Name the edit set and the mutation.
- **AC-1.** c1 as a paired row, exec = run with identical stdout, stderr
  and status. Reverting the route returns c1 to N0003; restore it
  byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The route needs a kernel, surface or new operation change, or a new
  runtime value representation. Return to the Architect.
