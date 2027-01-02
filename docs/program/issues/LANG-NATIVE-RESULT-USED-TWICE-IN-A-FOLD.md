---
id: LANG-NATIVE-RESULT-USED-TWICE-IN-A-FOLD
title: "The maximum over a written-out node with two children made at run time is refused natively: a fold uses one recursive result twice, and the compiler calls the slot stale (E0079)"
status: closed
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
blocks: []
github: null
origin: "Adversary evt_6je37nbky76np, case 2, on UNION-25 (806f68478). Reproduced by the Steward on the UNION-27 trial 2026-12-27. Steward-framed 2026-12-27."
---

# A recursive result that is used twice

## Objective

A fold whose arm uses a recursive result more than once, such as a maximum, builds
natively over a node that is written out and has children made at run time.

## Fixed inputs

Programs and `run.sh`:
`/workspaces/ken/tmp/adversary-scratch/max-over-two-run-time-children/`.

| Program | Native |
|---|---|
| `max-two`: `top (Node 0 [deep n, deep n])`, `max (recursive result for x) (recursive result for rest)` | refused |
| `sum-two`: the sum in place of the maximum | equal |
| `max-one`: one such child | equal |
| `max-two-known`: both children known at build time | equal |
| `max-built-by-a-loop`: the same list, built by a loop | equal |

- **The refusal** is E0079, `checked_computational_ih_slot_mismatch`:
  "constructor/recursive-position binding is stale: checked ctor:…List::Cons
  position 0, erased ctor:…List::Cons position 0"
  (`consume_computational_ih_slots`, `crates/ken-elaborator/src/erasure.rs`).
- Both sides of the message are the same. The field that differs, the target, is
  not printed.
- `add_int x (add_int x rest)` is refused in the same way, so the comparison does
  not matter. It is refused when both results are used and at least one of them is
  used twice; one result used twice without the other builds
  (`evt_14zjhe2gwxycm`).
- **A second program with the same text,** outside a fold (`bound-once`; programs
  and `run.sh` in
  `/workspaces/ken/tmp/adversary-scratch/one-fold-answer-in-two-arms/`, Adversary
  `evt_4ha6gx86wznd6`). A `let` names a fold's answer, a match uses it in both
  arms, and a second fold decides the match:

```text
let whole : Bytes = text t in
match leq_int (leaves t) 2 { True ↦ whole; False ↦ bytes_concat whole b" (long)" }
```

  It builds with the fold written out in each arm, with the answer used in one arm
  only, and with a match that no second fold decides. Whether the cause is the
  same is not checked.
- **A third program, with another code** (Adversary `evt_wxsftkyg6nj4`; programs and
  `run.sh` in
  `/workspaces/ken/tmp/adversary-scratch/depth-of-two-optional-children/`). `depth`
  over `data T = Leaf | Node (Option T) (Option T)`, one more than the larger of the
  two children's depths, is refused with E0079
  `checked_computational_ih_call_mismatch`, "computational IH call slot/arity
  binding is stale", also for a tree that a loop builds. The sum in place of the
  larger, one optional child, `Node T T` and a list of children are equal. Whether
  the cause is the same is not checked.
- It was refused before UNION-25 too. It is never a wrong answer.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Say whether `max-two`, `bound-once` and `depth` have one cause, and take
  the repair to the Architect before code. One that has another cause comes back to
  the Steward as a package of its own.
- **AC-1.** `max-two` and the form with `add_int x (add_int x rest)` equal
  `ken run` for 0 to 3 arguments, and so does a node with three such children. The
  four neighbours still do. With one cause, `bound-once`,
  `bound-once-other-order`, `depth` and `one-answer-twice` equal `ken run` too.
- **AC-2.** The recursive result is computed once for each child: a row counts the
  work, or shows the time for a tree 20 deep.
- **AC-3.** The message prints the field that differs.
- **Mutation.** The repair undone brings the refusal back. CI is green.

## Stop

- The recursive result would be computed once for each use.

Checks: 7 fired: `max-two` was built and refused here with these words. 9 fired:
the number of children, when they are known, how the list is built and how often
the result is used each have a program that differs in it alone.

## Closed 2027-01-02

The programs of this issue build with the compiler of UNION-97 and equal `ken run`
for zero to three operands. Only `one-answer-twice` was not found again.
