---
id: RT-NATIVE-BRACKET-ACQUIRE-CONTINUATION-ROUTE
title: "A bracket region whose continuation is a checked continuation lowers its acquire on the static host-Effect arm (vnest 919) instead of the binary Vis Construct route its K takes (vproc 952), so the nested-position outcome match traps natively. Lower the acquire on the same route as its K, in erasure, so vnest runs with exec = run and root or row-less regions are byte-identical"
status: ready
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
