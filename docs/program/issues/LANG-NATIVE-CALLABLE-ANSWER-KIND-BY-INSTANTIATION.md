---
id: LANG-NATIVE-CALLABLE-ANSWER-KIND-BY-INSTANTIATION
title: "A carried recursor whose Nat or Bool answer is spelled through an applied alias (Id Nat) or a codomain variable instantiated at Nat native-builds and traps with a malformed ExitCode. Carry the instantiated answer kind so it runs with exec = run"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CALLABLE-ANSWER-KIND-THROUGH-ALIASES]
blocks: []
github: null
origin: "Architect residual evt_4f9tp0h9e3ejb on LANG-NATIVE-CALLABLE-ANSWER-KIND-THROUGH-ALIASES; measured by verify-implementer evt_1r3xaq94hr340. Steward-framed, 2026-12-14."
---

# Callable answer kind by instantiation

## Objective

A carried recursor whose codomain has a scalar meaning only after
instantiation native-builds with exec = run instead of trapping with
"ken native trap: entrypoint returned a malformed ExitCode".

## Settled inputs

- **Trigger (measured on the ANSWER-KIND-THROUGH-ALIASES candidate
  `7b9b306c8`).** The `w1s` fixture with
  `const Id (a : Type) : Type = a` and `fn f (m : M) : Id Nat`: `ken run`
  exits 10/11 on 0/1 arguments, native exits 1/1 (trap).
- **Second shape (Architect, unmeasured).** A polymorphic codomain
  variable, `(a : Type) -> ... -> a`, instantiated at Nat.
- **Mechanism (Architect `evt_4f9tp0h9e3ejb`).** The answer kind is a
  property of the instantiation, which neither the join-plan producer
  (`record_invocation_return`, erasure.rs) nor the lowering fallback
  carries. The callable mints no answer site and reads the root's
  ExitCode site.
- **Rejected backstop.** A refusal keyed on "resolved head is a
  non-rigid constant" also catches every recursive HostIO declaration
  (`fn HostIO`, prelude.rs:3160), which rides the root site correctly
  today.

Treat anchors as perishable; if a fixed input is false on the landed
base, stop and report.

## Deliverable

The authority that knows a callable's instantiated codomain records its
answer kind, so both shapes mint the right answer site. Where the
authority cannot decide, the build refuses rather than trapping.

## Acceptance

- **AC-0 (Architect).** Name the authority and the repair site. Rule
  whether the polymorphic-variable shape is in scope or measured as a
  stop.
- **AC-1.** The `Id Nat` row, committed to
  `rt_native_carried_recursive_scrutinee`, native-builds with exec =
  run on both argument counts (10/11). The polymorphic row too if AC-0
  puts it in scope.
- **AC-2.** Mutation: drop the instantiated lookup; the AC-1 rows
  redden (trap or refusal), then restore green.
- **AC-3.** Existing `rt_native_carried_recursive_scrutinee` rows and
  the HostIO recursive rows keep exec = run. Full CI green on the exact
  candidate.

## Stop conditions

- The repair needs a lowering-side type authority the Architect has not
  ruled: report it; do not add one.
