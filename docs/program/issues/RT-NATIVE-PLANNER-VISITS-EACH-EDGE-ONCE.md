---
id: RT-NATIVE-PLANNER-VISITS-EACH-EDGE-ONCE
title: "A native build of a large program spends a third of its time in two searches that start again from the beginning"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: []
blocks: [APP-KV-SERVICE-RUNS-NATIVELY]
github: null
origin: "foundation-implementer 2026-12-30, evt_3gg3dvm82792a section 3, AC-0 of APP-KV-SERVICE-RUNS-NATIVELY. Steward-framed the same day. L3."
---

# Two searches of the planner

## Objective

A native build of `examples/kv_service` takes about 180 s less processor time, and
every program gets the same object as before.

## Fixed inputs (base `91d11e502`; 535 s of processor time for the service)

- **About 135 s: which edges are reachable.** `StaticTransitionPlan::validate` goes
  over all edges again until a round adds nothing. Following each edge once gives the
  same set.
- **About 45 s: `checked_ih_escape_subtree_contains`**
  (`planning/static_transition/aggregates.rs`) walks the same body again for each
  pair of units.
- **Both numbers cover two plannings.** `RT-NATIVE-MOST-PROGRAMS-ARE-LOWERED-TWICE`
  takes one of them away, and half of this gain with it.
- **Read from a profile,** `bp/svc.3613` in `/workspaces/ken/tmp/fi-kvn-ev/`. The
  prototype is `proto2.patch`; its time is not measured yet.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The service builds with less processor time, and the handoff gives both
  numbers for both searches, with the two switched one at a time.
- **AC-2.** The objects of the known programs are the same, octet for octet, and
  every refusal keeps its text.
- **AC-3.** A row for each search counts its steps on a made-up plan of size n and
  2n: twice the size takes at most three times the steps. The old search turns it
  red.
- **AC-4.** CI is green.

## Stop

- One of the two gains less than 5 s of processor time on the service: leave it out.

Checks: 6 fired: the shares come from one profile of one program. 3 fired:
`RT-NATIVE-TAIL-CALL-MATCH-REPEATED-SCAN` is about three other searches.
