---
id: SPEC-UNREAD-FAULT-OBSERVABILITY
title: "When a program divides by zero and never reads the result, the interpreter stops with a fault and the native program finishes normally. The spec does not say which is right. Decide it, and pin the answer with a conformance case"
status: ready
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_6699g5p9ekhpm, point 4 and successor B (thr_75shgpv7p1jbj), measured on the native div_int and mod_int WP. Serves L1b. Steward-framed 2026-12-22."
---

# Is a fault in an unread computation observable?

## Objective

The spec states whether a runtime fault in a strict position whose result
nobody reads is part of a program's observable behaviour, so that the
interpreter and the native backend can be held to one answer.

## Settled inputs

- **The measured difference.** For a division by zero whose result is
  unused, `ken run` exits 101 and the native program returns normally. The
  Architect measured an unused `let`, function argument and constructor
  field, and an unused `let` in a recursive function. Each value that is
  read agrees between the two.
- **The cause.** `compiler_driver.rs` normalizes executable bodies before
  lowering, and that substitutes unused bindings away. Division is not
  special; it is the first native primitive found that can fault there.
- **What the spec says now.** `42 §2` makes `let` bindings, arguments and
  constructor fields strict, and justifies the choice by totality: with no
  divergence, order is not observable. `45 §4` compares values only and lets
  the backend reorder independent subterms. `18a §5.2` says a zero divisor
  is a runtime obligation that faults and never returns a value. None of
  them considers a fault whose result is unread.

## Deliverable

One rule in `42 §2`, with `45 §4` made consistent, that says either:

- **observable:** a fault in an evaluated strict position ends the program
  in every lane, so a backend may not drop the computation; or
- **not observable:** a backend may drop an unread computation that would
  fault, and the text says why this is sound beside `18a §5.2`.

The rule covers every runtime fault that a strict position can raise, not
only division. State what it means when two independent subterms both fault.
Decide on `docs/PRINCIPLES.md` and the settled strict-evaluation decision
(`OQ-eval-order`), not on which lane is cheaper to change.

## Acceptance

- **AC-1.** A conformance case under `conformance/runtime/` runs a division by
  zero with an unread result and states the required outcome in each lane.
  Its twin reads the result. The two expected outcomes follow from the rule
  alone.
- **AC-2.** The Architect's vote confirms that the rule can be built. If the
  answer is "observable", the handoff names the native repair site; the
  Steward frames that repair.

## Stop conditions

- The rule would change a value that either lane returns today, or would
  reverse `OQ-eval-order`: stop to the Steward.
