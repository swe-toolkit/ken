---
id: APP-COREUTILS-TIMEOUT
title: "No coreutils tool runs a command under a deadline. Build examples/timeout on Readiness, DurationText and the signal-operand package"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [SPEC-PROCESS-SIGNAL-OPERAND]
blocks: []
github: null
origin: "Operator 2026-12-18: cycle 3 process slot. Architect ruling evt_4twgcccj7wrx5 (consult evt_42qteab6vs2y5): the deadline wait is on main through Capability.System.Readiness; signals outside ChildSignal and process-group targeting are v1 deviations. Steward measured GNU timeout 9.7 here 2026-12-20. Steward-framed 2026-12-20."
---

# timeout

## Objective

`examples/timeout/timeout.ken.md` (literate) runs
`timeout [-s SIGNAL] [-k DURATION] [--preserve-status] DURATION COMMAND
[ARG]...` with GNU 9.7's exit codes and diagnostics in the C locale. It is the
client for `Capability.Process.Signal` (SIGNAL-OPERAND `3cd147b2a`) and reuses
`Data.Time.DurationText` for both durations.

## Base

SIGNAL-OPERAND `3cd147b2a` is routed but not landed, on old main `93c739181`.
Start from a two-parent composition of current `origin/main` and `3cd147b2a`
whose tree equals their merge-tree, and put the tool on top. The candidate lands
after SIGNAL-OPERAND, never before. If SIGNAL-OPERAND lands first, rebase onto
main instead.

## Settled design (Architect evt_4twgcccj7wrx5)

Inside `withChild`, with row `[FS, Process]`:

1. Register the child with `readiness_register a set ResourceKind.ChildProcess
   child ChildExitedInterest LevelTriggered 0`. Then call
   `readiness_wait a set (monotonic_now + D)`.
2. On `ReadinessReady`, call `wait_child`. Exit with the child's code, or
   128+n if a signal killed it.
3. On `ReadinessExpired`:
   - send the signal;
   - under `-k K`, wait again with deadline +K, then send `SignalKill`;
   - call `wait_child`;
   - exit 124, or the child's status under `--preserve-status`. A KILL that
     ends the child exits 137.

The precedents are `crates/ken-cli/tests/fixtures/px12_readiness_child.ken` and
`conformance/surface/ffi-io/seed-readiness-wait-child.md`. There is no runtime, catalog or
spec change.

## Fixed inputs (GNU 9.7, `LC_ALL=C`)

| Invocation | Exit | stderr |
|---|---|---|
| `0.2 sleep 2` | 124 | empty |
| `--preserve-status 0.2 sleep 2` | 143 | empty |
| `-s INT --preserve-status 0.2 sleep 2` | 130 | empty |
| `-s KILL 0.2 sleep 2` | 137 | empty |
| `-k 0.2 0.2 sh -c 'trap "" TERM; sleep 3'` | 137 | empty |
| `5 true` | 0 | empty |
| `5 false` | 1 | empty |
| `5 nope-cmd` | 127 | `timeout: failed to run command 'nope-cmd': No such file or directory` |
| `5 /etc/passwd` | 126 | `timeout: failed to run command '/etc/passwd': Permission denied` |
| `x sleep 1` | 125 | `timeout: invalid time interval 'x'`, then a `Try ... --help` line |
| `-s FOO 1 true` | 125 | `timeout: 'FOO': invalid signal`, then a `Try ... --help` line |

The `Try` line names argv[0]. Compare it by prefix `Try '` and suffix
` --help' for more information.`.

## Deviations (each CV-approved in the WP thread before QA)

- **D1, signals outside ChildSignal.** The 7 names and their numbers 1, 2, 3,
  9, 10, 12 and 15 map onto `ChildSignal`. Any other signal that
  SIGNAL-OPERAND parses, such as `-s 34` (GNU exits 124), exits 125 with
  `timeout: 'OPERAND': unsupported signal`. Parity beyond the seven is an L1
  WP.
- **D2, process-group targeting.** The signal reaches the child only, like
  GNU's `--foreground`. Descendants are not signalled. A row whose descendant
  holds a pipe is a GAP, not a vector.

## Acceptance

- **AC-1.** `crates/ken-cli/tests/cat_coreutils_timeout.rs` has one row per
  fixed input, plus one row each for D1 and D2. A row compares exit, stdout and
  stderr. Timing rows use durations of at least 0.2 s against a stated bound.
- **AC-2.** Mutate the expired arm to exit as on `ReadinessReady`. The 124,
  143 and 130 rows must redden while `5 true` stays green. Show red, then the
  restore green.
- **AC-3.** Read-set fragment, `ken check`, `ken fmt --check`, and CI green.

## Scope

`examples/timeout/timeout.ken.md`, the test, and a
`scripts/ci-read-sets.d/` fragment.

## Stop

Stop on any of:
- `readiness_register` on a `ChildProcess` does not elaborate in a client
  program;
- `ReadinessReady` followed by `wait_child` loses the exit status;
- the import of `Capability.Process.Signal` from the composition fails.
