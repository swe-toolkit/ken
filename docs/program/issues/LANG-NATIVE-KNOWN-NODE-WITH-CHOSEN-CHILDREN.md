---
id: LANG-NATIVE-KNOWN-NODE-WITH-CHOSEN-CHILDREN
title: "Ordinary code is refused natively: a fold over a node that is written out and whose list of children is chosen while the program runs"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHILDREN-CHOSEN-AT-RUN-TIME]
blocks: [LANG-NATIVE-COMPUTED-NUMBER-UNDER-A-CHOSEN-LIST]
github: null
origin: "Cause (B) of LANG-NATIVE-CHILDREN-CHOSEN-AT-RUN-TIME, separated by foundation-implementer (evt_2gp8j439zb0t8); the Architect gave its rule (evt_4bpam8w03jkm5, section 5). Steward-framed 2026-12-30. L3."
---

# A known node with chosen children

## Objective

A fold over a node that stands written out in the program, with children that a
`match` chooses while the program runs, builds natively and gives the answer of `ken
run`.

## Fixed inputs (compiler of main at UNION-62)

```ken
data T = Leaf Int | Node (List T)

fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p more ↦ add_int (recursive result for p)
    (mul_int 2 (recursive result for more)) } }

fn deep (n : Nat) : T = Node (match n { Zero ↦ Cons T (Leaf 9) (Nil T);
  Suc k ↦ Cons T (Leaf 3) (match k { Zero ↦ Nil T;
    Suc _ ↦ Cons T (Leaf 4) (Nil T) }) })
```

Answers are for 0, 1 and 2 arguments. Programs and `b.sh NAME...`:
`/workspaces/ken/tmp/stw-loopfold.1mqK/`.

| Program | Native |
|---|---|
| `k_b_two`, above; `k_b_var`: the rest of the list is a variable; `k_b_call`: a call; `k_b_arms10`: ten arms | refused |
| `k_q_len_known`: the fold only counts the children and reads no child | refused |
| `h_twolevel`: the chosen list one node deeper; `h_bool`: the choice made by another match | refused |
| `n_outer` (`/workspaces/ken/.scratch/arch-kids/p/`): the node is written in the body of a recursive function | refused |
| `k_b_option`: `Node (Option T)` in place of the list | 1, 6, 6, right |

- **The refusal** is N0001, "PendingCallAdmission: refused pending call:
  UnsupportedRouteEdge".
- **The cause is known.** `plan_selected_pending_calls`
  (`crates/ken-runtime/src/cranelift_backend/planning/selected_pending_calls.rs`)
  asks that the recursive field of each arm is a `LexicalClosure`. The rest of a list
  is data.
- **The rule is given** (`evt_4bpam8w03jkm5`, section 5): the answer is
  `NotApplicable` if no arm that builds the recursive constructor has a
  `LexicalClosure` at the recursive position, and the constructor is not
  `process_symbols.itree_vis`. It is decided after all arms are read. If some arms
  hold a function and others do not, the refusal stays.
- The seat's switch without those two limits makes the first seven programs right;
  `n_outer` was not run with it (`/workspaces/ken/tmp/fi-kids-ev/`, `KEN_KIDS=b`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The eight refused programs build and equal `ken run` for 0, 1 and 2
  arguments. `k_b_option` keeps its object.
- **AC-2.** Unit rows: `Vis` with a variable as its continuation stays refused, and
  so do arms of which only one holds a function, with the function in the first arm
  and in the last.
- **AC-3.** `k_b_arms10` does not write the body of the fold out ten times: the
  handoff gives the size of the object for two and for ten arms.
- **Mutations,** each red on a named row: decided at the first arm; the limit on
  `Vis` removed. CI is green.

## Stop

- A program that builds today is refused, or gets another object.

Checks: 7 fired: eight programs were built on this compiler by the Steward, seven
refused and one right; `n_outer` is the Architect's (evt_2gmydb0hwjxge). 3 fired: the
issue files were searched for the text of the refusal; no open one has this shape.
