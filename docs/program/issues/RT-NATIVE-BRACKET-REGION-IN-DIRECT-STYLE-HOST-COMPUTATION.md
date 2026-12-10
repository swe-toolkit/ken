---
id: RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION
title: "A native build combining console output, a directory walk and a buffered file copy (P-slice) is refused: its left-nested binds hold all four bracket regions inside one host-match scrutinee, so the direct-style reroute either cannot fire (N0001 UnsupportedRouteEdge) or turns each release into a performed Effect the planner refuses (E0079). Let a direct-style host computation consume a bracket region on its data route so the program builds and runs with exec = run"
status: draft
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

**AC-0 (Architect, before code):** rule the direction. Candidate, not
ruled: the direct-style route stops at a bracket-region boundary, the
region keeps its data route, and the direct-style computation consumes it
through the existing host-computational-match consumer.

Excluded by design: performing a finalizer inline, and any planner
recognizer change that admits a static release Effect.

## Acceptance

- **AC-1.** P-slice runs native with the interpreter's observations on
  both the read-ok and read-err arms, plus a minimal row. Landed P-copy
  and g1_ctl_read stay green. A mutation reverting the repair returns
  the prior refusal; restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

Stop if the repair needs a runtime representation change, a durable
closure lane across a Vis suspension, or a release performed outside its
region's ownership.
