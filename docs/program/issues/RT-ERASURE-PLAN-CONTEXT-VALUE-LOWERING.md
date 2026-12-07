---
id: RT-ERASURE-PLAN-CONTEXT-VALUE-LOWERING
title: "The IH plan collector visits primitive operands and retained record fields for computational-IH calls, but planned value lowering delegates both to ordinary erasure, whose recursive calls carry neither the plan nor the occurrence path, so a collected call that appears only there can leave an unbound seed. Show a Ken input that reaches it, then give value lowering one account of its executable children with plan state and occurrence paths"
status: ready
owner: runtime
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-04: compiler architecture review (docs/COMPILER-ARCHITECTURE-REVIEW-REPORT.md, sampled at ff6f0a4ba), \"create WPs for the findings\". Report finding 4. Steward-filed per COORDINATION section 2."
---

# Value erasure keeps the native plan context

## Objective

A computational-IH call collected in a primitive operand or a retained
record field consumes its seed when value lowering reaches it. The
program then builds natively with exec equal to run.

## Settled inputs (main `ff6f0a4ba`; anchors re-checked at release)

- **Producer.** The collector (`compiler_driver.rs:2165`) visits primitive
  operands and retained record fields.
- **Consumer.** Planned value lowering falls back to ordinary erasure
  (`erasure.rs:4337`). Record recursion (`:7487`) and primitive recursion
  (`:7701`) do not carry the plan or the occurrence path. The
  exactly-once check is at `:1840`.
- **Unshown.** The two traversals differ by reading; no Ken input that
  fails has been shown.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Erasure value lowering and its plan propagation, with the rows. The
independent collector, erased-field omission and the exactly-once check
stay. No kernel, surface, spec or catalog change.

## Acceptance

- **AC-0 (probe, before design).** Adapt the `Join` example in
  `nc14_data_match_lowering` (`:37`) so one recursive-result use sits in
  a primitive operand, and try a retained field as a second case. Use
  `prepare_native_target_sources` to show the producer seeds that
  occurrence and the planned consumer loses it, with the direct use and the
  unplanned route as controls. If normalization changes the shape, report
  which checked body reaches the collector. The Architect then rules the
  design on the measured failing form.
- **AC-1.** Each probe row consumes its seed, emits its marker at the
  expected occurrence, and agrees with the interpreter and a literal
  expected result. Bypassing plan propagation, or omitting a required
  seed, fails the intended assertion; restore it byte-identically.
- **AC-2.** Named `nc14_data_match_lowering` rows pass, with a native CLI
  row if the probe reaches the application route.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- AC-0 finds no input that loses a seed. Report the probe to the Steward
  instead of building the repair.
- The repair needs a runtime representation change.
