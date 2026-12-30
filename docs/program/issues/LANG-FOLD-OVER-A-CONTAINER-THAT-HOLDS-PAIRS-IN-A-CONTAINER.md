---
id: LANG-FOLD-OVER-A-CONTAINER-THAT-HOLDS-PAIRS-IN-A-CONTAINER
title: "A fold over a tree is refused with E0060 when the tree's own container holds pairs or functions inside an option or a list"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect 2026-12-30, evt_1ng815wv2j99f, side finding of AC-0 of LANG-NATIVE-NESTED-RESULT-USED-IN-A-RUN-TIME-ARM. Rerun with controls by the Steward 2026-12-30. L1b."
---

# Pairs inside a container inside a container

## Objective

`ken check` accepts a fold over a tree whose container keeps its elements as pairs
or functions inside an option or a list.

## Fixed inputs (compiler of UNION-57)

`data T = Leaf Int | Node (Bag T)`, and `sum` matches on the field of `Mid`.

| `F` in `data Bag a = End \| Mid F (Bag a)` | `ken run` |
|---|---|
| `Option ((n : Int) × a)` (`opt_pair.ken`) | refused, E0060, "cannot infer an introduction form" |
| `List ((n : Int) × a)` (`list_pair.ken`) | refused, same words |
| `Option (Int → a)` (`opt_fun.ken`) | refused, same words |
| `Option (Two a)`, `Two` a data type of its own (`opt_data.ken`) | right |
| `Option a` (`opt_plain.ken`), `Option (List a)` (`opt_list.ken`) | right |

- The same pair and the same function in an `Option` directly in the node, without
  `Bag`, are right (`direct_pair.ken`, `direct_fun.ken`).
- **The result for the child does not matter:** a fold that does not read it is
  refused too (`inner_unread.ken`).
- **From reading only, not tested** (Architect): the predicate that the elaborator
  writes for the inner container is a bare λ, and the kernel cannot infer a type for
  one.
- **Not part of this:** a name for the pair type in that place (`opt_named.ken`) is
  refused earlier, by the kernel's test for positive types, K0007.
- **It fails closed.** A data type of one's own in place of the pair is the way
  round.
- Programs: `/workspaces/ken/tmp/stw-bag.AiK0/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The three refused programs of the table give the right number under `ken
  run`, each with other numbers in the parts of the pair, so that an exchange shows.
  The native build equals it, or the row states its refusal.
- **AC-2.** The programs that are right stay right, and a program whose `All` really
  does not check is still refused by the kernel: a unit row.
- **AC-3.** No change in the kernel. The elaborator gives the kernel a term that it
  can check.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The kernel would have to infer more than it does today. Then the question goes to
  the Architect before any code.

Checks: 9 fired: `opt_data.ken` and `opt_pair.ken` differ in the pair alone, and
`direct_pair.ken` in the outer container alone.
