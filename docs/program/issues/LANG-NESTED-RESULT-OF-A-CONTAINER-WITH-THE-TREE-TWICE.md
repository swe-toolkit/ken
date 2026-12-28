---
id: LANG-NESTED-RESULT-OF-A-CONTAINER-WITH-THE-TREE-TWICE
title: "ken check refuses `recursive result for` a component of a container that holds the tree in two type parameters, such as Node (Prod T T): E0016 StructuralResultOutOfScope"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_wxsftkyg6nj4, case 2, on UNION-29 (4259bf290). Steward-framed 2026-12-28."
---

# A recursive result from a pair of trees

## Objective

`recursive result for a` works on every part of a container that holds the tree in
more than one of its type parameters, as it does for a container with one.

## Fixed inputs

```ken
data T = Leaf Int | Node (Prod T T)

fn go (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { MkProd a b ↦
    add_int (recursive result for a) (recursive result for b) } }
```

| Field of `Node` | `ken check` |
|---|---|
| `Prod T T`, `Prod T (List T)`, `Result T T` | E0016 `StructuralResultOutOfScope` |
| `Prod T Int`, `Prod (List Int) (List T)` | accepted |
| `Prod T T` with the calls `go a` and `go b` | accepted |

- Programs and `run.sh`:
  `/workspaces/ken/tmp/adversary-scratch/container-with-the-tree-in-two-parameters/`.
  The same on main after UNION-28.
- The kernel gives such a field one `All` component for each parameter, in one
  right-nested Σ (`spec/10-kernel/14-inductive.md` §3.2).
- `spec/30-surface/34-data-match.md` §3.1.1 allows the form when the method's
  telescope supplies the evidence and the result for that same field.
- **Likely place, from reading only:** `support_head`
  (`crates/ken-elaborator/src/elab.rs`) accepts only an `All` family at the head.
  Here the head is the Σ.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The three refused programs are accepted, and `ken run` gives the value
  that the form with plain calls gives.
- **AC-2.** A container with three such parameters, and one inside another
  (`Prod (Prod T T) T`), are accepted and agree as well.
- **AC-3.** A name that is not a recursive part is still refused with E0016: the
  `Int` of `Prod T Int`, and a component taken from another value.
- **AC-4.** The handoff says what a native build of the first program does. It is
  not repaired here.
- **Mutation.** Taking the first component's result for the second reddens AC-1
  with two different children. CI is green.

## Stop

- The kernel would have to change.

Checks: 4 fired: the programs were run on two compilers by the Adversary. 9 fired:
each accepted program differs from a refused one in the container alone, or in
the form of the call alone.
