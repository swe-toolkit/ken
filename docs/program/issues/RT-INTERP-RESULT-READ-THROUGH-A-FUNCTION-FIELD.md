---
id: RT-INTERP-RESULT-READ-THROUGH-A-FUNCTION-FIELD
title: "ken run ends with 'entrypoint returned a malformed ExitCode' when a fold reads the result of a child whose container also has a function-valued recursive field; ken check accepts the program and native gives the right value"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-PLANNER-COUNTS-CONTAINER-RESULTS]
blocks: []
github: null
origin: "language-implementer evt_38s6bq1gpe4vv, found while repairing the planner's counts. Steward-framed 2026-12-27."
---

# The interpreter gives the child's result, not something else

## Objective

A fold that reads the result of a child in a container answers in `ken run` as it
does natively, whatever other fields the container's constructor has.

## Fixed inputs

- **The program,** 13 lines: `/workspaces/ken/tmp/language-counts/p/i_fn.ken`. It
  folds `data T = Stop Nat | Node (L T)` with `data L a = End | Step (Nat → L a) a`
  and reads `recursive result for x` on the last field of `Step`.
- `ken check` accepts it. `ken run` ends with `error[H0003]: entrypoint returned a
  malformed ExitCode`. The right answer is exit code 1.
- With `(L a)` or `(Nat → Nat)` in place of `(Nat → L a)`, or when the result is
  not read, `ken run` is right. So it is the function-valued recursive field before
  it that shifts or loses the value. The cause is not read yet.
- The native build of two such programs gives the right value.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The handoff names the cause: which count, position or evidence the
  interpreter reads wrongly, and every other reader of the same thing.
- **AC-2.** `i_fn` equals its native build; so do the same fold with the function
  field after `x`, with two function fields, and with the result of a child that the
  function field answers.
- **AC-3.** The repair taken out reddens AC-2. CI is green.

## Stop

- The cause is in the kernel's reduction. Stop to the Architect: then `ken check`
  can accept an equation that is false.

Checks: 8 fired: a program with one field changed gives the right answer, so the
fault is not in the exit code itself.
