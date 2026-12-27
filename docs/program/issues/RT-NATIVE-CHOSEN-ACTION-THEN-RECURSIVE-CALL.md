---
id: RT-NATIVE-CHOSEN-ACTION-THEN-RECURSIVE-CALL
title: "An action taken out of a constructor that a match chose, performed before a recursive call, is lost: the native build succeeds and the program traps or dies of signal 4"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-SECOND-NONBLOCKING-ACCEPT-TRAPS]
blocks: []
github: null
origin: "adversary evt_42jzf36m6kfre on d999261f8. Steward-framed 2026-12-26."
---

# A chosen action runs before the recursive call

## Objective

A native program that takes an action out of a constructor chosen at run time,
performs it and then calls itself gives the same output and exit as `ken run`,
or the build refuses it by name.

## Fixed inputs

- Programs and runner:
  `/workspaces/ken/tmp/adversary-scratch/chosen-action-then-recursion`
  (`./run.sh <ken> <libken_runtime_support.a>`). In `walk`, a match on an
  integer gives `None Act` or `Some Act (say "x" 5)`; the next match performs
  the action it holds, and `λv. walk j v` follows. An argument to the program
  chooses `Some`.

| Program | What differs | `ken run` | Native |
|---|---|---|---|
| `trap` | as above | `x`, exit 5 | no output, "malformed borrowed process input", exit 1 |
| `trap-own-type` | a data type of the program for `Option` | `x`, 5 | the same trap |
| `illegal-instruction` | the arm goes on with a second write | `x`, `after`, 5 | no output, signal 4 |

- **Four controls agree**: the last step does not call `walk`; the match chooses
  between the two actions with no constructor; the stored action is a
  `host_pure`; the `Some` arm does not perform the action. With no argument all
  seven agree.
- **It is not new.** `29e6344dd` gives the same three results. So do builds of
  `2c4c20be9` (BIND with HANDED-ON-STEP) and `05d06efee` (NESTED-PATTERN),
  measured by the Steward.
- **Not measured:** a tree with ACCEPT-TRAPS. That package refuses at build time
  a value that is no exit code at a join planned for the exit status, so the
  result there may differ. Measure it first.
- **The guard for a host call kept as data does not see it**
  (`refuse_host_call_as_data`, `crates/ken-elaborator/src/erasure.rs`): `say` is
  not recursive, so what is stored is its effect written out, with no call of a
  recursive member or a formal.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Name the step where the effect is lost, from a trace of `trap`
  beside `control-no-container`, and take the repair to the Architect before
  writing it.
- **AC-1.** The three programs, with and without an argument, agree with `ken
  run`, or are refused by name if the Architect rules that native code cannot
  keep the action. The four controls still build and agree. Each is a row.
- **AC-2.** A mutation that takes the repair out reddens the rows of `trap` and
  `illegal-instruction`.
- **AC-3.** CI is green.

## Not in scope

An action kept by a recursive procedure (refused today), or performed twice.
