---
id: RT-NATIVE-SELF-RECURSIVE-PERFORMED-BRACKET-BODY
title: "line_service refuses native-build with E0079 performed_call_scrutinee_not_direct because run_actions recurses, as a performing call, inside the with_socket_accept bracket body, and the px10 guard refuses every self-recursive performed-call scrutinee. Lower a self-recursive performing call in a bracket body direct-style, so line_service builds with exec equal to run, and keep refusing the shapes the design cannot lower"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SUPERVISOR-PERFORMED-SCRUTINEE-DIRECT]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect SCRUTINEE-DIRECT AC-0 (evt_6w9gnyqnfm4x4) section 6: line_service's producer is a self-recursive run_actions inside a bracket body, not the R4 bracket-scrutinee producer, and it is also the supervisor's next producer. Linux ABI section 6 exit needs the network service native; operator: L1b handles every Linux ABI node that can run alongside L1. Steward-filed per COORDINATION section 2."
---

# A self-recursive performing call in a bracket body lowers natively

## Objective

`examples/line_service/line_service.ken` native-builds, and its
behaviour rows hold on the native artifact: the budget 64 `a1` exchange
replies `1 a1` on both lanes. Shapes the design cannot lower still refuse
fail-closed with a named reason.

## Settled inputs (main `c194ab23c`; anchors re-checked at release)

- **The refusal.** `refuse_performed_call_scrutinees`
  (`erasure.rs:946`) refuses a performed call left in a computational
  match scrutinee, reason `performed_call_scrutinee_not_direct`. The px10
  rows pin it (`px10_recursive_performed_call_scrutinee.rs`): p10, p5 and
  p7 refuse, and p2 and p8 keep native parity.
- **line_service.** Its first error is that E0079 at decl `run_actions`.
  The refused scrutinee holds two `CheckedRecursiveInvocation`s of
  `run_actions` inside the `with_socket_accept` bracket body
  (`line_service.ken:291`). The example is not edited: hoisting the
  recursion changes the peer-visible exchange.
- **The supervisor.** Under SCRUTINEE-DIRECT's rule 1 plus the unshipped
  rule 2, its next error is the same producer, inside the `withChild`
  bracket body.
- **A neighbouring N0003.** A recursive proc whose `host_bind`
  continuation matches the answer and recurses from two arms refuses
  N0003 `OrientedSubcontinuationPlanV1: recursive invocation occurrence
  marker was consumed twice` (repro
  `/workspaces/ken/.scratch/folded/m5_thaw_two_sites.ken`; `readAt`
  twins f17-f19 refuse, one-arm twins m6 and f20 and the `host_pure`
  twin m4 build with exec = run). The guard is
  `lowering/mod.rs:13074-13082`, on the compiler-wide
  `consumed_recursive_call_templates` set keyed `(defining_unit,
  call_template_id)`. line_service's two recursive invocations of
  `run_actions` have this shape.
- **Ruled out.** A durable closure lane across a Vis suspension (N0001).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Recut (Steward evt_1napc70dcdwaw, on Architect AC-0 evt_7w7hhbcefn17z)

This WP is the direct-style recursive-bind lowering in `performed_bind_call`
plus a typed refusal for an infeasible bracket plane. Rows: p10, p5, p7 and
r3 build with exec = run; p2 and p8 keep parity; b1 refuses typed; b1t and
b2 keep E0079; the corpus sweep. line_service is a sentinel at its base
E0079. Its native build moves to `RT-NATIVE-RECURSIVE-MARKER-TWO-ARM`,
`RT-NATIVE-CASE-SPLIT-FRAME-COMMUTE` and
`RT-NATIVE-BRACKET-RELEASE-DIRECT-CALL-CAPTURE`. The recut overrides AC-1
below where they differ.

## Scope

Erasure and, if AC-0 requires it, planner lowering for a self-recursive
performing call in a bracket body, with rows. No kernel, surface, spec,
catalog or example change.

## Acceptance

- **AC-0 (design, Architect, on the SCRUTINEE-DIRECT landed base).** Rule
  the lowering, which owner's code it touches, which px10 and bracket
  shapes keep refusing, and line_service's first error with the design in
  place, measured in a D0. Rule whether the two-arm N0003 is the same
  producer line_service reaches next. If it is, fix it here, with m5 and
  f17 as rows that build with exec = run. If it is not, it goes to its
  own WP.
- **AC-1.** line_service builds, and its interleaved, empty and overlong,
  SIGTERM, SIGINT and budget rows compare native and interpreter
  observations, including peer-visible bytes. A mutation that reverts the
  lowering returns line_service to the E0079 line; restore it
  byte-identically.
- **AC-2.** Every px10 row AC-0 keeps refusing still refuses with its
  current reason, and p2 and p8 keep parity. The `host_bind` corpus
  identity sweep from SCRUTINEE-DIRECT shows every base-building
  program's artifacts unchanged.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The design needs a kernel or surface change, a runtime representation
  change, or a durable closure lane across a Vis suspension.
- AC-0 measures line_service stopping at a further producer. It returns
  to the Steward with that line.
