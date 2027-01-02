---
id: LANG-NATIVE-LINES-TAKEN-WITH-THE-PLAN-OF-SORT
title: "A native build of sort ends at take_lines: the function that reads a line, a part of the plan, is not known there"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME]
blocks: [RT-NATIVE-ONE-FUNCTION-OF-SORT-IS-TOO-LARGE]
github: null
origin: "runtime-qa evt_29cwk2tjq6zkv, 2027-01-02: the one native build of sort on the tree of UNION-94. Operator 2026-12-31: clear the common native refusals before linux ABI 2."
---

# The plan of `sort` reaches its loop

## Objective

The plan of `sort` reaches the loop that gets it. (Recut 2027-01-02: with the repair
`sort` stops later, at the size of one function. That, and the build of the whole
`sort`, is `RT-NATIVE-ONE-FUNCTION-OF-SORT-IS-TOO-LARGE`.)

## Fixed inputs

- **The refusal,** on `e4d231f4e`, after 336 s of processor time and with 1.8 GB:
  N0001, "ClosureArgument: the argument at parameter 0 of
  `decl:native-program::take_lines::with parts` is not a static lexical closure".
  Log: `/workspaces/ken/tmp/runtimeqa-sort-e4d/native-build-attempt.log`.
- **The place:** `Plan` holds three functions and two flags. `take_lines` walks a
  list and hands the plan on unchanged; `take_line` opens it. Parameter 0 of the
  copy "with parts" is the function that reads a line.
- **Two plans exist:** `plan_of`, whose functions hold the options, and the constant
  `names_plan` for `--files0-from`.
- **Six small programs of this form build** on UNION-93 and equal `ken run`, in
  `/workspaces/ken/tmp/stw-sortplan.xdJZ/`: one plan and two, a part that is chosen,
  and the plan handed through a loop that performs. So the cause is not one of
  these alone.
- **The first rewrite for functions in a list does not help:** `sort` built with it
  stops at the same place after 526 s (`evt_1j9kgd0tjz0bg`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0, before code.** A small program with the same refusal, and the cause, go to
  the Architect.
- **AC-1.** The native build of `examples/sort`, unchanged, passes `take_lines`.
- **AC-2.** The small program is a row. Without the repair it is red.
- **No program that builds today is refused.** CI is green.

## Stop

- After AC-0 a further refusal shows that has another cause: report it with its text.
- A build of `sort` needs more than 6 GB.

Checks: 4 fired: six programs of the form were built here, and all six build. 6
fired: two builds of `sort` were run, with one profile.
