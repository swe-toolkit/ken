---
id: RT-NATIVE-EXITCODE-CHOSEN-FROM-CONSTANTS
title: "A native program traps when it reads an ExitCode that was chosen from constants. The place where the arms meet turns it into a process status, though only the root's result becomes one"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_6nv4mjt3nssx1, hunt of fd3f3aaee. Older than that landing. Steward-framed 2026-12-26."
---

# An exit code is a value until the program ends

## Objective

A native program may choose an exit code in a helper, look at it, and go on, as
`ken run` does. Ordinary tools do this: decide the code, print a usage line,
exit.

## Fixed inputs (main `fd3f3aaee`)

- **The shape.** A recursive function ends in a match whose arms are constant
  `ExitCode`s, such as `ExitCode.Success` and `ExitCode.Failure 3`. Its caller
  matches on the answer. The program builds, may print, then traps with exit 1:
  "malformed borrowed process input" or "malformed ExitCode::Failure payload".

  | Program | Native |
  |---|---|
  | `trap-1` `main` matches on the answer | traps |
  | `trap-2` the helper matches on its own recursive answer | traps |
  | `trap-3` prints, asks the helper, prints a usage line, exits 3 | first text, then the trap |
  | `trap-4` the same inside a bracket | traps |
  | `ok-1` one arm's code is computed | right |
  | `ok-2` `main` returns the answer unread | right |
  | `ok-3` a data type of the program's own | right |

  They are in
  `/workspaces/ken/tmp/adversary-scratch/exit-code-read-by-caller/`, with
  `run.sh KEN SUPPORT.a`.
- **It needs neither recursion nor a helper that answers the code** (Architect,
  `evt_7ffb83v3vkbkq`; programs in `/workspaces/ken/.scratch/arch-exit/`, `pr.sh
  NAME`):

  | Program | Native |
  |---|---|
  | `c_box` the helper answers a data value that holds the code | traps |
  | `d_arg` `main` picks the code and passes it to a function | traps |
  | `b_local` picked and matched inside `main` | right |
  | `e_bind` picked after a write, matched after `host_bind` | right |

- **Cause.** Three places make a status without asking whether the join's value
  is the root's result: `merge_scalar_operand` for a join without a planned
  kind, the same function for a join planned as an exit status, and
  `carried_join_arm`. The seat for unit results does ask
  (`terminal_result_origins`).
- **Ruled (`evt_7ffb83v3vkbkq`).** An exit code becomes a status only at a join
  whose value the root returns; elsewhere it stays the constructor. The caller
  cannot learn to read a status, because `Failure 0` and `Failure 1` both become
  status 1. Code, not compiled: `4b6f6f6a1e1c62df529f6cce2f6cd93184829636`, branch
  `architect/exit-code-join-ruled`.
- `RT-NATIVE-EXITCODE-NONTERMINAL-UNIT-RESULT` (merged) states the rule: only
  the root's result becomes the exit status. Its rows compute every payload from
  the arguments, so none has a join of constants only.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect).** Done, see the ruling.
- **AC-1.** `trap-1` to `trap-4`, `c_box` and `d_arg` give the output and exit
  code of `ken run`, with 0, 1 and 2 arguments, and `ok-1` to `ok-3` still do.
  Rows for `trap-1`, `trap-2`, `trap-3`, `c_box` and `d_arg`, each red without
  the repair, and one where the caller answers `ExitCode.Failure n` for the `n`
  it got.
- **AC-2.** The old condition put back in each of the three places, one at a
  time, turns a named row red. If a place has no such row, the Architect
  decides; build no program for it.
- **AC-3.** The root's own join still becomes the exit status: the rows of
  `rt_native_exitcode_nonterminal_unit_result` and those for a failure code out
  of range stay green. CI is green.

## Stop

- `trap-4` or another row still traps, or a program that the base builds is
  refused.

Checks: 3 fired: `docs/program/issues/` searched for both trap texts; the open
`RT-NATIVE-SCALAR-JOIN-REFERENT-OWNERS` is about a refusal of a computed code in
a record, not about this. 9 fired: only the payload differs between `trap-1` and
`ok-1`, only the type between `trap-1` and `ok-3`.
