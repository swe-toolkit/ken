---
id: RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM
title: "native-build refuses host_bind (match c { A ↦ one write; B ↦ a recursive I/O function }) next with E0079, though two writes or two recursive functions build: with no operands print a line, otherwise walk over them"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: [RT-NATIVE-BRACKET-ARM-BESIDE-A-LOOP, LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND, RT-NATIVE-READLINK-LINK-TEXT]
github: null
origin: "Authoring finding of APP-COREUTILS-CAT-DROP-IN; Steward-framed 2026-12-23. Widened 2026-12-27: the Architect's a5c.ken shows the same refusal without a bracket, and cat now builds with RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP."
---

# One arm performs a step, the other calls a recursive function

## Objective

A program that binds the result of a match, where one arm calls a recursive
function that performs I/O and another arm performs one step or opens a resource,
builds natively and equals `ken run`.

## Fixed inputs (measured on `c0167dec3` and on the UNION-27 trial, the same)

Programs, logs and the runner `one.sh KEN LIB_A TAG NAME` are in
`/workspaces/ken/tmp/stw-a5c.5kG1/`. `turns` and `steps` are recursive functions
that write, `say` writes once.

| Program | Arms of the match under the bind | Native |
|---|---|---|
| `a5c` | `say`; `turns` | E0079 |
| `v_steps` | `say`; `steps` | E0079 |
| `v_flush` | one flush; `turns` | E0079 |
| `v_out` | as `a5c`, the match on the input outside the bind | E0079 |
| `v_nilpure` | a pure result; `turns` | builds, equal |
| `v_conly` | `say`; `say` | builds |
| `v_tworec` | `steps`; `turns` | builds |
| `bd-both` | a bracket; `go`, which takes a function | E0079 |
| `br-noclos` | a bracket; a recursive function without a function parameter | E0079 |

- **The refusal** is `[host_computation_as_data]`, "performs a HostIO computation
  where it is built". `bd-both` says `[host_answer_member_not_performed]`, "`go`
  requires a host-lowered closure at formal parameter 3". That text misleads: the
  argument is a lambda.
- **More rows on brackets** are in `/workspaces/ken/tmp/cat-native-eta/`: with the
  bind copied into each arm, `bd-tail` builds.
- **Not checked:** whether the rows with a bracket and the rows without have one
  cause. For the bracket rows the likely site is `performed_split_bind_ret`
  (`crates/ken-elaborator/src/erasure.rs`), which does not apply when
  `reaches_bracket_node` finds a bracket in the scrutinee. That guard cannot be
  what refuses `a5c`.
- **Why the guard is there:** `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE`
  records trials that reached `checked_bracket_marker_wrong_route`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: which arms the split accepts today, why a
single step beside a recursive call is not one of them, and whether the bracket
rows have the same cause. Then the repair. If the causes differ, repair the rows
without a bracket first. The bracket rows come back to the Steward as a package
of their own.

## Acceptance

- **AC-1.** `a5c`, `v_steps`, `v_flush` and `v_out` build natively and equal
  `ken run`, output and exit code, with 0, 1 and 3 operands. The four rows that
  build still do. With one cause, `bd-both` and `br-noclos` do too.
- **AC-2.** An arm that is not chosen performs nothing: a row for each arm shows
  it. In a bracket arm the buffer is released before the outer continuation runs.
  The rows that `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE` pinned do not move.
- **Mutation.** The repair undone turns AC-1 red with the text above. CI is green.

## Stop

- The repair copies the outer continuation into each arm. That is quadratic
  or worse in nested splits, so it goes to the Architect first.

Checks: 9 fired: the first arm was varied alone (a write, a flush, a pure result,
a recursive function), and so was the second. 7 fired: every row was built here on
the UNION-27 trial compiler; `a5c`, `bd-both` and `br-noclos` on `c0167dec3` too.
