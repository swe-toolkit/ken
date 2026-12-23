---
id: RT-NATIVE-NODES-DOUBLE-PER-CONNECTION
title: "Each connection that native line_service accepts doubles the invocation nodes it needs, so it stops at the seventh. Find what doubles and make the cost per connection bounded"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-STAGED-RESULT-NON-STAGED-WORKER-REALIZATION, RT-NATIVE-STRICT-FAULT-ORDER]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "runtime-implementer evt_yn6dghge6ec4, measured on the STAGED-RESULT WIP ba2d92b00; Steward scope decision evt_362bckrxzycqq. L1: a native service must outlive a handful of clients, and no practical profile gets past a doubling. Steward-framed 2026-12-22."
---

# Nodes per connection

## Objective

Accepting the next connection costs native `line_service` no more invocation
nodes than accepting the last one did, up to a constant.

## Fixed inputs (WIP `ba2d92b00`, 65,536-node profile)

- One short request on each of several connections in turn: the service
  answers 6, then exits 1 with the invocation nodes used up. The interpreter
  serves the same conversation.
- Multiplying every profile limit by 1, 2, 4, 8 and 16 gives 6, 7, 8, 9 and 10
  connections, so the need about doubles each time. It is the same when each
  client leaves before the next one connects.
- A further request on one connection costs about 1,700 nodes each time and
  does not double.
- The object file is identical with and without the STAGED-RESULT change, so
  that change is not the cause.
- **From the source, not measured.** `run_actions` runs the rest of the
  service inside the body of `with_socket_accept`, so each connection adds one
  open bracket. A closed connection leaves the live list and its bracket stays
  open. What is copied at each level is not known.

Evidence and drivers: `/workspaces/ken/tmp/staged-worker-realization/`
(`relink/`, `trigger.py`, `trig2.py`).

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

**AC-0 is ruled (`evt_p9hn4jr6stae`).** Native preparation copied a recursive
call into every use of a parameter; bind it instead, in `StrictHead`, which
`RT-NATIVE-STRICT-FAULT-ORDER` brings. The stack that stops an 8 MiB service
belongs to `RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK`.

## Order of work

1. Reduce it to a program with no sockets, if one shows the same growth. Count
   nodes per level, and name the constructor and the emitter site that
   allocate the growing part.
2. **AC-0 (Architect).** The repair, from that trace. It also says whether
   `RT-NATIVE-PER-ITERATION-NODE-RELEASE` would have removed this growth, and
   changes that frame if so.
3. The ring builds the ruled repair.

## Acceptance

- **AC-1.** The reduced program equals the interpreter at a depth whose
  doubled need is at least 16 times the profile. On the base it exits 1.
- **AC-2.** Node counts at three depths grow by a constant step. The handoff
  states them for the base and the candidate.
- **AC-3.** Native `line_service` answers 12 connections in turn on the
  default profile, or the handoff names the different limit that stops it,
  with its count.
- **AC-4.** Reverting the repair alone reddens AC-1. CI is green.

## Stop

Hand back if the source program must change, or if the repair needs a kernel
change, a surface change or a new trusted primitive.

Checks: 8 fired: a larger profile also serves more connections, so AC-1 fixes
the profile and AC-2 asks for the step. 6 fired: measured on `line_service`
only; `supervisor` does not build yet. 2 fired: the tail-call and node-release
frames were read, and neither covers growth that doubles.
