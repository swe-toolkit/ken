---
id: LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN
title: "Ordinary code is refused natively: a fold over a tree whose children stand two by two in the pairs of a list"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM]
blocks: [LANG-NATIVE-FOLD-WHOSE-ANSWER-CARRIES-A-PROOF, LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT, LANG-NATIVE-WRITTEN-OUT-PAIR-WITH-A-RUN-TIME-CHILD]
github: null
origin: "Named by foundation-implementer in LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM; foundation-qa asked for a tracked successor (evt_4beavcywgv7a6). Measured and Steward-framed 2026-12-30. L3."
---

# A pair that holds two children

## Objective

A fold over a tree whose children stand two by two in the pairs of a list builds
natively and gives the answer of `ken run`. A binary tree with several branches per
node, and a map whose keys and values are both trees, have this form.

## Fixed inputs

```ken
data P = Le Int | Br (List ((x : P) × P))

fn go (t : P) : Int = match t { Le k ↦ k; Br c ↦ match c { Nil ↦ 0; Cons p more ↦
  add_int (add_int ((recursive result for p).1)
    (mul_int 2 ((recursive result for p).2))) (recursive result for more) } }
```

- `ken check` accepts it and `ken run` answers rightly. The native build refuses it
  with E0074, "target closure is missing required nested_lifted_ih_use metadata".
- Refused as well: only one of the two results read; `(xs : List T) × T` and
  `(x : T) × List T`, where one part is a list of children.
- `data P = Le Int | Br P P`, the same tree without the list, builds and is right.
- `LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM` states the way from a pair to
  its only child, `child_of_ih_slot`, and refuses a pair with more than one. Its row
  `the_result_for_a_pair_with_more_than_one_child_does_not_build` holds three of the
  programs above.
- Programs `two_ch`, `two_first`, `plain` and `b.sh NAME...`:
  `/workspaces/ken/tmp/stw-loopfold.1mqK/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the native build keeps for a pair with two
  results, and how a projection of `recursive result for p` finds its part.
- **AC-1.** The four forms above build and equal `ken run` for 0, 1 and 2 arguments,
  with different numbers in every child. Rows also for both children read twice, for
  a pair inside a pair, and for a proof between the two children.
- **AC-2.** `(recursive result for p)` handed whole to a function builds, or is
  refused by name.
- **Mutation.** The two parts exchanged turns AC-1 red. CI is green.

## Stop

- The results of the children would have to be computed when nobody reads them, and
  that changes an answer. Amended 2026-12-30: a fault in a result that nobody reads
  may stay out for now; `LANG-NATIVE-UNREAD-CHILD-RESULT-HIDES-A-FAULT` repairs it.

Checks: 7 fired: `two_ch` and `two_first` were refused and `plain` was right, on one
compiler. 3 fired: the issue files were searched for `nested_lifted_ih_use`; none
covers two children.
