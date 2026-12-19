---
id: RT-TEST-PX10-AC2-READY-AFTER-REDIRECT-CLOSE
title: "ac2_checked_interpreter_live_child_fd_and_signal_boundary takes the child's PID file as readiness, but dash writes that PID while its saved-stdout fd 10 is still open, so a /proc/<pid>/fd read in that window sees [0, 1, 2, 10] and reddens CI on unrelated candidates. Publish readiness only after the shell has closed the redirect, keeping the fd assertion exact"
status: ready
owner: runtime
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "CAPACITY ac048fea6 run 50537692256 (job 155938509261), shard 3 red at the fd assertion with [0, 1, 2, 10], outside the candidate diff. Runtime-implementer repro note evt_4zsycvzgx073 (thr_3y5c5tqjdkn89); Steward disposition evt_4cd71bgfah5y6. Steward-framed."
---

# The AC-2 fd row observes the child after its redirect closes

## Objective

The AC-2 PX10 row reads the live child's descriptor list only after the
child's shell has finished the redirected `printf`, so the list is
`[0, 1, 2]` on every run unless a descriptor really leaks. The assertion
stays an exact equality.

## Settled inputs (main `e679c635f`; re-check anchors at release)

- **The row.** `ac2_checked_interpreter_live_child_fd_and_signal_boundary`
  (`crates/ken-cli/tests/px10_spawn_plan_wait.rs:822`). It polls
  `px10_ready_pid::read_ready_pid` (`:869`), lists `/proc/<pid>/fd`
  (`:883`) and asserts `[0, 1, 2]` (`:931`).
- **The child.** `crates/ken-cli/tests/fixtures/px10_live_child.ken:71`
  runs `/bin/sh -c 'printf ready; printf %s $$ > $PX10_READY_PATH; read
  line'`; `/bin/sh` is dash.
- **The window (measured, strace, evt_4zsycvzgx073).** For the redirected
  builtin dash does `fcntl(1, F_DUPFD, 10)`, `dup2(3, 1)`,
  `write(1, "<pid>")`, `dup2(10, 1)`, `close(10)`, then blocks in
  `read(0)`. The complete PID is in the file two syscalls before fd 10
  closes. That the CI read fell in this window is inferred from the
  matching fd number, not observed.
- **Population.** This is the only `/proc/<pid>/fd` reader whose
  readiness comes from a shell redirect. The `ken-host` readers
  (`process_v1/tests.rs:69`, `net_v1.rs:1402`) wait on a pipe byte from
  an unredirected `printf`; the other `PX10_READY_FILE` fixtures are not
  followed by an fd listing.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The row and its fixture (`px10_live_child.ken`) only. The production spawn
path, the other PX10 rows' assertions, and `read_ready_pid` do not change.
How readiness is ordered after `close(10)` is the ring's choice; the
result must not depend on a sleep or on retrying the fd read.

## Acceptance

- **AC-1.** Readiness becomes observable only after the shell's last
  redirect descriptor is closed. Show it with an strace of the new child
  command under local dash: the event the test waits on follows `close(10)`
  (or the redirect is gone). The row passes locally.
- **AC-2 (QA mutation).** Insert `exec 9</dev/null;` before `read line` in
  the fixture command. The row reddens at the fd assertion with
  `[0, 1, 2, 9]`. Restore byte-identically. This shows the exact equality
  still catches a descriptor present at the observation point.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- Under the new ordering a local run still lists a descriptor other than
  0, 1 and 2. That is a real leak or a different race; report it to the
  Architect.
- The repair needs a production-code change, or an assertion that filters
  or retries the descriptor list.

Checks: 3 fired: grepped `crates/`, `conformance/`, `catalog/`, `examples/`
for `/proc/{pid}/fd` readers and `PX10_READY_FILE` users; one row reads fds
after a redirect-written marker. 8 fired: the AC-2 mutant leaves fd 9 open
in the live state and reddens the exact equality; a filter of fd 10 would
pass both the race and a leak at fd 10, so it is excluded.
