---
id: RT-NATIVE-A-TEST-RUNS-AGAIN-FOR-EACH-CHILD
title: "A native fold runs the test in front of a read once more for each child. A program that ended at once can now stop with capacity exhausted"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-A-CHILD-NOBODY-READS-IS-COMPUTED]
blocks: []
github: null
origin: "Adversary evt_4mtq8yfy180qs, 2027-01-02, on UNION-103; built again and Steward-framed the same day. L1b."
---

# A test is run as often as the source runs it

## Objective

A native fold that leaves out the results nobody reads runs each test of the source
once (`spec/40-runtime/42-evaluation.md` §2: "a bound result is evaluated once and
reused").

## Fixed inputs

- **The program:** `walk` folds a node and calls a function `f` in its test. `go`
  hands in itself with less fuel. In the source each level calls `f` once.

  ```ken
  match leq_int (f (N x c)) 5 { True ↦ 0; False ↦ .. recursive result for a .. }
  ```

- **Measured** for a tree of one level with two children and fuel 24: `ken run` and
  the compiler of UNION-101 end with 29, that of UNION-103 stops with `capacity
  exhausted: invocation nodes`. The work grows as (children + 1) to the power of the
  fuel (`evt_4mtq8yfy180qs`).
- **Without a question it ends:** with a leaf that can fault, or with each result
  read once.
- **The cause:** `bind_if_read` (`omega_erasure/guarded_results.rs`) writes one
  question for each child in front of the arm, each with its own copy of the test.
  `is_test` refuses a test that reads a recursive result, since that would compute it
  again at each level. It does not see that a call of a variable can be the same
  recursion.
- **A `let` does not help:** in `named` the source binds the call once, and it is run
  three times with two children.
- **The same without such a recursion:** with eight children and a test that
  works for a while a run takes 0.330 s instead of 0.037 s, and its object is
  31 % larger (`wide 8`, the Adversary's numbers).
- **Programs:** `/workspaces/ken/tmp/stw-testagain.ptBF/` (`gen.py KIND N`,
  `wide.py`), with kinds `plain`, `named`, `record`, `through`, `fault`, `once`.

## Acceptance

- **AC-0 (Architect).** Where the answer of a test is kept, so that the
  questions of all children and the arm itself share it; or which tests get no
  question. No list of the calls that can recur: a function reached through a
  parameter, a record or another function counts too.
- **AC-1.** `plain`, `named`, `record` and `through` end with the answer of `ken run`
  for 1 to 4 children and fuel 24. They are rows.
- **AC-2.** `wide 8` takes at most 1.5 times the processor time that it takes
  with the compiler of UNION-101, and its object is at most a tenth larger.
- **AC-3.** Each row of `rt_native_child_that_nobody_reads` stays green: a
  result that nobody reads is still not computed there. If a program of that
  file loses the form, the handoff names it and the Architect judges it.
- **No program that builds today is refused.** CI is green.

## Stop

- A test would have to be evaluated on a run on which the source does not reach it.

Checks: 4 fired: `plain`, `named` and `fault` with two children were built with the
compiler of UNION-103, `plain` with that of UNION-101, and run with fuel 9, 10 and
24. 7 fired: the control `fault` ends on UNION-103.
