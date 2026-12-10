---
id: RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION
title: "A native build combining console output, a directory walk and a buffered file copy (P-slice) is refused: its left-nested binds hold all four bracket regions inside one host-match scrutinee, so the direct-style reroute either cannot fire (N0001 UnsupportedRouteEdge) or turns each release into a performed Effect the planner refuses (E0079). Let a direct-style host computation consume a bracket region on its data route so the program builds and runs with exec = run"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-PENDING-CALL-ROUTE-EDGE]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Split from RT-NATIVE-PENDING-CALL-ROUTE-EDGE by Architect ruling evt_2tp85h5tcn9p4 on the O4 stop (implementer evt_16qefxxk1j4eh); Steward recut evt_4yj555qgz25p5."
---

# A bracket region inside a direct-style host computation

## Objective

P-slice (landed `P-copy.ken` with run = console steps, then the
directory walk of `src`, mkdir `dst`, the buffered handle copy, and say
done) native-builds and runs with the interpreter's observations.

## Settled inputs (main `47b20bd70`; anchors perishable)

- **Population.** P-slice's 14 bare IHs under scrutinee prefix
  `[1,1,0,3,3,0]`, with all four bracket regions (directory, buffer,
  open, write) inside that one scrutinee (implementer
  `evt_16qefxxk1j4eh`; evidence `/workspaces/ken/tmp/
  rt-pending-call-route-edge/`).
- **Why the reroute alone fails.** Under the left-nested reroute a whole
  region lowers direct-style and its release Vis reaches the static
  Effect route (`consume_bracket_constructor`, erasure.rs :5215). The
  planner's region recognizer (brackets.rs ~711-721) admits a Finalizer
  only as `CheckedBracketFinalizer { body: Construct }` under InL/Vis.
- **After PENDING-CALL lands**, its O4' gate leaves P-slice at N0001
  `selected_pending_calls.rs:1117`. That is this node's fixed input.

## Deliverable

**AC-0 ruled (Architect `evt_2c5h552tttzfj`, thr_3sbtp0ycdmk1d).** The
direct-style route stops only at a level that would split a region: a bind
whose scrutinee holds a region's Finalizer but not its Acquire. That
scrutinee keeps the data route through the existing host-computational-match
consumer. An Acquire in direct-style position takes the existing static
route. Once PENDING-CALL lands, `scrutinee_splits_region` replaces its
whole-subtree O4' gate. It is keyed on a `bracket_acquire_of` map built once
in `with_bracket_regions`, on checked identity only. The ruling post holds
the signatures, the level map (A and B reroute; C and C2 are gated off) and
the D0 measurements with their two stops. A synthetic identity bind at a
tail is rejected, and choosing it is a stop. A release hanging directly on
a Vis-continuation chain refuses at E0079; that is fail-closed and stays
out of this node.

Excluded by design: performing a finalizer inline, and any planner
recognizer change that admits a static release Effect.

## Acceptance

- **AC-1.** P-slice runs native with the interpreter's observations on
  both the read-ok and read-err arms, plus a minimal row. Landed P-copy
  and g1_ctl_read stay green. D0 (four items, one binary) precedes
  AC-1. M1, reverting to whole-subtree O4', returns P-slice to N0001.
  M2, dropping the "Acquire not in scrutinee" clause, returns it to
  E0079. Restore each byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

Stop if the repair needs a runtime representation change, a durable
closure lane across a Vis suspension, or a release performed outside its
region's ownership.
