---
id: RT-NATIVE-RECURSOR-REENTRY-CASE-REACHABILITY
title: "The static transition planner reads a recursor's initial-scrutinee producer fact as case reachability for every entry, so a live continuation reached only on re-entry is pruned from escape geometry: the px10 pending-overlap fixture refuses at the detached-result seat and px11_option_readback hits the ICE brackets.rs:350. Count re-entry at the escape walk's ComputationalMatch arm so px10 runs with exec = run and px11 refuses typed, and keep any re-entry edge inside a marked bracket settlement refused so P-copy stays a typed refusal, never a trapping artifact"
status: closed
owner: language
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-PENDING-CALL-PRODUCER-ALTERNATIVE-SET]
blocks: []
github: null
origin: "Restructuring after five Architect AC-0 directions failed on one edge (evt_42jk2aq5vkkhv, evt_6ft8mdbdkb8xw, evt_36gne7zbdh7mp, evt_f5z6qkqbmd22, evt_55b41zt0jsctt); the shared predicate is evt_55b41zt0jsctt section 6. Replaces RT-NATIVE-CLOSED-PRODUCER-STATIC-UNSELECTED (parked). Operator 2026-09-21: restructuring is admissible. Steward-filed per COORDINATION section 2."
---

# Case reachability counts recursor re-entry

## Parked: folded into RT-NATIVE-BRACKET-SETTLEMENT-REENTRY-EDGE

The guard D0 (`evt_7467df3g5bcs8`) fired stop condition 1: px10's and
px11's only re-entry edges also lie inside a marked bracket settlement,
so no settlement-membership guard keeps P-copy typed without refusing
px10. The rule therefore ships in one candidate with the settlement
repair, under RT-NATIVE-BRACKET-SETTLEMENT-REENTRY-EDGE, and needs no
guard. This file keeps the rule's settled inputs for that WP.

## Objective

The px10 fixture runs native with the interpreter's observations and
px11_option_readback refuses typed instead of the ICE, because the planner
no longer treats a re-entry-only case as dead. P-copy stays a typed
refusal until RT-NATIVE-BRACKET-SETTLEMENT-REENTRY-EDGE.

## Settled inputs (main `22bbf8683`; Architect `evt_55b41zt0jsctt` §6)

- **The edge.** With R3 deferring to the issued set, P-copy refuses
  N0003 at the detached-result seat (result 2263, construct 1690) and the
  px10 fixture likewise (1033, 965). Both edges are live: the construct
  is lowered in its owner and its continuation must run.
- **The predicate.** The construct sits in a ComputationalMatch case
  reached only on re-entry (px10: carried self-resumption into 970;
  P-copy: a planned continuation arriving at 1506).
  `derive_case_producer_fact` (`static_transition/closure.rs:386`)
  certifies the initial scrutinee only. The escape walk prunes cases by
  it, so no unit's escape geometry contains the construct and the edge
  cannot be a transport source, though every other checked-IH record it
  needs is present.
- **Consumers (Architect code read `evt_16zdb3gp79h1z`).** The value
  fact is exact under re-entry. Only one site reads case reachability off
  it: the ComputationalMatch arm of `checked_ih_escape_subtree_contains`
  (`aggregates.rs:6634`). Of its nine callers, four refuse on a false
  negative and two accept: `build_k_call_placement_plan` (`:6745`, a
  hidden second destination could read as unique) and
  `checked_ih_self_emitter_source` (`:6682`, read by
  `escaped_checked_ih_callers`, `responses.rs:4165`; predicted false on
  px10's edge). These are a latent soundness defect this node closes; no
  miscompile is measured.
- **The D0 (`evt_1k829db2ewrkt`).** The rule at the one site
  (`aggregates.rs:6634`): px10 builds and runs with parity; px11 moves
  from the ICE to a typed N0003 (`core.rs:1456`); P-copy builds only with
  three re-entry edges admitted together (2263/1690, 2540/1344,
  2542/1101) and then traps after the inner bracket ("malformed borrowed
  process input"), while 1690 alone trips `brackets.rs:350`. Escaped
  callers stay empty and every placement stays unique, before and after.
- **Scratch.** `arch-pcpa-wt` and `arch-pcpa-run` (Architect) hold the
  five D0s.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The re-entry rule at the escape walk's ComputationalMatch arm, a guard
that keeps a re-entry edge inside a marked bracket settlement refused
(typed), R3's deferral where needed, and rows. No kernel, surface, spec
or runtime value representation change.

## Acceptance

- **AC-0 (Architect).** The rule is ruled and measured
  (`evt_1k829db2ewrkt`). A D0 of the bracket-settlement guard: P-copy
  refuses typed with the rule on, px10 and px11 as measured.
- **AC-1.** px10 runs native with interpreter parity; px11_option_readback
  and P-copy refuse typed, never the ICE and never a trapping artifact. A
  mutation reverting the rule restores px10's seat N0003 and px11's ICE;
  restore it byte-identically. The host_bind corpus identity census shows
  every base-building program's artifacts unchanged.
- **AC-2.** R3 rows that now build become run rows; the rest still
  refuse. Touched package targets pass by name and Full CI is green on
  the exact candidate.

## Stop conditions

- The guard cannot keep P-copy typed without refusing px10.
- The corpus census shows a base-building program's artifact changed.
- The change needs a runtime value representation change.
