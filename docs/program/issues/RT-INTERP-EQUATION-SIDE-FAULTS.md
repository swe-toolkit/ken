---
id: RT-INTERP-EQUATION-SIDE-FAULTS
title: "ken run stops with 'zero divisor' when a value is moved along an equation whose sides divide by zero, though no value computes the division. Native prints the proved answer. The sides of an equation must not fault"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-TYPE-ARGUMENT-FAULTS]
blocks: [RT-INTERP-STUCK-MATCH-IN-AN-EQUATION-SIDE, RT-INTERP-OVERFLOW-IN-AN-EQUATION-SIDE]
github: null
origin: "foundation-implementer evt_5req5y62et7cy, point 4; the Architect asked for its own node (evt_aqrdt8jcz3tr, point 5). Steward-framed 2026-12-25."
---

# The sides of an equation do not fault

## Objective

`ken run` and a native build give the same answer when a value is moved with `J`
along an equation whose two sides divide by zero.

## Fixed inputs

- **The program:** `/workspaces/ken/tmp/fi-type-arg/endpoint_only.ken`. `ken
  check` proves its answer to be 1. Native prints 1. `ken run` stops with
  `div_int has zero divisor`. No type argument in it divides by zero.
- **Cause.** `eval_j_by_endpoints` in `crates/ken-interp/src/eval.rs` evaluates
  both sides of the equation as ordinary values and compares the results.
- **The mark of `RT-INTERP-TYPE-ARGUMENT-FAULTS` alone does not repair it.** Under
  the flag both sides are stuck, with different heads: `bad a` against `six
  (two_less a)`. To compare them, definitions must be unfolded.
- The sides are part of the proof's type, so by the rule of that package they are
  not computations.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How two stuck sides are compared, and what
  happens when they do not agree. One line it must hold: two sides that differ
  never count as equal because both are stuck. Decide too whether a `J` whose
  motive ignores the side needs the comparison at all.
- **AC-1.** Rows in both lanes: `endpoint_only`; the same with a motive that uses
  the side in a type that the result is read at; and one with sides that differ
  as written but not in value.
- **AC-2.** A value argument in the moved value that divides by zero still
  faults in both lanes.
- **AC-3.** The repair taken out reddens AC-1; a comparison that takes any two
  stuck sides as equal reddens a named unit row. CI is green.

## Stop

- The comparison needs the kernel's conversion at run time.

Checks: 4 fired: the program was run in both lanes by foundation-implementer. 2
fired: the two evaluations stand at the head of `eval_j_by_endpoints`, read on
main.
