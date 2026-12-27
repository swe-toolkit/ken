---
id: LANG-NATIVE-FOLD-IN-A-HOST-ARGUMENT
title: "A program that writes the answer of a tree fold directly, write Stdout (go tree), is refused natively, though the same fold bound by a let builds"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE]
blocks: []
github: null
origin: "language-implementer evt_1hcgxtsn2hrbq, handing off RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE. Steward-framed 2026-12-27."
---

# A fold as the argument of a host operation

Merged as `c0167dec38ed725eeea77b3506871e0c7b263eb9` (PR #6508).

## Objective

`write ConsoleStream.Stdout (go tree)`, with `go` a fold over a tree whose
children stand in a list, builds natively and equals `ken run`.

## Fixed inputs

- **The program:** `/workspaces/ken/tmp/stw-foldarg.bi9U/h1.ken`. It is refused
  with E0079, `checked_computational_ih_slot_unconsumed`, before and after
  `RT-NATIVE-FOLD-OVER-A-RUNTIME-TREE`. Beside it: `h_let` binds the answer by a
  `let` first, `h_wrap` passes it to another function first, and `h_list` writes
  the answer of a fold over a plain list, which builds already.
- **The cause, by the implementer:** the argument is lowered without the plans of
  its recursive results. The second commit of the package named above repaired the
  same thing for the arguments of a primitive, in `lower_body_term_with_plans`
  (`crates/ken-elaborator/src/erasure.rs`). `lower_data_without_plans` still has
  three other callers.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** For each of the three callers, say whether a fold can stand there in a
  program that `ken check` accepts, with the program. Take the repair to the
  Architect.
- **AC-1.** `h1`, `h_let` and `h_wrap` equal `ken run` for 0 to 3 arguments. So
  does a program for each other caller that AC-0 finds reachable. `h_list` stays
  green.
- **AC-2.** The order of effects and faults is that of `ken run`: a row where the
  fold divides by zero, with standard output normal and full.
- **AC-3.** Each repaired place undone turns its own row red. CI is green.
- **AC-4.** No panic: `two_nested` and `fold_of_a_result`
  (`/workspaces/ken/.scratch/arch-tree/v/`), and `b1` to `b3`, which stop the
  compiler at `erasure.rs:4755` today, end in a refusal that names what is not
  supported (Architect, `evt_365jkxhq8f21a`). Two rows.

## Stop

- An argument would have to be computed twice, or after the operation.

Checks: 4 fired: `h1` was built to the refusal by the Steward. 9 fired: `h_list`
shows that the nested container, not the place alone, decides it.
