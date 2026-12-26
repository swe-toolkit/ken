---
id: RT-PAIR-UNREAD-HALF-FAULT-SKIPPED
title: "Taking one half of a written pair skips a fault in the other half. ken run does it for a constant and for a pair in place, the native build for a pair in place. Spec 42 makes such a pair strict"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [RT-INTERP-CONSTANT-EVALUATED-ONCE]
blocks: []
github: null
origin: "Architect evt_6jytcqdavq8qr, item 'the lanes disagree today', found while ruling RT-INTERP-CONSTANT-EVALUATED-ONCE. Steward-framed 2026-12-24."
---

# A fault in the half nobody reads

## Objective

A program that takes one half of a pair faults when the other half faults, in
both lanes and in every way of writing it.

## Fixed inputs

- **Rule:** `spec/40-runtime/42-evaluation.md` §2 and §3.2: the components of a
  relevant pair are evaluated strictly, and a fault counts even if its value is
  not read.
- Measured by the Architect on one compiler, with an argument of length 2:

| program | `ken run` | native |
|---|---|---|
| `const both = (div_int 1 0, 5)`, then `both.2` | answers: wrong | traps |
| `match both { (x, y) ↦ .. }` | faults | traps |
| the pair returned by a function, or bound by `let`, then `.2` | faults | traps |
| `(div_int 1 .., 5).2` written in place | answers: wrong | answers: wrong |
| `both.2` with divisor 2 | answers | answers |

- Programs: `/workspaces/ken/.scratch/arch-const2/`.
- In the interpreter it is `project_step` in `eval/machine.rs`: it evaluates only
  the selected half of a written pair.
- **The same short cut is needed elsewhere.** A pair with an `unknown` half is
  `unknown` as a whole, but its good half must still answer
  (`subset-proof-erased-only-at-omega`, part b, in
  `conformance/runtime/evaluation/seed-evaluation.md`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** How the good half of a pair with an `unknown`
  half still answers when both halves are evaluated, and which place in the
  native build drops the half.
- **AC-1.** Each row of the table, in both lanes, with a divisor of 2 as the
  control. The same for a nested pair and for `.1` with a faulting second half.
- **AC-2.** The `unknown` case answers as it does today.
- **AC-3.** Mutation in each lane: skip the unread half again; the row for that
  lane reddens. CI is green.

## Stop

- An erased proof component would be evaluated.

Checks: 2 fired: the interpreter's place is named from the Architect's reading; the
native one is not known yet and is AC-0. 8 fired: the control with divisor 2 answers
in both lanes, so the rows separate a fault from an answer.
