---
id: RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS
title: "A native build of a buffered file copy (withResource, withBuffer, readAt, a nested withResource, freeze, thaw, writeAt, setLength, sync) is refused at object emission with N0001 'Match: dynamic arms must produce scalar Int or Bool values'. Lower a dynamic match whose arms produce non-scalar values, so the copy builds and runs with exec = run"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect LINUX-ABI-EXIT-TREE-MIRROR AC-0 (evt_6jstdypc502y1) section 8, N2. Steward-filed per COORDINATION section 2."
---

# Dynamic matches with non-scalar arms lower natively

## Objective

`P-copy` native-builds and runs with the interpreter's observations.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The reproducer.** `/workspaces/ken/tmp/architect-tree-mirror-probes/
  P-copy.ken`. Its native build is refused: `N0001 ...
  ObjectEmission/checked_process_object: unsupported runtime-IR
  lowering: Match: dynamic arms must produce scalar Int or Bool values`.
  The interpreter runs it.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Object emission (or the earlier stage AC-0 names) for the refused match
shape, with rows. No kernel, surface or spec change.

## Acceptance

- **AC-0 (D0, Architect).** Name the match's producer in P-copy and the
  minimal lowering, and which non-scalar arm shapes it admits and keeps
  refusing.
- **AC-1.** P-copy runs native with the interpreter's observations, plus
  a minimal row for the match shape. A mutation reverting the lowering
  returns N0001; restore it byte-identically. The artifacts of programs
  that build on base are unchanged.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The lowering needs a runtime representation change.
- AC-0 measures P-copy stopping at a further producer. It returns to the
  Steward with that line.
