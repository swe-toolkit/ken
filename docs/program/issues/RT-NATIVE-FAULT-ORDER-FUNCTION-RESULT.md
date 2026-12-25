---
id: RT-NATIVE-FAULT-ORDER-FUNCTION-RESULT
title: "A native call that divides and then returns a function loses its fault, and two program shapes that built before the strict fault order are refused. Decide from the callee's body and from what runs now, and restore both shapes"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-STRICT-FAULT-ORDER, RT-NATIVE-NODES-DOUBLE-PER-CONNECTION]
blocks: []
github: null
origin: "Adversary evt_33mhweam18n12 on RT-NATIVE-STRICT-FAULT-ORDER, reproduced by the Steward on ab9bf8aa5. L1b verify. Steward-framed 2026-12-23."
---

# Faults in a call that returns a function

## Objective

A native program faults where the interpreter does when a call divides and
then returns a function. Work that a program has not reached yet does not
count as a possible fault.

## Fixed inputs (main `ab9bf8aa5`)

Programs, generator and compilers: `/workspaces/ken/tmp/fault-order-gaps-probe/`.
Each is the body of `Place::Procedure` in `rt_native_strict_fault_order.rs`.

| program | shape | interpreter, divisor 0 | native, divisor 0 |
|---|---|---|---|
| `r1_let` | `let g = k d`, never read; `k` divides, then returns a lambda | fault, no output | `x`, exit 5 |
| `r1_late` | the same, `g` read after the write | fault, no output | `x`, then faults |
| `r2a` | a `match` whose arm divides only inside a later continuation | `xb`, then the fault | refused, `E0079` |
| `r2b` | `total (scale (div_int 6 d)) ..`, a partial application whose argument divides | fault, no output | refused, `N0001` |

- **`r1_let` is wrong at `f5609ac66` too**: an old gap that
  STRICT-FAULT-ORDER did not close.
- **`r2a` and `r2b` build at `f5609ac66`.** There `r2a` is right and `r2b`
  writes `x` before its fault. Both refusals are new.
- **Controls that build now:** `r2a` dividing by the literal 2, and `r2b` with
  the quotient bound by a `let` first (`r2b_let`). `r2b_let` is also right at
  divisor 0.
- **Sites, read by the Adversary in `omega_erasure.rs`.**
  - `application_arguments` takes a call for a value when the callee's type
    still has an arrow left. `k d` is one, although its body divides first.
  - `evaluation_can_fault` falls to `mentions` for a `match`, and `mentions`
    looks under lambdas.
  - For `r2b`, the argument normalizes to a `let` around the lambda, and the
    planner accepts only the lambda.
- **A partial repair fails.** Counting the lambdas at the head of the callee's
  body repairs `r1_let`. If `k` chooses its function with a `match` on the
  quotient, the program is then refused with `N0001`, "a closure cannot cross
  the boundary".

NODES-DOUBLE rewrites this code. Start from the tree that contains it, and
rerun the four programs first. If a fixed input is false there, stop and
report the mismatch.

## Deliverable

**AC-0, to the Architect before code.** One rule for when evaluating a term
can fault now, stated for calls that return functions and for `match`, and
where the kept work goes in `r2b`. Say what happens to the `match`-chosen
function. Then the repair. The kernel does not change.

## Acceptance

- **AC-1.** The four programs are rows in `rt_native_strict_fault_order.rs`,
  and each equals the interpreter at divisors 0 and 2. So does `k d` as an
  unread constructor field.
- **AC-2.** The existing rows of that file and of
  `rt_native_static_closure_argument` stay green. Reverting each site alone
  reddens a named row.
- **AC-3.** No program in `examples/` that builds natively changes its
  normalized bodies, or the handoff lists the change and its size. CI is green.

## Stop

- The function chosen by a `match` needs a closure value that crosses a
  boundary. Hand off the rest and pin that shape as a refusal.

Checks: 7 fired: the Adversary's tried repair was run on six sibling shapes
and refuses two. 8 fired: each refusal has a control that builds, and divisor
2 separates a lost fault from a program that always exits.
