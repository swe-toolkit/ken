---
id: RT-NATIVE-DEFINE-CODE-TOO-LARGE-CAPACITY
title: "Cranelift's regalloc2 virtual-register ceiling refuses a function of about 2^20 values with CodegenError::CodeTooLarge, well below the 2^23 entity guard, and every Ken define site maps that error to LoweringCause::Backend, so a function past the binding native limit refuses as N0006 native.backend instead of N0002 native.capacity naming the function. Classify the define-time code-size refusal as Capacity"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOWERING-FUNCTION-CAPACITY]
blocks: []
github: null
origin: "Adversary finding evt_6tynjezk82f06 on 9a76b3166 (RT-NATIVE-LOWERING-FUNCTION-CAPACITY): spec 70 §1.2 says the family follows the underlying cause, and the node's objective promises a typed Capacity refusal naming the function past Cranelift's per-function limits. L1 Linux ABI program, native hardening. Steward-filed per COORDINATION section 2."
---

# A function too large for register allocation refuses as Capacity

## Objective

A native build whose lowered function Cranelift refuses as too large at
definition time fails with `LoweringCause::Capacity`, rendered as N0002,
naming the function, with no artifact. Every other define-time error keeps
its current Backend classification, and every program that builds today
builds unchanged.

## Settled inputs (main `9a76b3166`; anchors re-checked at release)

- **The limit that binds.** Cranelift 0.113.1 raises
  `CodegenError::CodeTooLarge` when regalloc2's virtual registers exceed
  `VReg::MAX` (`machinst/vcode.rs:1474`); on this target that is its only
  raise site. The Adversary's JIT probe with Ken's ISA flags defines a
  1,048,479-value straight-line function and refuses 1,048,480 (about
  2^20), far below `NATIVE_FUNCTION_ENTITY_LIMIT` = 2^23 (`lowering/mod.rs`
  `:7838`).
- **The misclassification.** The seven lowering define sites
  (`lowering/units.rs:8649`, `:9000`, `:11172`, `:11938`, `:13353`,
  `boundary_value_clif.rs:473`, `native_int_clif.rs:198`; Architect
  `evt_heymwd4r7vsr`) run
  `check_function_entity_capacity` and then map any `define_function` error
  to `backend_module(LoweringCause::Backend, ..)`.
- **The contract.** Spec 70 §1.2 (`70-diagnostic-codes.md:101`): the family
  follows the underlying cause. N0002 is Capacity, N0006 Backend (`:107`,
  `:111`).
- **Not a regression.** The interval refused as N0006 before the capacity
  guard landed; this node changes only the classification.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The define-error classification at the seven sites, through one shared
mapping, its refusal text and the capacity test rows. The
`NATIVE_FUNCTION_ENTITY_LIMIT` doc comment is corrected to say that it
bounds CLIF entities, not the binding native limit. No change to the 2^23
guard, lowering output, Cranelift, or spec 70.

## Acceptance

- **AC-0 (Architect, before code).** Rule how the code-size refusal is
  recognized: by matching the typed `ModuleError::Compilation(CodegenError::
  CodeTooLarge)` variant, never by rendered text. Rule whether any other
  `CodegenError` arm is also capacity, how the test reaches the refusal
  within the test budget (for example a generated function past the vreg
  ceiling on the real define path), and whether lowering Ken's guard below
  the ceiling is preferable to classifying.
- **AC-1.** A row whose largest function exceeds the vreg ceiling and stays
  under 2^23 refuses with N0002 naming the function, with empty stdout and
  no artifact. A row just under the ceiling builds and runs.
- **AC-2 (mutation).** Restore the Backend mapping: the AC-1 refusal row
  reddens on its cause, and the under-ceiling row stays green. Restore
  byte-identically.
- **AC-3.** Every touched target passes on the exact candidate by name
  (COORDINATION §12), and full-workspace CI is green.

## Stop conditions

- The classification needs a Cranelift upgrade, a fork or a vendored patch.
- Recognizing the refusal needs its rendered message text.
- Any program that builds today stops building.

Checks: 2 fired. I read the five define sites on `9a76b3166`; each maps
every define error to Backend after the entity guard. 8 fired. The
under-ceiling row separates a classification from a blanket refusal, and
AC-2 reddens on the cause, not on the exit status, which is 1 either way.
