---
id: RT-NATIVE-PER-ITERATION-NODE-RELEASE
title: "A native loop never releases the invocation nodes its finished iterations used, so a long-running loop stops with exit 1 when the node budget runs out. Release what the next iteration cannot reach"
status: merged
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK]
blocks: []
github: null
origin: "Split from RT-NATIVE-BRACKET-CONTINUATION-CONSTANT-STACK on the Architect's AC-0 re-ruling evt_6zs2b3m7wa1fh, which measured the stack and the nodes as separate defects. L1: a native service must outlive a fixed request count. Steward-framed 2026-12-21."
---

# Per-iteration node release

## Objective

A native tail-recursive loop uses a bounded number of invocation nodes,
however many iterations it runs, when each iteration's live data is
bounded. Its output equals the interpreter's. Work nested inside a bracket that
is still open is not an iteration, and its nodes stay. Data bytes and limbs are
released as nodes are.

## Fixed inputs (Architect `evt_6zs2b3m7wa1fh`, Adversary `evt_zstqabhenyt4`)

- c3 (`/workspaces/ken/tmp/constant-stack-probe/c3.ken`) uses about 29
  invocation nodes per iteration. With an unlimited stack and a
  65,536-node profile it passes at 2000 iterations and exits 1 at 2300. A
  profile four times larger gives four times the iterations.
- The Architect found no release path for invocation nodes. ADR 0012
  describes bump allocation with a whole-arena reset and no GC.
- `line_service` on the 65,536-node profile with an unlimited stack
  (`evt_yn6dghge6ec4`): one connection serves 38 short requests at about 1,700
  nodes each, or 3 requests of 64 bytes at about 18,700 each, then exits 1.
  These figures include the copied calls that
  `RT-NATIVE-NODES-DOUBLE-PER-CONNECTION` removes, so re-measure them after it
  lands. supervisor does not build yet.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Order of work

1. **AC-0 (Architect), ruled:** `evt_5x9en5df2hn2s`. One Rust helper in
   `ken-runtime-support` runs at the loop's head. It marks what the loop's
   inputs reach among the nodes made since the loop began, slides those down,
   and clears the rest. Measurements: `evt_4jskapc7pty74`.
2. The ring builds the ruled mechanism.

## Acceptance

- **AC-1.** c3 at 20000 iterations on the 65,536-node profile equals the
  interpreter. On the base it exits 1.
- **AC-2.** A loop whose accumulator grows, reading a value built in an
  early iteration at the end, equals the interpreter. A mutation that
  releases that value reddens it.
- **AC-3.** `line_service`, one connection, 200 requests, on the 65,536-node
  profile, equals the interpreter. On the base it stops after 50.
- **AC-4.** c3 with a 100-byte literal for 20,000 iterations equals the
  interpreter. On the base the 1 MiB data limit ends it.
- **AC-5.** The stress mode, the skip count of zero and the five mutations of
  the ruling.

## Stop

Hand back if the mechanism needs a kernel change, a surface change, a new
trusted primitive, or a collector that scans the stack, runs anywhere but a
loop's head, or touches nodes older than the loop.

Checks: 8 fired: AC-1 alone passes when live data is released early and
not read again, so AC-2 pins the opposite failure. 6 fired: the node count
is measured on c3 and `line_service`; supervisor is not measured.
