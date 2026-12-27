---
id: LINUX-ABI-EXIT-SERVICE-SUPERVISOR
title: "The Linux ABI program ends when its four exit programs run natively with the interpreter's observations and every condition of program section 6 has a named test. The four programs build and match; this package proves the remaining conditions and closes the program"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT, RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP, RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP, LINUX-ABI-EXIT-NETWORK-SERVICE, LINUX-ABI-EXIT-SUPERVISOR, RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT, RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY, LINUX-ABI-EXIT-TREE-MIRROR, LINUX-ABI-EXIT-DATAGRAM-PROBE, RT-NATIVE-EVENT-COUNTER-TIMER-PARITY, PX12-NATIVE-REARM-NONBLOCKING-PARITY, RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE, RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH, RT-NATIVE-DYNAMIC-MATCH-NONSCALAR-ARMS, RT-NATIVE-PENDING-CALL-ROUTE-EDGE, RT-NATIVE-BRACKET-REGION-IN-DIRECT-STYLE-HOST-COMPUTATION, RT-NATIVE-PARTIAL-RECURSIVE-INVOCATION, RT-NATIVE-BUILD-DECISION-NORMALIZATION-COST, RT-NATIVE-IH-PAIR-PROJECTION-TRAVERSAL, RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-LOWERING, RT-NATIVE-CLOSURE-ARGUMENT-PENDING-ADMISSION-OWNERSHIP, RT-NATIVE-SUPERSEDED-BODY-TEMPLATE-LEDGER, RT-NATIVE-CLOSURE-ARGUMENT-WORKER-DISPOSITION, PX12-NATIVE-NONBLOCKING-SOCKET-PARITY, RT-NATIVE-PENDING-VIS-WORKER-CAPSULE, RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK, RT-NATIVE-UNIT-FRAME-SIZE, RT-NATIVE-PER-ITERATION-NODE-RELEASE, RT-NATIVE-RUNTIME-STRING-FROM-CHARS, RT-NATIVE-FUNCTION-PARAMETER-FORWARDED, RT-NATIVE-RELAY-RESUME-ROW-NAMES-SPECIALIZATION, RT-NATIVE-PLANNER-REPEATED-WORK, RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK]
blocks: []
github: null
origin: "Steward 2026-11-22 on operator direction (\"Create WPs and update the campaign docs as necessary to capture the gaps you have identified\"). The exit in docs/program/10-linux-abi-completion.md §6 names two programs; PX12 describes itself as the last node before that exit, and no node delivered it. L1 Linux ABI program, Steward order."
---

# The exit of the Linux ABI program

## Objective

Every condition of `docs/program/10-linux-abi-completion.md` section 6 has a
test in CI that fails when the condition does not hold. With that the program
closes.

## Settled inputs (2026-12-26)

- **The four programs run natively beside the interpreter,** one row each:
  `line_service_native_build_matches_the_interpreter`,
  `supervisor_native_build_matches_the_interpreter`,
  `datagram_probe_native_build_matches_the_interpreter` and
  `tree_mirror_native_build_matches_the_interpreter`, in the test files
  `cat_linux_abi_exit_*`. The last two land with
  `RT-NATIVE-PLANNER-REPEATED-WORK`, whose repairs make both builds fit CI: 286
  s and 144 s of processor time (`evt_2b26nwsebkevv`).
- **The proofs exist:** `Capability.Process.Supervisor`,
  `Capability.Net.LineService`, `Capability.Net.DatagramProbe`,
  `Capability.Filesystem.TreeMirror` and `Capability.Filesystem.MirrorManifest`.
- **A defect that holds up the exit:** the native responder of `datagram_probe`
  dies after about 90 answers on the default stack.
  `RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK` repairs it and lands
  first. A service that dies after a fixed number of requests does not meet
  condition 1.
- **A limit of `tree_mirror`:** with the usual profile a native run mirrors 37
  directories, and at 38 it stops with exit 1 and no message. The message is
  `RT-NATIVE-CAPACITY-EXHAUSTED-DIAGNOSTIC`. It does not hold up the exit.

If a settled input is false on the landed base, stop and report the mismatch; do
not build around it.

## Deliverable

For each condition of section 6, the test that holds it, named in one table in
`docs/program/10-linux-abi-completion.md` section 6 by the Steward from the
handoff. Where no test holds a condition, a row that does. The conditions:

1. the four programs, native, single-threaded, event-driven, on the default 8
   MiB stack;
2. no unsafe pointer in application Ken;
3. the state machines and the path policy are proved, with no axiom of their
   own;
4. every operation is `NativeTested`, or a runtime probe says why it is not
   available;
5. an operation added without its evidence breaks the build;
6. interpreter and native observations agree for every operation that claims
   both;
7. `System.Error` carries context across files, processes and sockets;
8. a lifetime claim says `runtime-enforced` and `tested`, never `proved`.

## Acceptance

- **AC-0 (Architect).** Rule how conditions 2 and 8 are observed without
  asserting facts about repository text. If the type system already excludes an
  unsafe pointer, the row is a program that tries one and is refused.
- **AC-1.** Each condition has its test by name, and for each a mutation that
  turns that test red. A test that exists already is named, not copied.
- **AC-2.** For each of the four programs, a mutation in the native lowering of
  one host operation it uses turns its native row red.
- **AC-3.** No native row sets a stack larger than 8 MiB. CI is green.

## Stop

- A condition does not hold. Its repair is a package of its own; name the first
  error and report.
- Native and interpreter disagree on an observation, and the program is at fault
  rather than the lowering.

Checks: 3 fired: the native rows were listed from the test files, two of them
from their commits. 6 fired: section 6 has eight conditions with the paragraph
on the exit programs; which of 2 to 8 have a test is not measured.
