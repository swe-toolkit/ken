---
id: RT-NATIVE-BRACKET-SETTLEMENT-REENTRY-EDGE
title: "The static transition planner reads a recursor's initial-scrutinee producer fact as case reachability, so a live continuation reached only on re-entry is pruned from escape geometry (px10 refuses at the detached-result seat, px11_option_readback hits the ICE brackets.rs:350). Counting re-entry fixes px10 but makes P-copy build and trap after the inner bracket ('malformed borrowed process input'). Ship the re-entry rule together with the bracket-settlement repair so px10 and P-copy run with exec = run and px11 refuses typed"
status: active
owner: language
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-PENDING-CALL-PRODUCER-ALTERNATIVE-SET]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect RECURSOR-REENTRY D0 evt_1k829db2ewrkt option (iii), then guard D0 evt_7467df3g5bcs8 stop 1: no edge-local guard separates P-copy from px10 and px11, so RT-NATIVE-RECURSOR-REENTRY-CASE-REACHABILITY (parked) folds in here. Steward-filed per COORDINATION section 2."
---

# Recursor re-entry with correct bracket settlement

## Objective

`P-copy` and the px10 pending-overlap fixture native-build and run with
the interpreter's observations; px11_option_readback refuses typed.

## Settled inputs (main `4ec0b27f3`; re-check on the base carrying the R3 retype)

- **The rule.** The re-entry rule at the ComputationalMatch arm of
  `checked_ih_escape_subtree_contains` (`aggregates.rs:6634`), measured
  in `evt_1k829db2ewrkt`. Its predicate, consumers and the two accepting
  callers are in RT-NATIVE-RECURSOR-REENTRY-CASE-REACHABILITY's settled
  inputs. Alone it gives px10 parity and px11 a typed N0003.
- **The trap.** With the rule and R3 deferring to the issued set, P-copy
  builds only with its three re-entry edges admitted together
  (2263/1690, 2540/1344, 2542/1101). Native prints five of seven lines
  (through "buffer bracket ok") and traps, root terminal value -1, in
  the enclosing `open_then` withResource release and continuation.
  Admitting 1690 alone trips `brackets.rs:350`.
- **No guard.** Every deciding edge (px10 965, px11 1463, P-copy 1690)
  sits inside a marked settlement, and `plan.bracket_rows` fills while
  the nine callers run (`evt_7467df3g5bcs8`). Do not add a
  settlement-membership guard.
- **Scratch.** `arch-pcpa-wt` and `arch-pcpa-run` (Architect).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The re-entry rule, the bracket settlement plane's K-call placement and
release continuation for re-entry transport sources, R3's deferral where
needed, and rows. No kernel, surface, spec or runtime value
representation change.

## Acceptance

- **AC-0 (D0, Architect).** With native effect-trace and settlement
  logging on P-copy under the rule, name why the outer withResource
  settlement returns -1, the minimal change, and which shapes keep
  refusing.
- **AC-1.** P-copy and px10 run native with interpreter parity;
  px11_option_readback refuses typed, never the ICE. Mutations: reverting
  the rule restores px10's seat N0003 and px11's ICE; reverting the
  settlement change makes P-copy refuse or trap. Restore each
  byte-identically. The host_bind corpus identity census shows every
  base-building program's artifacts unchanged.
- **AC-2.** R3 rows that now build become run rows. Touched package
  targets pass by name and Full CI is green on the exact candidate.

## Stop conditions

- The change needs a runtime value representation change.
- AC-0 measures P-copy stopping at a further producer.
- The corpus census shows a base-building program's artifact changed.
