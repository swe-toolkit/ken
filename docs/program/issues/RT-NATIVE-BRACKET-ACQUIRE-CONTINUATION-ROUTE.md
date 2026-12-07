---
id: RT-NATIVE-BRACKET-ACQUIRE-CONTINUATION-ROUTE
title: "A bracket region whose continuation is a checked continuation lowers its acquire on the static host-Effect arm (vnest 919) instead of the binary Vis Construct route its K takes (vproc 952), so the nested-position outcome match traps natively. Lower the acquire on the same route as its K, in erasure, so vnest runs with exec = run and root or row-less regions are byte-identical"
status: closed
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH]
github: null
origin: "Architect NESTED-OUTCOME (2)/(3') ruling evt_2qs991r73dvfw section 2: option (2), the acquire moves to the binary Vis route; an erasure change, so a Language enabling WP ahead of NESTED-OUTCOME. Steward-filed per COORDINATION section 2."
---

# A bracket acquire takes the route of its continuation

## Objective

A bracket region's acquire is lowered on the same route as its K. A
Continuation-context region acquires through the binary Vis Construct
route; a root or row-less region keeps the static host-Effect acquire and
the existing Inline/driver settlement. vnest builds and runs as `ken run`
does.

## Settled inputs (main `6d67fcc9b`; anchors re-checked at release)

- **The fan-in.** A bracket acquire mark is consumed at exactly two
  places by `consume_bracket_constructor`: the generic Construct route
  (erasure.rs near :3961; vproc 952 goes here) and the static HostIO arm
  inside `lower_checked_host_computation` (fn near :4423; mark near
  :5125-5135, placed on `RuntimeExpr::Effect { bracket_acquire }` near
  :5209; vnest 919 goes here). At `b6e1cc1bf` that
  function has 8 production call sites in erasure.rs plus 2 test-only
  (corrected `evt_2r6118k6vex4x`); the 8 production calls are the
  population any AC or stop refers to.
- **The target.** The vproc control: Construct 952, spec 7, owner 1,
  InPlace, rc 0 on both engines.
