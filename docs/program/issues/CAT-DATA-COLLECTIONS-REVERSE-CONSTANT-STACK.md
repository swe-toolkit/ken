---
id: CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK
title: "The public reverse takes stack for every element and quadratic time, so programs carry their own. Give the list package one reversal that runs in constant stack, with its laws, move it with append and concat to the small List module, and remove the copies"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-BACKSLASH-ESCAPE-CONSTANT-STACK, CAT-SYSTEM-IO-READ-DIRECTORY-ENTRIES]
blocks: []
github: null
origin: "Architect evt_2n19j73965tp2 (four copies of the function, two of its law), extended by evt_1e4yv2y04nz6d (the home of the shared functions)."
---

# One reversal for lists of any length

## Objective

A program that reverses a long list uses the catalog's function and does not run
out of stack.

## Fixed inputs

- `reverse` in `Data.Collections.Derived` appends to the reversed tail at every
  step. The tools `cksum`, `env`, `ls`, `mv` and `sha256sum` use it on their
  operand lists, and `env` and `mv` on octets.
- **`csplit` uses it on the lines of its input.** With a negative offset it holds
  the lines since the last cut and reverses them. `csplit in /S/-1` in `ken run`
  with 1000 lines before the match takes 49 s of processor time, and 28 s with a
  linear reversal (about 20 s is start-up). With 3000 lines and `/S/-2` it had not
  ended after 206 s; the linear one takes 42 s (`evt_61jcdmy5kjns6`).
- The function with an accumulator exists five times:

| Where | Name | Law |
|---|---|---|
| `Data.Serialization.JsonText` | `reverse_onto` | `reverse_onto_twice` |
| `Data.Text.BackslashEscape` | `reverse_onto` | `reverse_onto_twice` |
| `Capability.System.IO` | `directory_onto` | `directory_onto_onto` |
| `examples/tree_mirror` | `reverse_into` | none |
| `examples/tsort` | `backwards` | none |

- **`System.IO` also copies append and concat:** `directory_before` is
  `list_append` and `directory_joined` is `list_concat`. It copies them because
  loading `Derived` takes over 6 s in `ken check`. `Data.Collections.List` exists
  so that a client can use `length` without that cost.
- **The Architect tried the move** of `list_append` and `list_concat` to
  `Data.Collections.List`: `System.IO` checks in the same time as before, and
  `Derived` and the 57 other modules that use either name still check. The patch
  is `/workspaces/ken/.scratch/arch-list-home/move.patch`. `reverse_onto` was not
  part of it. At least 11 Rust test files pin `Derived` as the owner of
  `list_append`.
- `reverse` has the public laws `involutive` and `perm`, and proofs elsewhere may
  use how it unfolds.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- `list_append`, `list_concat` and `reverse_onto` live in
  `Data.Collections.List`, and `Derived` re-exports them, as it does `length`.
- `reverse_onto` has two laws: `reverse_onto_twice`, and that it equals
  `list_append a (reverse a xs) acc`. The second may stay in `Derived`.
- **`reverse` itself becomes `reverse_onto a xs (Nil a)`** if its public laws and
  every proof that uses it still pass. The Architect rules on this at review. If
  proofs depend on the old unfolding, keep `reverse` as it is, say which ones,
  and state its cost in the document.
- The copies go, and their programs import the function. In `System.IO` that
  includes `directory_before` and `directory_joined`, which leave its public
  names. `tree_mirror` is a Linux ABI exit program: its native rows must answer
  as before.

## Acceptance

- **AC-1.** `ken check` passes on `Derived` and on every catalog module that
  imports it; no trusted identity is added. `ken check` of `System.IO` takes no
  longer than on the base.
- **AC-2.** A row reverses 20,000 elements on an 8 MiB stack in both lanes, with
  the function that the tools call. The old `reverse` fails it.
- **AC-3.** `csplit` calls the linear function on its held lines, whichever form
  `reverse` keeps. Its cost notes state the time measured for 1000 and 3000 held
  lines, and the time grows with the lines, not with their square.
- **AC-4.** Mutation: drop the last element, then swap two; the law refuses each.
  CI is green.

## Stop

- A native program that builds today is refused with the imported function.

Checks: 3 fired: `catalog/` and `examples/` were searched for the names and for
calls of `reverse`; the test files that pin an owner are found by a search of
`crates/*/tests`. 4 fired: `reverse_onto_twice` is proved in the copy in
`JsonText`; the equation with `list_append` is not proved anywhere yet.
