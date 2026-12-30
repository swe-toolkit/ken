---
id: RT-NATIVE-A-CHOICE-THAT-WRITES-ANSWERS-A-RECORD
title: "A native build refuses a program that built before: a choice writes in one arm and answers a record or a pair, and a buffer or a file follows"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD]
blocks: [RT-NATIVE-A-CHOICE-ANSWERS-A-FIELD-READ-FROM-A-MATCH]
github: null
origin: "Adversary 2026-12-29, evt_63ca404hxyhvn, on UNION-56. Repeated by the Steward. Steward-framed the same day. L1."
---

# A record handed on by a choice

## Objective

This loop builds natively again and equals `ken run`:

```ken
proc rounds (i : Nat) (n : Two) : HostIO AFull ExitCode visits [FS, Console] =
  match i {
    Zero ↦ host_pure AFull ExitCode (code n.one);
    Suc r ↦ host_bind AFull Two ExitCode
      (match leq_int n.one 1 {
        True ↦ host_bind AFull Said Two (say b"few,")
          (λ_. host_pure AFull Two { n | one = add_int n.one 1 });
        False ↦ host_pure AFull Two n })
      (λk. host_bind AFull Closed ExitCode
        (withBuffer AFull Int Int 8 (λ_. writes k.one)) (λ_. rounds r k))
  }
```

## Fixed inputs (main `59c2959dc`, UNION-56)

- **Eight programs** that UNION-50 builds are refused since UNION-51. Seven give
  N0003, "bracket rows are not resolved before synthesized seat ownership":
  `a_record`, `a_pair`, `a_not_read`, `a_constant`, `a_in_an_option`, `a_file` and
  `a_loop`. `a_two_choices` gives "a closure reconstructed from a boundary
  environment reached an invoker with no environment route".
- **Six neighbours build:** the same with an own data type in place of the record
  (`b_own_data`, `b_two_choices_own_data`), with a number, without the buffer,
  without the write, and with one record in both arms.
- **The likely cause, by reading:** in
  `planning/static_transition/continuations.rs`, `joined_result_paths` judges a
  constructor field by field and has no arm for `RuntimeExpr::Record`. So a record
  goes to `pure_data_leaf`, which answers false, and the join gets no slot.
  `pure_data_value` does take a record of data. `let_body_environment` names no
  record either.
- **Why it was missed:** the random programs behind
  `RT-NATIVE-BUILDS-LOST-AFTER-A-PERFORMED-CHOICE` hold no record and no pair.

Programs and script:
`/workspaces/ken/tmp/adversary-scratch/native-build-lost-when-a-choice-answers-a-record/`.

Treat anchors as perishable. If a fixed input is false on the landed base, stop and
report the mismatch; do not build around it.

## Deliverable

A record is judged as a constructor is, field by field, by the same rule. If
`a_two_choices` needs more than that, bring its cause to the Architect first.

## Acceptance

- **AC-1.** All fourteen programs build and equal `ken run` on 0 to 3 words.
- **AC-2.** A record with a field that holds a function or an action is refused as
  the same constructor is, or it builds and equals `ken run`. A row for each.
- **AC-3.** 200 random programs with binds, choices, brackets and loops that hand on
  **records and pairs**, nested ones too: none that UNION-50 builds is refused, and
  all that build equal `ken run`.
- **AC-4.** The object of a program that builds today does not change, or the
  Architect accepts the change by name.
- **Mutation:** the record's arm is gone; the row for the loop is red.

## Stop

- The slot of a record needs another layout than that of a constructor.

Checks: 7 fired: `a_record` and `a_loop` were run with UNION-50 and UNION-56, and
`b_own_data` with UNION-56. 6 fired: AC-3 names the forms that the last population
did not hold.
