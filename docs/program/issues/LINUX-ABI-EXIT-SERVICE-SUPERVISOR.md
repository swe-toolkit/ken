---
id: LINUX-ABI-EXIT-SERVICE-SUPERVISOR
title: "The Linux ABI program ends when its four exit programs run natively with the interpreter's observations and every condition of program section 6 has a named test. The four programs build and match; this package proves the remaining conditions and closes the program"
status: merged
owner: verify
size: M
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
  `cat_linux_abi_exit_*`. All four run in CI since
  `29b707f86`.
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

- **AC-0, ruled: `evt_4s8bxnfssxaaf`.** The ruling names the tests that exist and
  the mutation for each new row. In short:

| Condition | Held today by | New row |
|---|---|---|
| 1 | the four native rows | while a native service waits for its next request, `/proc/<pid>/task` has one entry and its processor time does not grow; mutation: the wait returns at once |
| 2 | `lang_qualified_constructor_privacy`, for a forged handle | a program that uses the result of `foreign strlen` is refused by `native-build` and ends `ken run` with `X0002`; a control that declares and never uses it runs |
| 3 | a test for each of the five packages that compares the trusted base before and after loading | none |
| 4 | `imported_catalog_partition_is_exact_and_closed`, which shows that the label is complete, not that it is true | see 5 and 6 |
| 5, 6 | all 75 operations have a test that compares both lanes (`evt_13h16kkc6sbaz`), but nothing breaks when a new one has none: it can be labelled `NativeTested` without a native run | `cat_every_host_operation_runs_natively`, AC-0b |
| 7 | `px9_system_error_classification`, for the type | two: a file error and a process error that came from the host are turned into a `System.Error` by a running program on both lanes; sockets have `w1_carried_wrong_grant_takes_denied_arm` |
| 8 | the rows named in the ruling | the export of each of the four programs has exactly one `resource-lifetime` entry, with status `delegated` |

- **AC-0b, ruled: `evt_6eeqzgwm2qsbx`,** after the list `evt_13h16kkc6sbaz`. The new
  file `crates/ken-cli/tests/cat_every_host_operation_runs_natively.rs` matches on
  all operations without a `_` arm and gives each a program. A test runs each
  program on both lanes and requires every operation given to it, with the outcome
  `Success`, in the record of the native run. The ruling has the code, the rules for
  the programs and when to come back. Its mutations: one arm removed does not
  compile (`E0004`); `FsSync` given to the console program turns the console test
  red; a file left open turns the test with `ResourceRelease` red.
- **AC-0c.** The two rows for `System.Error` start from
  `/workspaces/ken/.scratch/arch-exit8/se/`, which run on both lanes. Mutation:
  `file_error_to_system` gives no resource; the same for the process row.
- **AC-1.** Each condition has its test by name, and for each a mutation that
  turns that test red. A test that exists already is named, not copied.
- **AC-2.** For each of the four programs, a mutation in the native lowering of
  one host operation it uses turns its native row red.
- **AC-3.** No native row sets a stack larger than 8 MiB. CI is green.

## Stop

- An operation that no program can perform natively with `Success`, or one missing
  from the record of a program that ends with 0 on both lanes: to the Architect.
- The new file needs more than five minutes of processor time.
- One of the four programs has no checked export. That goes to the Architect.
- A condition does not hold. Its repair is a package of its own; name the first
  error and report.
- Native and interpreter disagree on an observation, and the program is at fault
  rather than the lowering.

Checks: 3 fired: the native rows were listed from the test files, two of them
from their commits. 6 fired: section 6 has eight conditions with the paragraph
on the exit programs; which of 2 to 8 have a test is not measured.
