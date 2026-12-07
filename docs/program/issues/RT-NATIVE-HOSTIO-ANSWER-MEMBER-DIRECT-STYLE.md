---
id: RT-NATIVE-HOSTIO-ANSWER-MEMBER-DIRECT-STYLE
title: "The supervisor example checks and runs, but native-build refuses it with E0079 host_answer_member_not_performed: run_actions answers a HostIO computation, and its native emission returns the computation as data instead of performing it, so the caller would read it as its answer. Locate the cause and emit such a member direct-style, so that the supervisor builds natively and its exec equals run"
status: merged
owner: verify
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-POLYMORPHIC-INDUCTIVE-TYPE-ARGUMENT, RT-NATIVE-RECURSIVE-STATIC-CLOSURE-ARGUMENT]
blocks: []
github: null
origin: "Architect POLYMORPHIC AC-0 evt_4a102rzenyn56: once the ind_former refusal is lowered, the supervisor's first native error is E0079 host_answer_member_not_performed, which its sentinel now pins. Linux ABI §6 exit on the native lane. Operator: \"Use L1b to handle any and all nodes in the linux ABI campaign nodes that can run alongside L1.\" Steward-filed per COORDINATION section 2."
---

# A HostIO-answering member performs natively

## Objective

A Ken program in which a recursive proc answers a `HostIO` computation to
its caller, as `examples/supervisor`'s `run_actions` does, builds natively.
Its executable's exit status and stdout equal `ken run`'s. The supervisor's
transition sentinel retires.

## Settled inputs (POLYMORPHIC candidate `c41e9b902`; anchors re-checked at release)

- **The refusal, measured by Verify QA on `c41e9b902`.** `ken native-build`
  of the supervisor exits 1 with no artifacts. Its first error is
  `error[E0079] ... decl:native-program::supervise_loop
  [host_answer_member_not_performed]: decl:native-program::run_actions
  answers a HostIO computation, but its native emission is not
  direct-style`.
- **Where it is raised.** `refuse_unperformed_host_answer`
  (`crates/ken-elaborator/src/erasure.rs:4150`, cause at `:4178`) refuses a
  callee whose answer type heads at `HostIO` and is not in the
  `PerformedMemberAuthority` set. That refusal is correct and fails closed.
  The gap is that `run_actions` is not emitted as a performed member.
- **Prior art.** RT-NATIVE-NONROOT-HOSTIO-EFFECT-ANSWER
  (`crates/ken-cli/tests/rt_native_nonroot_hostio_effect_answer.rs`) admits
  a Nat-fuel walk whose taken arm performs. Its `h6` row pins this cause
  for a member with no performing argument.
- **The consumer.** `supervisor_native_build_first_error_is_e0079`
  (`crates/ken-cli/tests/linux_abi_exit_supervisor.rs:370`) pins the
  current first error. It moves, or becomes a parity row, with this WP.
- `run_actions` is at `examples/supervisor/supervisor.ken:167`. It recurses
  under `host_bind` continuations and through readiness and signal-claim
  arms. Which shape admits it, and whether readiness (L1's
  PX12-NATIVE-READINESS-PARITY) blocks the full exec row, is the AC-0
  call.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The native emission change AC-0 rules, the rows below, and the supervisor
sentinel's move to the next observation or to parity. No kernel, surface,
catalog or host change, and no new host operation.

Scope also includes per-unit ownership for the per-owner plan tables that
`run_actions@K` reaches, at least effect seats (`effects.rs:952`). The
enabler refuses these with R4 (Architect `evt_273rbwyjed4ny` §4), and R4 is
the entry point. This WP's AC-0 re-rule measures which tables
`run_actions@K` writes and frames the extension for exactly those: the raw
source owner stays provenance only, and the emitting owner is the `D@K`
unit.

## Acceptance

- **AC-0 (Architect, before code).** It rules:
  - the cause, measured on the landed base;
  - which members become direct-style, and the set's closure rule;
  - the minimal rows, each with a base twin refusing at E0079;
  - whether the supervisor reaches exec parity here or only its next
    first error, and what that error is.
  AC-0 is ruled (`evt_vc6pqxk3ey7h` §3, §4): a variable-headed HostIO
  answer is a direct-style call, admitted only where the static closure
  resolves to a lambda site lowered as a host computation. The supervisor
  reaches only its next first error. Code waits for
  RT-NATIVE-RECURSIVE-STATIC-CLOSURE-ARGUMENT to land.
- **AC-1.** Native rows with exec equal to run for the shapes AC-0 names
  (`c1_k1`, `c2_k2`, `c3_kperf`, `c4_loop`, `c7_kvis`), each with its base
  twin refusing at this cause.
- **AC-2.** The nonroot HostIO effect-answer rows and the existing native
  rows pass by name. The `h6` refusal still refuses, or moves to parity
  with AC-0's reason. The supervisor sentinel moves in the same commit.
- **AC-3.** Full-workspace CI is green on the exact candidate.

## Stop conditions

- The repair needs a kernel or surface change, or a change to a checked
  term's public shape.
- A row passes by weakening `refuse_unperformed_host_answer` rather than
  emitting the member direct-style.
- Exec and run differ on any row.
- The change collides with L1's relay or readiness paths in a way that one
  of the two cannot rebase onto.

## Symptom inventory

1. A callback type spelled through a transparent alias was unrecognized.
   The recognizer was keyed on the syntactic Pi shape of the checked formal
   type, not its checked meaning (Architect `evt_1j7jzs2x705sd`).
2. A callback admitted at the computational-scrutinee caller reaches a
   planned runtime trap on its executing branch. Keyed on the call's
   position (computational-match scrutinee) rather than the callee's
   emission lane (performed-member authority). Resolved by fail-closed
   narrowing at the first caller (Architect `evt_2sca8xfhkk8pq`).

Checks: 4 fired. I read the measured first error in Verify QA's evidence,
the refusal site at `erasure.rs:4150` on `c41e9b902`, and the prior WP's
row header; the frame does not assume the cause. 8 fired. Each AC-1 row
has a base twin that must refuse at this cause, so a passing row cannot be
a program that already built.
