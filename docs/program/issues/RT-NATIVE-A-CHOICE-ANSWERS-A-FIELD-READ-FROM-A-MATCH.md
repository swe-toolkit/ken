---
id: RT-NATIVE-A-CHOICE-ANSWERS-A-FIELD-READ-FROM-A-MATCH
title: "A native build refuses a program that built before: a choice writes in one arm, and its answer holds a field read from the result of a match"
status: active
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-A-CHOICE-THAT-WRITES-ANSWERS-A-RECORD]
blocks: []
github: null
origin: "Adversary evt_51x25d1txychw on UNION-63 (0a2ceebf7). Reproduced by the Steward with the compilers of UNION-50 and UNION-63, and framed 2026-12-30. L1b."
---

# A field read from a match, in the answer of a choice

## Objective

A program whose choice writes in one arm and answers with a field that is read from
the result of a `match` or an `if` builds natively, as it did before UNION-51.

## Fixed inputs (compiler of UNION-63)

```ken
host_pure AFull Two ({ one = (match leq_int m 0 { True ↦ kept; False ↦ start }).one,
  other = 5 } : Two)
```

Programs and `run.sh KEN LIBSUPPORT.a [NAME...]`:
`/workspaces/ken/tmp/adversary-scratch/field-read-from-a-match-in-a-choice/`.

| Program | UNION-50 | UNION-63 |
|---|---|---|
| `a_field_of_a_choice`, the line above, in one arm of a choice that writes; a buffer follows | builds, equal | refused |
| `a_field_of_a_match`: `(pick o).one`, where `pick` matches an option | refused | refused |
| `a_field_bound_first`: the same field in a `let` before the choice | refused | refused |
| `a_number_as_the_answer`: the choice answers only the number | refused | refused |
| `b_own_data_choice`, `b_own_data_match`: a data type in place of the record | | build, equal |
| `b_match_outside_the_read`: `match o { None ↦ 3; Some s ↦ s.one }`; `b_the_match_itself`; `b_field_of_a_parameter`; `b_no_buffer` | | build, equal |

- **The refusal** is N0003, "bracket rows are not resolved before synthesized seat
  ownership". In a larger program it is N0001, "a K capture has no closed static
  source coordinate".
- **Where it comes from, by reading:** `joined_result_paths`
  (`crates/ken-runtime/src/cranelift_backend/planning/static_transition/continuations.rs`)
  judges every path of a `Match`, an `If`, a `Construct` and a `Record`. It has no
  arm for `Project`, so a field read goes to `pure_data_leaf`. That accepts the read
  only if the record under it is a leaf itself, and a `Match` or an `If` is none.
- **A field can hold a function.** `a_field_that_holds_a_function` and
  `a_field_that_holds_an_action` in the tests of the package above are refused today
  and must stay refused, also behind such a read.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Which rule judges a read of one field: every
  field of each path, or only the field that is read. If the second is sound, a
  record with a function in another field builds too.
- **AC-1.** The four `a_` programs build and equal `ken run` for 0 to 3 arguments.
  Rows also for a read from an `if`, for a read of a read, and for a pair (`.1`,
  `.2`).
- **AC-2.** A function or an action in the field that is read stays refused, with
  rows, behind a `match` and behind an `if`.
- **AC-3.** The six `b_` programs keep their objects.
- **Mutation.** The new arm removed turns AC-1 red; the arm that accepts every read
  turns AC-2 red. CI is green.

## Stop

- `a_field_bound_first` has another cause than the others. Then deliver the rest and
  report it.

Checks: 7 fired: `a_field_of_a_choice` was built with both compilers by the Steward:
it builds with UNION-50 and is refused with UNION-63; the other rows are the
Adversary's (`u50.txt`, `u63.txt`). 3 fired: the issue files were searched for
`pure_data_leaf` and for the refusal; the package above is the only one, and it is
about the record itself.
