---
id: CI-TEST-KILL-AFTER-LOADER
title: "Tests SIGKILL processes they just exec'd while ld.so is still loading, which leaves an undecodable opaque record that reddens the CI read audit on green shards. Wait for the target to block in its own program before every such kill"
status: ready
owner: verify
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-13: the Verify ring owns CI capacity. Recurrence on PR #6138 run 49894422194 after CI-READ-AUDIT-OPAQUE-UNGROUPED (48c04e1b2); verify-implementer AC-0 measurement; Architect ruling evt_5xa8efd2k9hjz (thr_ga88kehh574r). Steward-framed 2026-12-16."
---

# Kill a test's child only after it has left the loader

## Objective

A test must not SIGKILL a process it just exec'd until that process is
blocked in its own program. Add one shared helper that waits for that
state, and call it before every such kill. Then a shard whose tests all
pass is not reddened by the read audit because a kill landed inside ld.so.

## Settled inputs

- **Measured.** PR #6138 (b75785d02), run 49894422194, job
  153764091843, shard 3/13. Nextest ran 1085 tests and all passed. The
  only error was `ken-host: ... audit inconclusive (opaque record) without
  known group exit: '25376 ???( <unfinished ...>'`. The record came from
  the `:628` end-of-trace arm of `scripts/ci_read_audit.py`.
- **Cause (Architect).** Pid 25376 is the `sleep` started by `Decoy` in
  `crates/ken-host/src/process_v1/tests.rs`. `Decoy::drop` kills it while
  ld.so is still loading. The held child (`shell_plan("exec sleep ...")`)
  is killed in the same loader window. In this run its syscall happened to
  decode.
- **The audit does not change.** The discharge basis of
  CI-READ-AUDIT-OPAQUE-UNGROUPED stays as it is. The audit correctly
  refuses a record whose only witness is its own SIGKILL reap; the pin
  `test_opaque_entry_cannot_use_its_own_sigkill_reap` encodes that
  refusal. `scripts/ci_read_audit.py` is out of scope.
- **Readiness signal.** Read `/proc/<pid>/syscall` until it reports the
  sleep's own call, `SYS_clock_nanosleep` or `SYS_nanosleep`. Bound the
  wait at 5 s and panic on timeout. By construction this point is past the
  loader. A shell `echo` or a pidfd poll gives no such guarantee.
- **Sites in `process_v1/tests.rs`.** Call the helper before:
  - the held-child kill in
    `signal_uses_held_identity_not_spoofed_decoy_pid`;
  - `settle_exit(true)` in
    `terminal_settle_kills_and_reaps_held_child_not_spoofed_decoy`;
  - the kill in `Decoy::drop`.
- **Wider population.** Origin/main has 40 `SIGKILL` occurrences across
  13 test files. `lang_elab_worker_parent_death.rs` has 13 of them.

## Acceptance

- **AC-0, measure only.**
  - Confirm that the CI audit job can read `/proc/<pid>/syscall` for both
    the child and the grandchild (same uid; the test process is their
    ancestor).
  - Confirm that the read audit admits that read.
  - Census every test site that SIGKILLs a process it just spawned. For
    each site, state whether the target can still be in its loader.
  - Report in thr_ga88kehh574r. If `/proc` is not admitted, the fallback
    readiness signal is an Architect question; do not substitute one.
- **AC-1.**
  - Add the helper. Call it at the three process_v1 sites and at every
    census site that can still be in its loader.
  - Pin: the helper asserts its own postcondition, so a mutation that
    skips the wait makes that assertion fire.
  - Record the residual opaque-record rate as a measurement, not as
    acceptance.

## Stops

- `/proc/<pid>/syscall` is unreadable or not admitted by the audit.
- A site cannot reach a blocked state before its kill without changing
  what the test proves.
- Any change to `scripts/ci_read_audit.py` or its discharge rule.

**Not a pin:** "no opaque record in N runs". The race is rare, so most
runs of the failing configuration also show zero opaque records.
