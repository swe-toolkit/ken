---
id: LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT
title: "A native fold over a container leaves out a fault in a child's result that nobody reads, and ken run reports it"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-RESULT-SHARED, LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN]
blocks: [RT-NATIVE-CHILDREN-RESULTS-SHARED, LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN, LANG-NATIVE-RESULT-WRITTEN-AT-EACH-READ-GROWS-THE-BUILD]
github: null
origin: "Architect evt_1g757qm0y8gtk, on a measurement of foundation-implementer (evt_wa35d7xv8ke6). Steward-framed 2026-12-30. L1b."
---

# One answer for a fault that nobody reads

## Objective

A native program and `ken run` agree on whether a fold over a container ends with a
fault when the fault lies in a child's result that the arm does not read.

## Fixed inputs

`Leaf k` answers `div_int 12 k`, and one child is `Leaf 0`. The programs are in
`/workspaces/ken/tmp/fi-pair-ev/p/`.

| Program | Native | `ken run` |
|---|---|---|
| `fl_more_unread`: a list of trees, the result for the rest is not read | answers | fault |
| `f1_unread`: `(n : Int) × T`, the pair's result is not read | answers | fault |
| `fault_second`: two children in a pair, only the good one is read | answers | fault |
| control `fd_unread`: `Node T T`, one recursive call is not written | answers | answers |

- **By `spec/40-runtime/42` §3.3** a result is left out only if its variable does not
  occur in the method. For a container that variable stands for the whole field, so
  `ken run` is right. §2 adds that a fault in a strict position is seen even when the
  value is unread.
- The value that the native program answers is the right one.
- Native computes a nested result again at each read. Computing the unread ones too,
  without sharing, would multiply the work at every level. Therefore this waits for
  `RT-NATIVE-RECURSIVE-RESULT-SHARED`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect, and the Spec vote if `spec/` changes), before code.** One of two
  ways: native computes these results; or each child's result counts for itself in
  42 §3.3, and `ken run` follows.
  **Ruled (`evt_3gq440yggpy6n`):** a child's result is evaluated where it is read, as
  a call of the fold on that child would be. 42 §3.3 changes, `ken run` follows, and
  native changes in two places. The ruling's rows and mutations are part of AC-1.
- **AC-1.** The three programs and the control end alike in both lanes, for 0, 1 and
  2 arguments. If the rule changes, a conformance case states it.
- **AC-2.** The work of a fold over a list of 1,000 trees stays linear in both lanes.
- **Mutation.** The old behaviour of the lane that changes turns AC-1 red. CI is
  green.

## Stop

- A program that ends without a fault in both lanes today would fault.

Checks: 7 fired: the four programs were run in both lanes by foundation-implementer.
1 fired: the reading of 42 §3.3 is the Architect's; the paragraph was read again for
this frame.
