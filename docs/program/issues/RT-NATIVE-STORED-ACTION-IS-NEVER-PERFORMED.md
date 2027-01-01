---
id: RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED
title: "A native program never performs an action that it only stores, and does not trap beside one. Today it can delete a file that `ken run` keeps"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NESTED-FOLD-INSIDE-TWO-BRACKETS]
blocks: [LANG-AUTHORITY-LEVELS-SAY-WHAT-THEY-ALLOW, RT-NATIVE-STORED-CHOICE-BESIDE-TWO-RESOURCES]
github: null
origin: "Adversary 2026-12-31, evt_5eqrbp5t27sxy, evt_2zqdraqcgrf4w and evt_xqhya7wrrvxx, on UNION-74. Steward-reproduced and framed the same day. L1b."
---

# A stored action is data

## Objective

An action that a program only puts into a list, a record or another value has no
effect in a native build. The program ends as with `ken run`, or `native-build`
refuses it with a stated text. The first candidate of the package in `depends_on`
repaired one way into this fault. Three ways are left.

## Fixed inputs

The three folders have `run.sh KEN LIBSUPPORT.a [NAME...]` and stand in
`/workspaces/ken/tmp/adversary-scratch/`. All programs are bodies of one `withBuffer`
that keep an action in a list and only count the list.

**Performed: `stored-action-is-still-performed/`**

| Program | `ken run` | Native |
|---|---|---|
| `a_file_is_removed` | `keep.txt` stays | **the file is gone**, exit 5 in both |
| `a_mapping_is_changed` | the mapping holds `ONE` | it holds `BBB` |
| `a_text_is_written` | writes `s1` | writes `s1`, `s4` |
| `a_both_arms_write_and_a_choice_follows` | writes `s1`, `s8` | writes `s1`, `s8`, `s4` |
| `b_the_same_and_a_plain_write_follows` | | right |
| `b_no_step_after_the_stored_choice` | | right |
| `b_first_step_is_no_choice`, `b_stored_in_an_option` | | right |
| `b_both_arms_write`, `b_file_after_a_plain_step` | | refused |

Two shapes are known. In the first three programs the body performs a step that is
itself a choice, then stores an action whose first step is a choice between an effect
and a pure value, with a step after it. In the fourth both arms of the stored choice
write, and the body performs another choice after the list (`evt_14x07fmrksm96`). The
exact limits are not known.

**A trap: `stored-action-ends-in-a-trap/`**

| Program | `ken run` | Native |
|---|---|---|
| `a_stored_then_a_write` | `s1`, `s30`, exit 5 | `s1`, then a trap, exit 1 |
| `a_stored_match_then_a_write` | the same | the same trap |
| `a_stored_with_helpers_in_one_arm` | the same | the trap in that arm |
| five `b_` programs | exit 5 | right, one refused |

The shape: two binds around a stored choice, and a performed step after it.

**A performed write is lost, then a trap: `performed-write-lost-to-a-stored-one/`**

| Program | `ken run` | Native |
|---|---|---|
| `a_a_plain_write_is_stored` | `s1`, `s2`, `s8`, exit 5 | `s1`, `s2`, a trap, exit 1 |
| `a_a_choice_is_stored` | the same | the same trap |
| `a_the_performed_choice_is_stored` | the same | the same trap |
| four `b_` programs | exit 5 | right |

The shape: a performed write, a performed choice and another performed write, with an
action kept in a list after them. The stored action can be one plain write.

- **Which compilers.** The plain stored write traps on UNION-73-B and 74 and on
  FOLD-IN-A-REPEATED-CALL at `1d14c8ca0`, the stored choice from UNION-50 on.
  UNION-73-B and 74 remove the file. The text is written by UNION-50, 54, 56 and
  74, and by FOLD-IN-A-REPEATED-CALL at `1d14c8ca0`. The trap is there from
  UNION-56 on. Six of these programs were run again for this frame.
- **Candidate 1,** `5bb8bddd9978a01e64c24c825466887804b2baba` (Architect
  `evt_7jmsy10gv3hj4`): a stored action is no longer performed. The programs of the
  second and third table still trap; they are candidate 2.
- **More programs for candidate 2:** five of `evt_27kvqwjr6kjvp` section 2 and
  seven of `evt_1mdn01qs33x87` (`v_*` in `/workspaces/ken/.scratch/arch-two/p/`,
  which need LOOK-UP-BEHIND-TWO-CHOICES). Smallest: `u_onebind_one`. A stored
  choice with an open in an arm and a step after it traps in 7 of 7; other
  stored actions in none of 6.
- **Two places to look, by reading only.** A stored step can get a response owner of
  its own (`lower_static_response_effect`), so `answers_of` is never asked: the
  "third way" of `evt_57pjjm4d03nnc`. And `require_bracket_clause_on_stack` accepts
  every stack that holds an `Active` frame.

If a fixed input is false on the base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause of each shape, and one rule that says
  where a step may get an owner or a claim. The rule covers every place that gives
  one, not the named programs.
- **AC-1.** Every `a_` program of the three folders ends as with `ken run`, with the
  same output and the same folder afterwards, or is refused with a stated text. A row
  for each, and the same with the action kept in a record, a pair and a function's
  answer.
- **AC-1b (candidate 2).** The twelve programs named under the fixed inputs too. The
  five rows `.._is_refused` in `rt_native_chosen_action_in_a_bracket` are labelled as
  transition sentinels, or go if their program builds.
- **AC-2.** The `b_` programs that are right today stay right.
- **AC-3.** Random programs that store actions, at least 400, each with a choice in
  the performed step or in the stored one: none performs a stored step, none
  loses a performed one, none traps. Compare output, exit code and the folder.
- **AC-4.** The known programs and the examples of the lane: a build stays a build
  and equals `ken run`. A program that is lost is named in the handoff, with its
  shape.
- **Mutation.** Each half of the repair off: a named row performs the action or traps
  again. CI is green.

## Stop

- The rule would refuse an ordinary program that is right today. Report the program.

Checks: 7 fired: the three shapes were built and run here, the file on UNION-73-B and
the others on the lane's newest compiler. 8 fired: the exit code is 5 in both lanes
for the removed file, so the rows compare the folder. 2 fired: AC-0 asks for every
place that gives an owner.
