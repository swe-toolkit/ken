---
id: RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT
title: "A native program keeps the octets of every host answer until it exits, so one that copies a file needs as much memory as the file. Release an answer that no value of the program can reach"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-EFFECT-TRACE-KEPT-WITHOUT-OBSERVER, RT-NATIVE-PER-ITERATION-NODE-RELEASE]
blocks: [RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS]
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

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, ruled** (`evt_13chwxa4esgxy`): release by age. The head of a loop releases
  the answers made since that loop began, if the control stack is as deep as at its
  first head. An answer made before the loop stays. The walk over the nodes takes no
  part. ADR 0018 section 3 is amended, and the version of the arena becomes 2.
- **AC-1.** A native row reads blocks of 64 KiB for 50 turns and for 500. The
  peak resident size differs by less than 8 MiB.
- **AC-2.** Rows in which an answer outlives its turn, each with the same output
  as `ken run`: the first block kept and written last; a slice of a block kept;
  a block stored in a list; a block returned from a resource body.
- **AC-2a.** A block is read, then an inner loop reads and drops at least 40 blocks
  of 64 KiB, then the first block is written by the activation that read it. The
  blocks differ from each other.
- **AC-3.** The mutation that records 0 instead of the count at the first head turns
  the row of AC-2a red, and that row alone. CI is green.

## Stop

- The release would have to run anywhere but at a loop's head, or an answer can
  be in use without a node that refers to it. Report the options before code.

Checks: 2 fired: the ADR sentence that forbids a reset was read and is quoted. 6
fired: growth was measured at six lengths from 640 to 3,840 KiB. 8 fired: AC-2
fails for a repair that frees too early, AC-1 for one that frees nothing.
