---
id: CI-READ-AUDIT-KILL-THROUGH-A-PIDFD
title: "CI's read audit turns a green shard red when a Ken program kills its child, because that kill goes through a pidfd and the audit knows only kill"
status: merged
owner: verify
size: S
tier: T1
gate: none
depends_on: []
blocks: []
github: null
origin: "CI run 53060205148 (the rename of the authority levels), shard 6/13, 2026-12-31: 382 of 382 tests passed and the audit failed. Steward-framed the same day. CI capacity and steadiness, L1b verify ring."
---

# The audit sees a kill through a pidfd

## Objective

A shard whose tests all passed is not red because of how a test ended its child.

## Fixed inputs

- **The record,** from `cat_coreutils_signals`
  (`/workspaces/ken/tmp/stw-ren-red/j6.log`, lines with `CI_READ_AUDIT opaque`):

```
37392 ???( <unfinished ...>
37392 <... ??? resumed>)                = ?
37392 +++ killed by SIGKILL +++
37359 waitid(P_PIDFD, 13<anon_inode:[pidfd]>, {... si_pid=37392 ...}, WEXITED, NULL) = 0
```

  "nothing discharged the record by the end of the trace".
- **Cause:** the audit lets such an entry pass if a `kill` with SIGKILL of that
  process was on its way at the entry (`in_kill`, `senders` and `sent` in
  `scripts/ci_read_audit.py`). `ken-host` signals a child with
  `pidfd_send_signal` instead (`process_v1.rs`). The audit traces that call, but
  takes it for nothing.
- **It can come** in every test in which a Ken program kills a child that it
  started, and only if the child is killed exactly at the entry of a system
  call. `Child::kill` of Rust's library uses plain `kill` and is not affected
  (verify-implementer `evt_245yxb4fgg6dv`).
- **The pid behind a pidfd:** `strace --decode-fds=path,pidfd` prints it at each
  call, in place of `-y`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A `pidfd_send_signal` with SIGKILL to a known process counts as a
  sender, by the same rule as `kill`: on its way at the entry, and returned 0
  before the entry ended. A row with the trace above, completed from a real run.
- **AC-2.** Still red: another signal through the pidfd; a pidfd of another
  process; a pidfd number that was closed and used again; a pidfd whose process
  is not known; a call that returns an error.
- **AC-3.** A program that kills its child through a pidfd in a loop of system
  calls, 200 times under the audit's own `strace` line, is never inconclusive. On the base it is,
  at least once, or the handoff gives the number of runs.
- **AC-4.** The time of the audit for the largest shard grows by less than 5%.
- **Mutation.** The new sender ignored turns AC-1 red. CI is green.

## Stop

- The option of `strace` changes other lines that the audit reads.

Checks: 2 fired: the three places that read a sender were read; none knows a
pidfd.
