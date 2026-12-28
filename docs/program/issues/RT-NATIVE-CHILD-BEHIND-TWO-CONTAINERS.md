---
id: RT-NATIVE-CHILD-BEHIND-TWO-CONTAINERS
title: "A fold over a tree whose children lie behind two containers, such as a list of labelled children, builds natively and then traps; before UNION-25 the build refused it"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
blocks: []
github: null
origin: "Adversary evt_7eqhvzmh52vhz on UNION-25 (806f68478), a regression from a refusal to a trap. Reproduced by the Steward on the UNION-27 trial 2026-12-27. Steward-framed 2026-12-27."
---

# A fold that reaches a child through two containers

## Objective

No program builds natively and then ends in a planned trap where `ken run`
gives an answer. A fold over a tree with labelled children, `List (Prod Int T)`,
builds and equals `ken run`, or the build refuses it as it did before UNION-25.

## Fixed inputs

Programs and `run.sh`:
`/workspaces/ken/tmp/adversary-scratch/child-behind-two-containers/`.

```text
data T = Leaf Int | Node (List (Prod Int T))

fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int);
    Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } }
```

| Program | Native on main `806f68478` | On `5fb93405b` |
|---|---|---|
| `list-of-pairs`, `list-of-options`, `list-of-lists`, `option-of-option` | exit 1, "planned runtime trap token" | refused, E0079 |
| `inner-empty`: the inner option is `None`, so no child is reached | the same trap | refused, E0079 |
| `control-one-container`, `control-one-pair` | equal | refused, E0079 |
| `control-result-not-used`, `control-written-out` | equal | builds, equal |

- **Also on the UNION-27 trial** `5871ec2f5`: `list-of-pairs` and `list-of-lists`
  trap with one argument and with two, and are right with none.
- **Where to look:** UNION-25 took out both refusals of a lifted slot, in
  `validate_total_computational_ih_seed_consumption`
  (`crates/ken-elaborator/src/erasure.rs`) and in `make_computational_recursor`
  (`crates/ken-runtime/src/cranelift_backend/lowering/mod.rs`). The step that puts
  the trap in is not known.
- Every container in `rt_native_fold_over_a_runtime_tree` stands directly around
  the child.
- `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` is another shape: a fold in `HostIO`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which step puts the trap in, and whether the
  repair supports the shape or refuses it. Supporting it comes first if it stays
  size S. Otherwise refuse it now, and name what support would take.
- **AC-1.** Rows for the four programs and `inner-empty`, with 0 to 3 arguments:
  equal to `ken run`, or refused with words that name the shape. The four controls
  stay equal.
- **AC-2.** One row with three containers, and one in which the two containers are a
  `Bag` of the program's own. Same rule.
- **AC-3.** If the shape is refused: a program that can reach this trap is refused
  whatever stands between the tree and the child. Say what the check reads, and
  that no fold over one container is lost.
- **Mutation.** Undoing the repair brings the trap back. CI is green.

## Stop

- The repair would hide the trap instead of the cause.

Checks: 7 fired: `list-of-pairs` and `list-of-lists` were built and run here. 9
fired: the number of containers, the use of the result and where the tree comes
from each have a control that agrees with `ken run`.
