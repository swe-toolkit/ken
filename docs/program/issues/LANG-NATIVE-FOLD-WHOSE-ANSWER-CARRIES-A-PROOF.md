---
id: LANG-NATIVE-FOLD-WHOSE-ANSWER-CARRIES-A-PROOF
title: "Ordinary code is refused natively: a fold over children in a list reads the value out of a child's result, and the result carries a proof"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN]
blocks: []
github: null
origin: "Architect evt_6d68qf8nmnzgc, in the review of LANG-NATIVE-NESTED-RESULT-OF-A-PAIR-WITH-TWO-CHILDREN. Measured and Steward-framed 2026-12-30. L1b."
---

# A fold that answers a value with its proof

## Objective

A fold that answers `(x : Int) × Equal Int x x` builds natively and equals `ken run`,
also where it reads the number out of the result for a child in a container. So does
a fold that answers a `Char` and reads its code.

## Fixed inputs (compiler of UNION-65-B)

Programs and `b.sh NAME`: `/workspaces/ken/tmp/stw-proofans.8kUf/`. Each was run with
0, 1 and 2 arguments. `r` stands for `recursive result for p`.

| Program | The fold | Native |
|---|---|---|
| `list` | children in a `List`, answer with a proof, reads `r.1` | refused |
| `one_proof_only` | each child in a pair with a number, the same read | refused |
| `list_let` | `let` a name be `r`, then read `.1` | refused |
| `list_fn` | hands `r` to a function that reads `.1` | refused |
| `char` | children in a `List`, the answer is a `Char`, reads its code | refused |
| `list_whole` | answers `r` itself, read by nobody | builds, equal |
| `direct` | children not in a container, reads `(sum l).1` | builds, equal |
| `one_int`, `one_pair_no_proof` | the answer is an `Int`, or a pair of two numbers | build, equal |

- **The refusal** is E0074, "checked computational IH call under a collapsed sigma".
- **So three things meet:** the child stands in a container, its result carries a
  proof, and the program reads the value out of it.
- **Where:** `ComputationalIHTemplateCollector::visit`
  (`crates/ken-elaborator/src/compiler_driver.rs`). A pair of a value and a proof has
  no pair at run time. The guard there refuses such a read by name, since the call
  seed would carry the type of the whole answer.
- **Two children in one pair, `r.1.1`, build** since the package above (Architect,
  six programs equal). There a projection stands between, and the guard does not see
  the read. By the Architect's reading the slot and the call then state the same
  type.
- **A landed row pins the refusal:**
  `ih_read_through_a_collapsed_projection_is_refused_by_name` in
  `lang_ih_collapsed_sigma_spine.rs`, with a fold that answers a `Char`. It is a
  sentinel, to be retired by this package.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which type the seed states for such a read, and
  whether the guard falls or is narrowed.
- **AC-1.** The five refused programs build and equal `ken run`. So do the `Char`
  fold of the landed row, and an answer with a proof inside a proof,
  `((x : Int) × P x) × Q`.
- **AC-2.** Where the proof stands first or in the middle, the read takes the right
  field: a row for `(p : P) × Int` if the checker accepts such an answer.
- **AC-3.** The four programs that build keep their objects. So does `proof_only` of
  the Architect: it builds with the compiler of 2026-12-31 and equals `ken run`.
- **Mutation.** The guard back as it is: AC-1 is red. The seed with the wrong type: a
  named row is red. CI is green.

## Stop

- The repair needs a change of the plan's format or of the kernel.

Checks: 9 fired: `one_int` and `one_pair_no_proof` differ from `one_proof_only` in
the answer alone, `direct` from `list` in the container. 3 fired: the issue files
were searched for the refusal; none covers it.
