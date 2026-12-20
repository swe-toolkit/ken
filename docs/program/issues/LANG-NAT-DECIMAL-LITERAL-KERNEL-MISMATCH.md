---
id: LANG-NAT-DECIMAL-LITERAL-KERNEL-MISMATCH
title: "A bare integer literal at expected type Nat passes elaboration and is then rejected by the kernel with an internal TypeMismatch. Either elaborate it at Nat per 35 §4's expected-type override or refuse it as a surface error"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Ergo finding evt_dm4m65tq84dk (APP-COREUTILS-SLEEP), triaged by language-leader evt_4a453rhk8rppw; Steward repro 2026-12-20 with the ken binary at 4a015087a. L1b language queue after LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE. Steward-framed 2026-12-20."
---

# A Nat-typed integer literal reaches the kernel ill-typed

## Objective

A literal in a typed position elaborates at the expected type (`35 §4`,
expected-type override), or it fails with a surface diagnostic. It must not
pass elaboration and fail in the kernel.

## Fixed inputs

Measured with the ken binary built at 4a015087a, on a scratch module:

| source | result |
|---|---|
| `const nine_places : Nat = (9 : Nat)` | `KernelRejected { error: TypeMismatch { expected: Dg70, found: g6 } }` |
| `const nine_places : Nat = 9` | same |
| `fn nine (u : Nat) : Nat = 9` | same |
| `const z : Nat = Zero` | accepted |
| `const i : Int = 9` | accepted |

## Deliverable

At AC-0, the Architect rules which outcome `35 §4` requires for `Nat`. `Nat`
is the unary inductive, not a row of the §4.1 table. The outcome is either
elaboration to `Suc`/`Zero` or a named elaboration refusal. The language
ring implements the ruling at the point where the literal takes its expected
type.

## Acceptance

- **AC-1.** Each row above gives the ruled outcome through the same command.
  None gives `KernelRejected`. The `Zero` and `Int` rows are unchanged.
- **AC-2.** Reverting the repair brings back `KernelRejected` on the first
  row (a named test asserts the absence of `KernelRejected`, not message
  text).
- **AC-3.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if the mismatch also occurs at another inductive expected
type, since that would widen the repair beyond `Nat`.

Checks: 4 fired: re-ran all five rows at 4a015087a in scratch (natlit/),
with the results as tabled.
