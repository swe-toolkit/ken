---
id: RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION
title: "A native build combining console output, a directory walk and a buffered file copy (P-slice) is refused: its left-nested binds hold all four bracket regions inside one host-match scrutinee, so the direct-style reroute either cannot fire (N0001 UnsupportedRouteEdge) or turns each release into a performed Effect the planner refuses (E0079). Let a direct-style host computation consume a bracket region on its data route so the program builds and runs with exec = run"
status: merged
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

**D0' ruled (Architect `evt_5g3vdtgkk4ebk`), narrowed by outcome (b)
of `evt_1aa1k8kk2ee7z`: correction 1 is the erasure split gate alone.**
Fast-forward to main `533c23c59`. The static_transition :941 replacement
is dropped: a full-file revert to `533c23c59` kept minimal at native
parity, so no row reaches it, and an unexercised planner change does not
ship. The candidate's `static_transition.rs` equals `533c23c59`; the base
:953 refusal stays as the fail-closed backstop. The commit is the
authority. The ClosureUnit K form (`evt_2s4sj9rgsg95y`) is withdrawn: no
per-region form dispatch and no `invoke_specialized_closure` arm. Region
mode separates the five measured regions, both modes lower on the tip, and
the ClosureUnit population at in-place invokers is 0. The two old walls
are absent on the tip; their refusals stay as the fail-closed backstop.

Excluded by design: performing a finalizer inline, and any planner
recognizer change that admits a static release Effect.

## Acceptance

- **AC-1.** The minimal row runs native with the interpreter's
  observations (CI positive, about 65 s). P-slice does the same on both
  the read-ok and read-err arms as a CI row with a stated 1800 s liveness
  deadline, not a performance claim (Steward `evt_7bppe44atfncq`); the
  360 s watchdog stays for every other row. Landed P-copy, g1_ctl_read,
  the AC-3 rows and the reroute test stay green on the exact tip. At
  exact-tip QA (Architect `evt_1aa1k8kk2ee7z`): M1, reverting to
  whole-subtree O4', returns P-slice to N0001. M2, gating on any
  Finalizer, returns P-slice to N0001; M2b, a gate that never fires,
  returns it to N0003 with no artifact (QA records the exact message and
  site). Restore each byte-identically. No M3: static_transition is
  unchanged.
- **AC-1a.** Known-limitation row `seq_tagged.ken` (Adversary F1 on
  `2d4e70577`, re-authored from `evt_2qacktqpy1wfk`): native build gives
  N0003 BoundaryClosureEnvironment with no artifact; the interpreter
  prints `ok|after|ok|after`, rc 0. Header: MEASURED fail-closed refusal;
  GAP valid program native does not lower. It flips to positive parity
  when a later node lowers it.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Hard stops

§1a count 2 (next research hold at 3; Architect `evt_2s4sj9rgsg95y`).
Symptom inventory (one defect; shared predicate is the K's planned form):

1. planner :941 invariant read `bracket_rows` empty as unresolved —
   keyed on row-population emptiness, not on the region's context key
   (`evt_32q5n4gkr1ys7`).
2. the outcome-merge K, realized as a lexical ClosureBody unit, reached
   invokers that lower it in place (recursor mod.rs:14299 with boundary
   env; lexical-K settlement core.rs:3833 against the census) — keyed on
   the K's planned form.

Residual (Architect `evt_5g3vdtgkk4ebk` point 5): the `seq_tagged`
shape shares inventory entry 2's predicate, an in-place recursor
invocation of a lexical ClosureBody carrying a boundary env, reached
outside any bracket region. Out of scope here; no §6 exit dependency is
shown, so no node.

## Stop conditions

Stop if the repair needs a runtime representation change, a durable
closure lane across a Vis suspension, or a release performed outside its
region's ownership.
