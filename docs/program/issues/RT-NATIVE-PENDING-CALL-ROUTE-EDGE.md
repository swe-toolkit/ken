---
id: RT-NATIVE-PENDING-CALL-ROUTE-EDGE
title: "A native build of a read_bytes inside host_bind followed by a match is refused with N0001 'refused pending call: UnsupportedRouteEdge': a left-nested bind lowers its inner bind as data, leaving a bare IH on the ordinary route. Reroute left-nested bind with no bracket region in its scrutinee through direct-style erasure so the program builds and runs with exec = run"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR, RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION]
github: null
origin: "Architect LINUX-ABI-EXIT-TREE-MIRROR AC-0 (evt_6jstdypc502y1) section 8, N3. Steward-filed per COORDINATION section 2. Recut 2026-12-10 (Steward evt_6fzzgcen3kzvx) after Architect AC-0 STOP on planner admission (evt_3p7rpnyd2dyq9); reroute ruled evt_4yszxag0bts61. Recut 2 2026-12-10 (Steward evt_4yj555qgz25p5) after the O4 stop (evt_16qefxxk1j4eh): Architect split evt_2tp85h5tcn9p4 keeps g1 here and moves P-slice to RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION."
---

# Left-nested bind takes the direct-style erasure route

## Objective

`g1_ctl_read` native-builds and runs with the interpreter's observations.
P-slice is off this objective (Architect `evt_2tp85h5tcn9p4`); its bracket
regions sit inside the rerouted scrutinee and belong to
RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION.

## Settled inputs (erasure.rs identical on main `da391981b`)

- **Planner admission is closed.** The refusal is
  `selected_pending_calls.rs:1117` (`marked_pending_read` false for an
  arity-0 OrdinaryApplication). Admitting it there would need a durable
  closure lane across a Vis suspension (Architect `evt_3p7rpnyd2dyq9`).
  Do not change the planner, admission or `RuntimeExpr`.
- **The population** (Architect `evt_4yszxag0bts61`, instrumented). Every
  refused occurrence is a bare IH in the scrutinee of a host
  computational match: left-nested `bind (bind m k) f` whose inner bind
  lowers as data. g1 has 1, P-slice 14, all under scrutinee prefix
  `[1,1,0,3,3,0]`; both erasure passes agree on the template ids.
- **The reroute.** Extend the `performed_bind_call` shape to a scrutinee
  that is itself a computational match: retire the outer match, lower the
  scrutinee through `lower_checked_host_computation`, and bind the Ret
  payload with `RuntimeExpr::Let`. The inner Vis branches then take the
  CheckedHostVisContinuation route that `marked_pending_read` already
  admits. Prototype, which passes g1:
  `/workspaces/ken/tmp/architect-recut/reroute-prototype.diff`.
- **Reproducers.** `/workspaces/ken/tmp/architect-nested-ac0/
  g1_ctl_read.ken`, and P-slice as re-derived by the Architect (the
  original path is gone).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Obligations (Architect `evt_4yszxag0bts61`)

- **O1, exact re-emission only.** The outer Vis method must be exactly
  `λop. λcont. λih. Vis .. op ih`. Anything else falls through unchanged
  and stays fail-closed.
- **O2, same decision in both passes.** Key on checked shape plus `spine`
  only, never `performed_members`. Retire the outer match before lowering
  the scrutinee, so the per-owner match ordinal sequence is unchanged.
- **O3, erasure only.** No change to `selected_pending_calls.rs`,
  admission or `RuntimeExpr`.
- **O4', bracket boundary (Architect `evt_2tp85h5tcn9p4`).** The reroute
  does not fire when the scrutinee subtree contains any registered bracket
  Acquire or Finalizer node. Key it on an immutable
  `BTreeSet<(StableSymbol, u32)>` of `(owner, checked Constructor node
  id)` built from the region set passed to `with_bracket_regions`
  (erasure.rs:2841), walked before the outer match is retired. Never key
  it on constructor spelling or on `pending_brackets`. A gated-off
  scrutinee falls through to today's data route. Performing a finalizer
  inline is rejected: it loses region ownership of release on abnormal
  exit.

