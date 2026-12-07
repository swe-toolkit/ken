---
id: RT-NATIVE-CLOSED-PRODUCER-STATIC-UNSELECTED
title: "Behind R3, the buffered copy P-copy and the px10 pending-overlap fixture leave a detached-result edge whose producer construct sits in an eliminator case that static lowering never selects, but no record of that selection reaches the seat before it reads its residual. Record each statically applied eliminator's selected cases in its owner before the seat runs, so the edge settles StaticallyUnselected and P-copy runs with exec = run"
status: closed
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-PENDING-CALL-PRODUCER-ALTERNATIVE-SET]
blocks: []
github: null
origin: "Architect AC-0 evt_36gne7zbdh7mp section 4; recut on AC-0 evt_f5z6qkqbmd22 section 5 (the certificate-keyed disposition misses the edge and is unsound at a shared dispatch with backedges). Steward-filed per COORDINATION section 2."
---

# A never-selected eliminator case is recorded before the seat reads

Parked: the fifth AC-0 (`evt_55b41zt0jsctt`) measured both edges live.
The objective moved to RT-NATIVE-RECURSOR-REENTRY-CASE-REACHABILITY.

## Objective

`P-copy` native-builds and runs with the interpreter's observations.

## Settled inputs (main `22bbf8683`; AC-0s `evt_36gne7zbdh7mp`, `evt_f5z6qkqbmd22`)

- **The edge.** With R3 deferring to the issued set (NotApplicable),
  P-copy refuses N0003 `ContinuationSpecialization` at the
  detached-result seat on edge result 2263, construct 1690; the px10
  fixture on result 1033, construct 965.
- **The fact.** On px10, 965 is case 0 of ComputationalMatch 791. 791 is
  not a carried dispatch: it is applied as an eliminator frame to the
  specialized leaves of producer 970 (`lower_computational_match_expr`),
  and each leaf selects its case statically, so case 0 is never lowered.
  The seat's filter `statically_unselected_calls` is filled only at a
  predeclared function's closeout (`record_locally_unselected_calls`), not
  before a Specialization owner's seat reads its residual.
- **Ruled out by measurement.** Keying the disposition on the closed
  producer certificate: it never reaches 791, and on P-copy it eliminates
  a case of a dispatch block that recursion re-enters (782, three
  backedges), breaking the join partition.
- **The disposition.** `StaticallyUnselected` exists for a producer
  construct in a subtree lowering statically excludes in its emission
  owner: the call is never emitted and is not an obligation.
- **Also ruled out.** Admission, set resolution, carried acceptance and
  transport (`evt_42jk2aq5vkkhv`, `evt_6ft8mdbdkb8xw`, `evt_36gne7zbdh7mp`).
- **Separate wall.** px11_option_readback under NotApplicable hits the
  ICE `brackets.rs:350`; it must stay a typed refusal.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Recording, in the owner, which cases a statically applied eliminator
frame selects, and the detached-result seat dropping an edge whose
construct lies only in never-selected cases, settled through the existing
MatchCloseout witness. A dynamic arrival (backedge or carried dispatch)
counts as selected. R3's deferral to the issued set where that empties the
residual. Rows. No kernel, surface or spec change.

## Acceptance

- **AC-0 (D0, Architect).** Measure whether the static eliminator path
  records selections and the seat-versus-closeout order in a
  Specialization owner; implement the recording in scratch and re-run the
  px10 fixture, P-copy and px11_option_readback. Rule soundness (a
  backedge or carried arrival is never dropped), the minimal change, R3,
  and the shapes that keep refusing.
- **AC-1.** P-copy and the px10 fixture run native with interpreter
  parity; px11_option_readback stays a typed refusal, never the ICE. A
  mutation reverting the recording restores the seat's N0003; restore
  it byte-identically. Artifacts of programs that build on base are
  unchanged.
- **AC-2.** The R3 rows that now build are converted to run rows; the
  rest still refuse. Touched package targets pass by name and Full CI is
  green on the exact candidate.

## Stop conditions

- Interpreter parity fails on px10 or P-copy.
- The change needs a transport, value representation or escape
  certificate change, or drops a case a dynamic arrival can reach.
- AC-0 measures P-copy stopping at a further producer.
- This is the fifth direction against the same edge. If its AC-0 stops,
  the WP parks and the Steward treats the edge as a restructuring
  question, not a sixth narrow cut.
