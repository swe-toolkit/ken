---
id: CAT-JSON-NATURAL-DIGITS-DEPTH
title: "JsonMembers.natural_digits spells a unary Nat by walking every Suc cell, and on the pre-RT-INTERP evaluator spelling 10000 through `ken run` exhausts the native stack (C0023). Pin that a kv_service-sized version spells on the fixed evaluator with one test-only consumer row of RT-INTERP-CONSTANT-STACK-RECURSION"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [RT-INTERP-CONSTANT-STACK-RECURSION, SPEC-DATA-JSON-BODY-ENCODE]
blocks: []
github: null
origin: "Architect residual evt_4xshfwjm47h1r on SPEC-DATA-JSON-BODY-ENCODE AC-2; Architect AC-0 evt_4s5qb092nar1k recut it to a test-only consumer row (no catalog or spec change). Steward-framed."
---

# Large-version spelling on the fixed evaluator

## Objective

A pinned row shows that `natural_digits` spells a kv_service-sized version
through the `ken` binary on its own product stack. The row stays red on
the evaluator that predates RT-INTERP.

## Settled inputs (Architect AC-0 `evt_4s5qb092nar1k`)

- At runtime a Nat is a chain of `Suc` cells, so any spelling walks n
  cells. No catalog rewrite reaches constant depth, and RT-INTERP's AC-0
  rejected per-function rewrites for this class. Neither JsonMembers nor
  §71 changes, and there is no Spec child.
- Measured with `ken run` and `RUST_MIN_STACK` unset:

  | n | RT-INTERP tip `f21041db7` | base `da391981b` |
  |---|---|---|
  | 1000 | match | match |
  | 10000 | match (8.7 s) | C0023 |

  n = 1000 does not separate the two evaluators, so the row value is 10000.

## Deliverable

One ken-cli row, test-only, on main after RT-INTERP and ENCODE AC-2 land.

## Acceptance

- **A1:** the row runs a program through the `ken` binary. The program
  computes `natural_digits n` at n = 10000, built as `mul hundred
  hundred`, and compares it with the literal octets `10000` using
  `list_eq Octet octet_eq`. `RUST_MIN_STACK` is unset and the harness has
  no `Builder::stack_size`; the CLI worker is the stack under test. It is a
  runtime row, not a load-time `Refl`. A control with the wrong literal
  `1000` reports a mismatch.
- **A2:** in a scratch tree with RT-INTERP's evaluator changes reverted,
  the A1 row fails with C0023. Restore the tree afterwards. Reverting
  `decimal_of` instead is not evidence, because the fix leaves
  `decimal_of` unchanged.

## Out of scope

Spelling time, which is about 2.5 s of debug interpreter time at 10000.
Also out of scope is the unary version carrier: storage, comparison and
spelling are each O(n) per reply. A switch to a binary carrier would be a
separate decision with its own Spec child, prompted by time and not by
stack.

## Stop

Hand back if A1 fails on main after RT-INTERP lands, or if A2 does not
reproduce C0023.
