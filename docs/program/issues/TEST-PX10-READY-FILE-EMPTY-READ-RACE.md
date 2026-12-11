---
id: TEST-PX10-READY-FILE-EMPTY-READ-RACE
title: "Four test readers of the PX10_READY_FILE child-PID marker parse the first content they read, while the child's shell has created the file but not yet written it, so an empty read panics and a CI shard is red with no product change. Make each marker read wait for the whole PID"
status: ready
owner: verify
size: S
tier: T2
gate: verify-qa
depends_on: []
blocks: []
github: null
origin: "Slice B PR #5953 run, shard 6 red at crates/ken-cli/tests/px10_spawn_plan_wait.rs:869 (empty PID-file parse), unrelated to the candidate; disposed as a flake (evt_65hvc1pr3xrfv). Sibling of TEST-PX10-SIGNAL-PID-MARKER-RACE, whose population claim missed these sites. Verify CI follow-up queue (lanes.md). Steward-framed."
---

# The PX10 ready-file readers wait for a whole PID

## Objective

The rows below pass or fail on the product, never on when the
child's shell writes its PID into the marker file.

## Settled inputs (main `6672b3a40`)

Anchors are perishable. If one is false on the landed base, stop and
report.

- **The writers.** The fixture children run `printf %s $$ >
  $PX10_READY_PATH` (`crates/ken-cli/tests/fixtures/px10_live_child.ken:71`,
  `rt_native_nested_bound_pipe_read.ken:112`); the redirect creates the
  file before `printf` writes into it. The Rust probe
  (`tests/support/px10_child_probe.rs:42`) uses `std::fs::write`, which
  also creates before it writes.
- **The readers (the population).** Each polls `read_to_string` and
  parses the first `Ok` with `.expect`:
  - `crates/ken-cli/tests/px10_spawn_plan_wait.rs:868-869`
    (`ac2_checked_interpreter_live_child_fd_and_signal_boundary`);
  - `crates/ken-cli/tests/rt_native_nested_match_bound_value.rs:65-66`
    and `:125-126` (reference and native child);
  - `crates/ken-cli/tests/rt_native_settlement_placement_key.rs:45-46`
    (the `live` row's kill thread).
- **Not in the population.** `cat_linux_abi_exit_supervisor.rs` reads
  newline-terminated lines and skips an empty file;
  `ken-host` `process_v1/tests.rs` reads a pipe line or `/proc` fdinfo;
  `ken-interp` `eval.rs:9190` already writes then renames (the sibling's
  repair).

## Scope

These four reads, or the marker writes. No change to the
product or to what any row asserts.

## Deliverable

One candidate. Either the child writes a temporary name and renames it
onto the marker (atomic on one filesystem, as at `eval.rs:9190`), or each
reader treats an empty or unparsable read as not yet ready until its
deadline. One shared mechanism for all four sites; a reader-side helper
covers the Rust probe writer as well, a writer-side rename must cover it
too.

## Acceptance

- **AC-1 (mutation).** Insert a disposable `sleep 0.2` between the file's
  creation and the PID write, at the same point in base and repair. On
  base, the `px10_spawn_plan_wait` row fails with the empty-parse panic;
  on the repair, every row at the four sites passes. Remove the delay
  byte-identically.
- **AC-2.** Each row at the four sites passes 30 consecutive targeted runs
  (`scripts/ken-cargo test -p ken-cli --test <file> -- --exact <row>`),
  and CI is green on the exact candidate.

## Stop conditions

- The repair needs a change outside these tests and their fixtures, or to
  what they assert.
- A fifth reader of the same marker pattern turns up: include it and
  report it, do not leave it.

Checks: 8 fired. AC-1's delay forces the failing schedule, so a repair
that only narrows the window cannot pass it. 6 fired. Grepped `$$`,
`parse::<libc::pid_t>`, `PX10_READY` and `read_to_string(&ready` across
`crates/` at `6672b3a40`: four marker readers in three files, all listed;
`rt_closed_ih_continuation_templates.rs` substitutes the path but reads
no PID, and the other hits are line or fdinfo readers.
