---
id: LINUX-ABI-EXIT-SERVICE-SUPERVISOR
title: "The Linux ABI program exits when a Ken network service and a Ken process supervisor run as native, single-threaded, event-driven binaries with no unsafe pointers in application Ken, and their protocol state machines and path policy are proved (program §6). Both programs and their proofs have landed on the interpreter lane. Once each native-builds, run every behaviour row of each against the native artifact beside the interpreter"
status: draft
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT, RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP, RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP, LINUX-ABI-EXIT-NETWORK-SERVICE, LINUX-ABI-EXIT-SUPERVISOR, RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT, RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY, LINUX-ABI-EXIT-TREE-MIRROR, LINUX-ABI-EXIT-DATAGRAM-PROBE, RT-NATIVE-EVENT-COUNTER-TIMER-PARITY, PX12-NATIVE-REARM-NONBLOCKING-PARITY, RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE, RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS, RT-NATIVE-PENDING-CALL-ROUTE-EDGE, RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION, RT-NATIVE-PARTIAL-RECURSIVE-INVOCATION, RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST, RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL, RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING, RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP, RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER, RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION, PX12-NATIVE-NONBLOCKING-SOCKET-PARITY, RT-NATIVE-PENDING-VIS-WORKER-CAPSULE, RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK, RT-NATIVE-UNIT-FRAME-SIZE, RT-NATIVE-PER-ITERATION-NODE-RELEASE, RT-NATIVE-RUNTIME-STRING-FROM-CHARS, RT-NATIVE-FUNCTION-PARAMETER-FORWARDED, RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION]
blocks: []
github: null
origin: "Steward 2026-11-22 on operator direction (\"Create WPs and update the campaign docs as necessary to capture the gaps you have identified\"). The exit in docs/program/10-linux-abi-completion.md §6 names two programs; PX12 describes itself as the last node before that exit, and no node delivered it. L1 Linux ABI program, Steward order."
---

# The program exit: both programs run native

## Objective

`examples/line_service/line_service.ken` and
`examples/supervisor/supervisor.ken` each native-build, and every
behaviour row of each runs the native artifact beside the interpreter
with the same observations. With that, both programs of the section 6
exit run as native, single-threaded, event-driven binaries.

The exit set is four programs (operator 2026-12-04: "their satisfaction
will be the program exit"). LINUX-ABI-EXIT-TREE-MIRROR and
LINUX-ABI-EXIT-DATAGRAM-PROBE carry their own native rows (their AC-3).
This node closes when all four programs run native with parity and any
native arm either of them moved here has landed.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **The programs and proofs exist.** LINUX-ABI-EXIT-SUPERVISOR
  (`793c5deb2`) and LINUX-ABI-EXIT-NETWORK-SERVICE (`60f24865a`) built
  both on the interpreter lane. Their state machines and policies are
  proved in `Capability.Process.Supervisor` and
  `Capability.Net.LineService`, so the proof home is settled. Neither
  program imports a counter, timer or clock operation.
- **Both refuse native today.** The supervisor stops at E0079
  `host_answer_member_not_performed`, formal parameter 7
  (`linux_abi_exit_supervisor.rs:369`). line_service stops at E0079
  `run_actions [performed_call_scrutinee_not_direct]`, a self-recursive
  performing call in a bracket body, which
  RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY lowers. The supervisor
  also needs RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE (AC-0 rule 2 of
  RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT plus planner support).
- **The rows.** The supervisor rows are in
  `crates/ken-cli/tests/linux_abi_exit_supervisor.rs` (restart bound,
  retirement, SIGTERM, SIGINT, argument refusal). The line_service rows
  are the five behaviour rows and the argument row that CI-CATALOG-ONLY
  Increment A moves to `cat_linux_abi_exit_network_service.rs`. All run
  the interpreter only.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

A native arm for each existing behaviour row, and the removal of both
native sentinels once the programs build. No example, catalog or spec
change.

## Acceptance

- **AC-0 (Architect, on the SCRUTINEE-DIRECT landed base).** Rule from
  that WP's measured outcome whether both programs build. If one does
  not, its next first error goes to its own repair WP, and this node
  stays blocked on it. Rule how "no unsafe pointers in application Ken"
  is observed, without asserting facts about repository text.
- **AC-1.** Each behaviour row runs the native artifact and the
  interpreter on the same inputs, and compares exit status, stdout,
  stderr, peer-visible bytes and child observations. A mutation in the
  native lowering of one host operation used by each program reddens at
  least one of its rows; restore it byte-identically.
- **AC-1b.** Every native row runs on the default 8 MiB stack. No row sets a
  larger one.
- **AC-2.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- Either program needs a kernel, surface or trust change to build.
- A row passes only after its timeout, watchdog or signal posture
  changes.
- Native and interpreter disagree on an observation, and the program is
  the one at fault rather than the lowering.