Excluded by design: `declare_inject_l` and `declare_inject_r`
(`state.rs:316`, `:406`) re-emit `InL`/`InR`, not the bound op, so O1
leaves them on their current fail-closed route.

## Acceptance

- **D0 (before the rest, one binary).** (1) g1 builds native and matches
  the interpreter on both arms; this is claimed, not measured. (2) Landed
  P-copy is rc 0; report how many of the 11 prototype firings remain.
  (3) P-slice is back at N0001 `selected_pending_calls.rs:1117`, not
  E0079. (4) Both erasure passes make the same gate decision (O2
  template-id comparison).
- **AC-1.** g1_ctl_read runs native with the interpreter's observations
  on both the read-ok and read-err arms, plus a minimal row for the
  reroute. A mutation reverting the reroute returns N0001 at
  `selected_pending_calls.rs:1117`. The P-copy row
  `rt_native_dynamic_match_nonscalar_arms -- --exact
  buffered_copy_resumes_after_outer_bracket_settlement` is 1/1 on the
  candidate. Gate mutation (Architect `evt_5d0a4wth7pksr`, replacing the
  stale r1 E0079 clause): delete only the `subtree_holds_bracket_node`
  filter at erasure.rs:4686, keeping the family conjunct; the same row
  then fails native-build with nonzero exit and stderr containing
  `error[N0003]` and `acquire dispatch has no positional return fold`.
  Restore each mutation byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.
- **AC-3 (respin, Architect `evt_5n0dbxygpx25a`).** Strict extension:
  every left-nested bind main lowers natively keeps its route, admission
  rows and response owners; only shapes main refuses change. The gate is
  a checked-shape predicate keyed on the property that makes main refuse
  g1 (spelling ruled after measurements (a)-(c)), computed alike in both
  erasure passes; no fallback selected by a refusal. Pin: g1 fires and
  runs; each of
  `px7m_hostresult_computational_match::{dynamic_ok_payload_selects_a_multistep_tree_across_real_executors,
  owner_nonmember_refuses_at_the_loop_before_c2,
  owner_vis_verifier_bypass_drives_a_returned_member}` and
  `rt_selected_pending_call_admission::checked_double_bind_admits_and_runs_with_native_parity`
  has zero firings and keeps rows 2 and owners 1. The (b) firing census
  is attached to the handoff as the population record. Census scope
  (Steward `evt_51bgc9c9jd9sq`, COORDINATION §12): the census is MEASURED
  over named binaries only. Those are the AC-3 rows, g1, the 15 tests of
  measurement (a)-(c), and binaries that directly consume the changed
  gate symbol, found by grepping every source root at the respin SHA. No
  whole-crate run. Reach beyond that population rests on CI green, or on
  a fail-closed check inside the gate if the Architect requires one.

## Hard stops

§1a count 2 (next research hold at 3; Architect `evt_2tp85h5tcn9p4`,
`evt_5n0dbxygpx25a`).
Symptom inventory:

1. reroute lowers a bracket region direct-style, so the release becomes a
   performed Effect the planner refuses (E0079
   checked_bracket_marker_wrong_route); also regresses landed P-copy —
   keyed on left-nested-bind shape alone, which does not see
   bracket-region boundaries.
2. the left-nested reroute keyed on syntactic bind shape also captured
   binds main already admits through selected-pending-call (CI shard
   1/13 on `14ad76b7b`, four deterministic failures) — keyed on shape,
   not on the property main refuses.

## Stop conditions

- **O4' gates off g1's firing (D0 item 1).** Stop: g1 moves to
  RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION and this node
  closes on the measurement.
- Any repair that performs a finalizer inline or changes bracket-region
  routing. Return it to the Architect; do not build it.
