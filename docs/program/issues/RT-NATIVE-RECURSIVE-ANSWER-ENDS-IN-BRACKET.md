---
id: RT-NATIVE-RECURSIVE-ANSWER-ENDS-IN-BRACKET
title: "native-build refuses a recursive I/O function whose arm ends in a whole withBuffer bracket, with E0079 checked_bracket_marker_wrong_route. Any loop that finishes by opening a resource and returning its outcome has this shape"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET]
blocks: []
github: null
origin: "Architect evt_gzpycpj5q3hx, reviewing L1B-LANGUAGE-BATCH-1, and seven random programs of language-implementer (evt_23ndz40thtfbv). Reproduced by the Steward on main 5ae3c283a and on the batch. Steward-framed 2026-12-25."
---

# A loop may finish with a bracket

## Objective

This function builds natively and answers as `ken run` does.

```ken
proc go (n : Nat) : HostIO AFull Out visits [FS, Console] =
  match n { Zero ↦ buf (gives (3 : Int)); Suc m ↦ go m }
```

`buf` opens one buffer and answers its whole bracket result.

## Fixed inputs

Measured with the compilers of main `5ae3c283a` and of the batch
`9ea6f35db`, which agree. Programs, answers and refusals are in
`/workspaces/ken/tmp/stw-recbr.D7pu/`.

| Program | Shape | Native |
|---|---|---|
| `q1_rec`, `q2_rec_say` | recursive, an arm ends in a bracket | E0079 |
| `q3_arms`, `q4_arms_input` | the same arms, no recursion | builds, equal |
| `q5_rec_settled` | recursive, the arm reads the bracket's result | builds, equal |
| `br_bare`, `f_bd-both`, `e_bd-both3` | under a bind, one arm is a bracket alone, another calls a loop | E0079 |
| `r3_212`, `219`, `220`, `222`, `225`, `230`, `237` | no recursion; the innermost action is a match whose arms are brackets | E0079 |

- **The refusal** is `checked_bracket_marker_wrong_route` in all twelve. The three
  under a bind say so only with the neighbour's guards off; with them on they say
  `host_computation_as_data`. They are in `/workspaces/ken/tmp/language-arm/`,
  measured by language-implementer (`evt_58m1vcbsywxnp`). When the bracket is
  followed by its own bind the program builds with the guards off:
  `RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP` has that kind.
- **Not known:** whether the seven have the same cause as the two. For two of
  them language-implementer suspects the older reroute, `left_nested_ret`.
- **A neighbour:** `RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM` has a bracket
  and a recursive call in two arms under one bind. Its guard exists because
  trials without it reached this same refusal.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the traced route of the bracket's release
in `q1_rec` and in one of the seven, whether one repair serves both, and
whether it also builds the three under a bind. Then the repair.
A second cause becomes its own package.

## Acceptance

- **AC-1.** `q1_rec` and `q2_rec_say` build and equal `ken run`: output, exit
  code and order of effects. So do a run of zero turns, a bracket whose body
  fails, and a bracket whose release happens before output that follows the
  loop.
- **AC-2.** The seven build and agree, or are named in the package that AC-0
  opens for them.
- **AC-3.** The controls still build. The rows of
  `rt_native_left_nested_bind_over_bracket` stay green. Undoing the repair
  fails AC-1's rows with the refusal above.

## Stop

A bracket's release would run at another time than under `ken run`, or the
repair needs a new trusted check.

Checks: 8 fired: each refused program has a control that differs in recursion
alone or in reading the result alone, and the controls build.
