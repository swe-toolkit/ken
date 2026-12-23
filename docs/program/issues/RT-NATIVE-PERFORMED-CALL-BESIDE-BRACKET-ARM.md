---
id: RT-NATIVE-PERFORMED-CALL-BESIDE-BRACKET-ARM
title: "native-build refuses host_bind (match c { A ↦ a recursive I/O function; B ↦ withBuffer ... }) next with E0079, though each arm alone builds. This is the first native refusal of examples/cat: read standard input, or open a file"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Authoring finding of APP-COREUTILS-CAT-DROP-IN (examples/cat/cat.ken.md, native section). Reduced and measured by the Steward 2026-12-23. L1b. Steward-framed 2026-12-23."
---

# A bracket in one arm, a performing call in the other

## Objective

A program that binds the result of a match, where one arm calls a recursive
function that performs I/O and another arm opens a resource, builds natively
and equals `ken run`.

## Fixed inputs (measured on `ab9bf8aa5` with the FUNCTION-PARAMETER-FORWARDED change)

Programs, logs and the runner `probe.sh` are in
`/workspaces/ken/tmp/cat-native-eta/`. `go` is a recursive function on `Nat`
fuel that prints and then calls its function parameter.

| Program | Arms of the match under the bind | Native |
|---|---|---|
| `bd-both` | `go`; `withBuffer` | E0079 |
| `bd-call` | `go`; a pure result | builds, equal |
| `bd-brk` | a pure result; `withBuffer` | builds, equal |
| `bd-tail` | `go`; `withBuffer`, with the bind copied into each arm | builds, equal |
| `br-noclos` | a recursive function without a function parameter; a bracket | E0079 |

- **The refusal** of `bd-both` is `[host_answer_member_not_performed]`, "`go`
  requires a host-lowered closure at formal parameter 3". That text misleads:
  the argument is a lambda. `br-noclos` refuses with
  `[performed_call_scrutinee_not_direct]`.
- **`cat` stops here.** `cat_each` binds `cat_operand`, whose arms are
  `read_stdin` and `cat_file`. Its refusal names `read_stdin`, formal
  parameter 4. Writing the arguments as lambdas does not change it.
- **Behind the refusal, `cat` is slow to build.** With its file arm replaced by
  a pure result, erasure passes, and the build then runs past 1500 s of wall
  time on a loaded machine without finishing. Which pass takes the time is not
  measured. `RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE` removes one slow
  pass, so measure on a base that has it.
- **The likely site:** rule two, `performed_split_bind_ret`
  (`crates/ken-elaborator/src/erasure.rs`), does not apply when
  `reaches_bracket_node` finds a bracket anywhere in the scrutinee. The value
  route then lowers the call without certifying it.
- **Why the guard is there:** `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE`
  records trials that reached `checked_bracket_marker_wrong_route`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: how the split is lowered when an arm
reaches a bracket, and what tells a safe split from the ones the guard was
written for. Then the repair.

## Acceptance

- **AC-1.** `bd-both` builds natively and equals `ken run`, and so does the
  same program with a recursive function that has no function parameter. Each
  has a row for each arm.
- **AC-2.** In the bracket arm the buffer is released before the outer
  continuation runs; a row shows the order. The rows that
  `RT-NATIVE-BRACKET-BIND-PERFORMED-SCRUTINEE` pinned do not move.
- **AC-3.** `examples/cat` is built once and its next first refusal is quoted
  verbatim, or it builds. If it does not finish in 30 CPU minutes, name the
  pass it is in.
- **Mutation.** Restoring the guard turns AC-1 red with the text above.

## Stop

- The repair copies the outer continuation into each arm. That is quadratic
  or worse in nested splits, so it goes to the Architect first.
- A program refuses with "a carried recursive hypothesis is an eliminated
  value": that is `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET`, which `cat` is
  likely to need as well.

Checks: 9 fired: each arm builds alone and only the pair refuses. 8 fired:
`br-lam` and `br-bare` refuse alike, so passing the function by name is not
the cause.