- **Why.** (3') was rejected: it takes the outcome match off the
  checked-continuation path. Mixed-route walls on NESTED-OUTCOME's WIP
  `d8e9d1405` (ledger and discharge) are artifacts of the mixed route and
  do not land.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

ken-elaborator erasure routing of the bracket acquire, with rows. No
kernel, runtime, surface or catalog change.

## Acceptance

- **AC-0 (D0, Architect).** The D0 answers: q1, the separating predicate
  over checked terms that sends vnest's acquire to the static arm and
  keeps vproc's on the Construct route; q2, every bracket acquire that
  reaches the static arm in the named bracket fixtures (NESTED-OUTCOME's
  families in N, I and T position, P-bare, P-dir, and the px7f/px8ta
  bracket rows), each with its region context; q3, vnest's post-repair
  acquire written field by field (Construct node, spec, owner, InPlace,
  and the `pending_vis_settlements.bracket_exits` owner entry). q2 counts
  one seam's arrivals by name; it is not a census.
- **AC-1.** e1: vnest builds and native exec = `ken run` (stdout, stderr,
  exit). e2: vproc and every q2 root or row-less acquire emit
  byte-identical objects. e3: tail controls vexitsay and vexit unchanged.
  M1: reverting the routing makes vnest trap again; restore it
  byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

Each returns to the Architect:

- s1: the moved acquire needs a new ken-runtime driver, response or
  settlement mechanism.
- s2: any seat needs a new authority or disposition variant for the
  moved acquire.
- s3: a Continuation-context acquire in q2 cannot take the Construct
  route (for example, a RuntimeSelected operation).
- s4: a root or row-less acquire's bytes change.
- s5: `ken run` output changes for any row.

## Adopted rulings (binding over the text above)

- **AC-0 D0** (Architect `evt_3d0v7pfazwbp0`, adopted `evt_6d36bh73mxh3d`).
  The separating predicate is whether the bracket proc body is its
  acquire Vis: a head acquire Vis takes the static arm; an acquire behind
  a neutral eliminator lowers inside the computational-match scrutinee on
  the value route, Construct.
- **q2** is the 20 named n1-d0/recut2 regions plus 23 px regions: 43
  regions, 36 on the static arm, 7 on Construct, 0 Inline. A named
  population, not a census.
- **e2** byte identity applies to vproc and vprocsay only.
- **e3** is run parity, not byte identity: vexit, vexitsay, vignore,
  vprocexit, vsocksay and vabsent move to Construct and keep `ken run`
  stdout and rc parity with native exec. Both px suites stay at base
  counts, 8 + 8 passed and 2 ignored.
- **AC-1 route.** Checked node 2259 is consumed once at `erasure.rs:4015`
  with role Acquire; the static arm at `:5184` no longer consumes it.
  Region 0 key, marker owner, `acquire_vis_path` and
  `ok_resource_binder_path` are preserved; the acquire expression is
  Construct. AC-1 reports vnest's measured emission owner, bracket-exit
  owners, mode and exec. InPlace is a prediction, not a criterion.
- **e1** vnest parity stays the objective. If the route moves and vnest
  still traps, the measured fields go to the Architect as s2. s4 stays
  live for Inline regions outside q2.
- **s2 recut** (Architect `evt_gnzk8npyc7yq`, adopted; binding over the
  Objective and the AC-0 bullets above). Region context is planned per
  settlement S after erasure, and one acquire can carry several
  contexts, so erasure cannot key the route on it. The guard is keyed on
  the marker role. At the static Vis arm of
  `lower_checked_host_computation`, a head Vis whose operation carries a
  pending mark of role `CheckedBracketMarkRole::Acquire` is not consumed
  there and emits no static `Let{Effect{bracket_acquire}}`. It lowers on
  the generic Construct route, consumed once at the generic consume
  (`erasure.rs` near :4015). Unmarked Vis and Finalizer-role marks are
  unchanged. Every marked static-arm acquire moves, so the "root or
  row-less keeps static" clause and its byte identity are dropped; e2
  stays on vproc and vprocsay.
- **s4 re-keyed to behaviour.** s4 fires, back to the Architect, if a
  named row or a Full CI row changes `ken run` parity or newly refuses
  after the move. No population trace or region count over the fixture
  corpus (operator ruling 2026-12-07: no census, rely on CI). The
  Inline-context plus Construct-acquire combination is a named residual,
  unwitnessed, not a claim. e1, e3 in parity form, M1 and AC-2 are
  unchanged; the vnest spec, owner and mode fields stay measured.
- **s2 guard withdrawn** (Architect `evt_5mvrfe0hep8x9`; supersedes the
  s2 recut bullet above). The generic Construct acquire at the head of a
  top-level host computation has no executor: K lowers as data and the
  route table empties. The marker-role guard is withdrawn pending probe
  P3 on vnest and vproc, which locates what executes vproc's acquire and
  where vnest's acquire sits relative to its finalizer's enclosure. The
  Part 1 refusal arm lands only with the eventual route fix. The
  Architect supplies frame text after P3.
- **P3 closure** (Architect `evt_2s3ja36b2pave`, adopted and closed
  `evt_6qr34pfat89vs`; supersedes every route bullet above). P3 found
  vnest's acquire and its K already on the host route. The finalizer
  settlement sits inside interpreted ITree values, and checked structure
  fixes that split, so the objective is infeasible as framed. The WP
  closes with no product change. `3523f9df6` is diagnostic only and does
  not land. The Part 1 refusal arm is dropped. The Settled inputs
  classification of NESTED-OUTCOME's `d8e9d1405` walls as artifacts of
  the mixed route is withdrawn; those walls go to the Architect as
  design questions on NESTED-OUTCOME.

## SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)

1. route guard keyed on Continuation vs Inline region context — keyed on
   a planner response context bound per settlement S (absent from
   erasure; one acquire may carry several contexts)
2. generic Construct acquire at the head of an owner's top-level host
   computation is executed by nothing (K lowered as data, no dispatch
   leaf, empty route table) — keyed on the acquire's lexical enclosure
   (top-level host computation versus an interpreted value)
