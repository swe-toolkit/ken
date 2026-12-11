---
id: RT-NATIVE-CLOSURE-ARGUMENT-SPECIALIZATION-PLAN-OWNERSHIP
title: "Once RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT lands, line_service refuses because run_actions owns its boundary-continuation result proof per declaration and the closure-argument specializations that replace run_actions do not. Make each specialization own the proof of the declaration it replaces, so line_service reaches its next first error"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT]
blocks: [RT-NATIVE-CLOSURE-ARGUMENT-RESPONSE-FAMILY-OWNERSHIP]
github: null
origin: "Architect ruling evt_7p334sx41gtsh (LSCA QA block evt_34bd5t8z5255v upheld; LSCA §1b entry 1), item 5: successor framed by the Steward, sized by the Architect at AC-0. Steward L1 runway, 2026-12-10."
---

# Closure-argument specializations own their declaration's plan

## Objective

`examples/line_service/line_service.ken` gets past the closure-argument
plan-ownership refusal in native-build. The LSCA sentinel
`line_service_native_build_refuses_closure_argument_owned_plan`
(`cat_linux_abi_exit_network_service.rs:422` at `cf1d2ad39`) moves to the
program's next first error, or is replaced by a build once nothing else
refuses.
The supervisor sentinel
`supervisor_native_build_refuses_closure_argument_owned_plan`
(`cat_linux_abi_exit_supervisor.rs`, LSCA r3 `08b02c61e`) shares
`run_actions` and stands at the same refusal; it moves with line_service.

## Settled inputs (LSCA candidate `cf1d2ad39`; re-check on LSCA landed)

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

- **The wall.** With LSCA's capture arm, line_service refuses with
  ClosureArgument "an occurrence in decl:native-program::run_actions has a
  plan owned per declaration, which a closure-argument specialization does
  not own" (`closure_arguments.rs:819`, raised in boundary-continuation
  result authorization). `run_actions` owns its boundary-continuation
  result proof per declaration; the closure-argument specializations
  replace `run_actions` and own none of it (LSCA §1b entry 1).
- **Known walls behind it** (Architect `evt_7p334sx41gtsh`): the internal
  N0003 "a retained result-closure proof has no unique exact static-body
  call edge" (`aggregates.rs:10921`), which LSCA's early owner refusal
  currently shadows; then the returned-Vis N0002 (`returned_vis.rs`,
  `next MkUnit` in `close_live`), unless LSCA's arm already covers it.
- **Base.** Implementation branches from LSCA as landed (LSCA lands
  before NONTAIL).

## Deliverable

The per-declaration owner keys of a replaced declaration's
boundary-continuation result proof are issued under the closure-argument
specialization that replaces it, so result authorization finds an owner.
The early owner refusal stays for any declaration whose proof still has no
specialization owner. The design (owner kind, which fact families move,
fan-in) is the Architect's at AC-0.

## Acceptance

- **AC-0 (D0, Architect, before code).** The owner-keyed fact families
  the proof uses, the specialization owner that receives them, and the
  size. Whether N0003 is the same mechanism or a further wall.
- **AC-1.** line_service builds with exec = run on the existing behaviour
  rows, or refuses with a named product refusal at its next first error
  past the plan-ownership refusal; the supervisor sentinel likewise. An
  internal invariant text does not satisfy AC-1. Reverting the ownership
  change returns both sentinels to the LSCA plan-ownership text; restore
  byte-identically.
- **AC-2.** Touched targets pass by name; the closure-argument rows that
  LSCA keeps refusing still refuse with their LSCA texts. Full CI green.

## Adopted ruling: recut into three slices (binding over the text above)

Architect `evt_3vhr0r39fw5m` upheld P0's STOP (`evt_5mg9eqexc8e9j`). Five
plan families outside the continuation plane, and the proofs of owners
replaced only by CapturingClosure-scope specializations, are keyed on an
owner that is never emitted. Total size XL, T1. This node is **slice 1**;
slices 2 and 3 are `RT-NATIVE-CLOSURE-ARGUMENT-RESPONSE-FAMILY-OWNERSHIP`
and `RT-NATIVE-CLOSURE-ARGUMENT-AGGREGATE-FAMILY-OWNERSHIP`.

- **Slice 1 deliverable.** `closure_argument_replacements(O)`, every S
  with `S.original_owner == O` across both the Declaration and
  CapturingClosure scopes, as the only enumerator every family issuer and
  the validator read. `ContinuationEmissionOwner::ClosureArgument(S)` for
  any scope, with a named-refusal arm at every exhaustive match; raw
  `PredeclaredFunctionId` families take it through `raw()`. The validator
  law, the continuation families re-issued once per S (owner
  `ClosureArgument(S)`, O kept as provenance, never shared), and proof
  authorization per (proof, S) over both scopes.
- **Validator law.** A `Predeclared(O)` record with O excluded refuses
  with the LSCA text. A `ClosureArgument(S)` record is admitted only if S
  is in `replacements(provenance O)`. A family not yet re-issued keeps
  refusing by name.
- **Slice 1 acceptance (replaces AC-1).** A unit-level pin proves the
  continuation re-issue per S; reverting the re-issue reddens it. Both
  sentinels keep the LSCA text, now raised from a response or aggregate
  family. AC-2 stands. The frame's AC-1 moves to slice 3.

## Stop conditions

- A kernel, surface, runtime representation or durable plan byte change
  is needed.
- The proof cannot be owned by a specialization without casting a
  specialization body to a `PredeclaredFunctionId`.

Checks: 4 fired: the refusal text and site exist at `cf1d2ad39`
(`closure_arguments.rs:819`), and so does the N0003 text
(`aggregates.rs:10921`).
