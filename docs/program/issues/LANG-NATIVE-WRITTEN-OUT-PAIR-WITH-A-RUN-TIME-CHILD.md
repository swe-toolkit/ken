---
id: LANG-NATIVE-WRITTEN-OUT-PAIR-WITH-A-RUN-TIME-CHILD
title: "Ordinary code is refused natively: a fold reads both results of a pair that is written out, and one of its children is known only at run time"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN]
blocks: []
github: null
origin: "Question (b) of LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN (evt_wa35d7xv8ke6), left out by the Architect (evt_1g757qm0y8gtk). Measured and Steward-framed 2026-12-30. L3."
---

# A written-out pair with a run-time child

## Objective

A fold that reads both results of a pair of children builds natively and equals `ken
run` when the pair is written out in the program and one child is known only while
the program runs.

## Fixed inputs

```ken
data T = Leaf Int | Node (List ((x : T) × T))

fn both (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p more ↦ add_int (recursive result for p).1 (recursive result for p).2 } }

fn one_leaf (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc _ ↦ Leaf 2 }

both (Node (Cons ((x : T) × T) (one_leaf n, Leaf 5) (Nil ((x : T) × T))))
```

`n` is the number of arguments. All programs were run with 0, 1 and 2 arguments, on
the base of that package (`3c150939f`) and on its prototype. Programs and
`b.sh p3 NAME`: `/workspaces/ken/tmp/stw-knownpair.xDW4/`.

| Program | Native, both compilers |
|---|---|
| `min_both`, above; `r_both`, `r_second`: the run-time child is a tree, first or second | refused |
| `r_let`: the pair is a `let`; `r_both_two`: a function makes the pair | refused |
| `both`, `two_nodes`, `typed`: every child is a written-out node or leaf | right |
| `r_num_both`: a number and a run-time child | right |
| `m_both`, `rec_both`: both parts of a pair that a match or a recursive function answers | right |

- **`r_one`,** the same with one result read, is right on the prototype.
- **The refusal** is E0065: "checked Ω erasure plan for decl:native-program::main
  failed: Ω erasure eliminator method 0: cannot infer an introduction form
  (λ/pair/refl/quotient class/truncation) without an expected type".
- The cause is not established.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Where the pair without a type comes from, and
  whether the term or the erasure plan is repaired.
- **AC-1.** The five refused programs build and equal `ken run` for 0, 1 and 2
  arguments, with different numbers in every child.
- **AC-2.** The programs that are right today keep their objects.
- **Mutation.** Without the repair AC-1 is red with E0065. CI is green.

## Stop

- The repair would accept a term whose type nobody states.

Checks: 7 fired: 22 programs were built on two compilers; the table holds what
separates them. 3 fired: the issue files were searched for E0065; the two that name
it are about `let` and about recursive premises.
