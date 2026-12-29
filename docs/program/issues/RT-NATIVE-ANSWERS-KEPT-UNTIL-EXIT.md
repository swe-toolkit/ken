---
id: RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT
title: "A native program keeps the octets of every host answer until it exits, so one that copies a file needs as much memory as the file. Release an answer that no value of the program can reach"
status: active
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER, RT-NATIVE-PER-ITERATION-NODE-RELEASE]
blocks: []
github: null
origin: "Found by the Steward 2026-12-26 while measuring RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER. L1 runtime, Linux ABI program."
---

# Memory that follows what a program holds, not what it has read

## Objective

A native loop that reads a block, uses it and drops it runs in memory that does
not grow with the number of blocks. The services of the exit programs run
without an end.

## Fixed inputs

- `set_reply` and its helpers in `crates/ken-host/src/abi_v1.rs` push the octets
  of each answer to `context.response_arena`. Nothing removes one before the run
  ends.
- ADR 0018 section 3 asks for this: the arena lasts until the entry returns, "so
  a reply remains valid across later continuations; resetting it after each
  operation is forbidden". A release therefore needs a change of the ADR, which
  is the Architect's.
- `/workspaces/ken/tmp/stw-hostkeep.WDwR/rd.ken` reads blocks of 64 KiB and drops
  them. With the compiler of UNION-48 its peak is 27,924 KiB at 640 KiB of input,
  29,368 at 1,920 and 31,136 at 3,840: 1 KiB for each KiB read, the size of this
  arena.
- **There is a place for the release.** Since
  `RT-NATIVE-PER-ITERATION-NODE-RELEASE` (merged), a helper runs at a loop's
  head (`ken-runtime-support/src/loop_release.rs`). It marks what the loop's
  inputs reach among the nodes made since the loop began, slides those down and
  clears the rest. It does not touch `response_arena`, which belongs to
  `ken-host`.
- **A tool that shows it:** the native `cut` of APP-COREUTILS-CUT-DROP-IN reads
  4,096 octets at a time and grows by about as much for each read: 32.4 MiB at
  64 KiB of input, 33.0 at 1 MiB, 39.8 at 8 MiB (ergo-implementer
  `evt_4res5c34ynfeq`).
- `yes` grew by 500 to 4,500 octets for each turn beside its block. What that
  is, is not known.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether the same walk at a loop's head can
  also find the answers that are still in use, and how the two crates share
  that. The rule is stated so that a mistake keeps an answer and never frees one
  in use. The amended text of the ADR. The implementer first reports how a node
  refers to an answer, every place that copies such a reference, and any that no
  node holds.
- **AC-1.** A native row reads blocks of 64 KiB for 50 turns and for 500. The
  peak resident size differs by less than 8 MiB.
- **AC-2.** Rows in which an answer outlives its turn, each with the same output
  as `ken run`: the first block kept and written last; a slice of a block kept;
  a block stored in a list; a block returned from a resource body.
- **AC-3.** A mutation that releases at the end of each turn turns every row of
  AC-2 red. CI is green.

## Stop

- The release would have to run anywhere but at a loop's head, or an answer can
  be in use without a node that refers to it. Report the options before code.

Checks: 2 fired: the ADR sentence that forbids a reset was read and is quoted. 6
fired: growth was measured at six lengths from 640 to 3,840 KiB. 8 fired: AC-2
fails for a repair that frees too early, AC-1 for one that frees nothing.
