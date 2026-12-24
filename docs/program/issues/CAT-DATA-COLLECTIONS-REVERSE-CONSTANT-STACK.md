---
id: CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK
title: "The public reverse takes stack for every element and quadratic time, so four programs carry their own. Give Derived one reversal that runs in constant stack, with its laws, and remove the copies"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-BACKSLASH-ESCAPE-CONSTANT-STACK]
blocks: []
github: null
origin: "Architect evt_2n19j73965tp2 (four copies of the function, two of its law)."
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
- The function with an accumulator exists four times:

| Where | Name | Law |
|---|---|---|
| `Data.Serialization.JsonText` | `reverse_onto` | `reverse_onto_twice` |
| `Data.Text.BackslashEscape` | `reverse_onto` | `reverse_onto_twice` |
| `examples/tree_mirror` | `reverse_into` | none |
| `examples/tsort` | `backwards` | none |

- `reverse` has the public laws `involutive` and `perm`, and proofs elsewhere may
  use how it unfolds.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- `Derived` exports `reverse_onto` with two laws: `reverse_onto_twice`, and that
  it equals `list_append a (reverse a xs) acc`.
- **`reverse` itself becomes `reverse_onto a xs (Nil a)`** if its public laws and
  every proof that uses it still pass. The Architect rules on this at review. If
  proofs depend on the old unfolding, keep `reverse` as it is, say which ones,
  and state its cost in the document.
- The four copies go, and their programs import the function. `tree_mirror` is a
  Linux ABI exit program: its native rows must answer as before.

## Acceptance

- **AC-1.** `ken check` passes on `Derived` and on every catalog module that
  imports it; no trusted identity is added.
- **AC-2.** A row reverses 20,000 elements on an 8 MiB stack in both lanes, with
  the function that the tools call. The old `reverse` fails it.
- **AC-3.** `csplit` calls the linear function on its held lines, whichever form
  `reverse` keeps. Its cost notes state the time measured for 1000 and 3000 held
  lines, and the time grows with the lines, not with their square.
- **AC-4.** Mutation: drop the last element, then swap two; the law refuses each.
  CI is green.

## Stop

- A native program that builds today is refused with the imported function.

Checks: 3 fired: `catalog/` and `examples/` were searched for the three names and
for calls of `reverse`. 4 fired: `reverse_onto_twice` is proved in the copy in
`JsonText`; the equation with `list_append` is not proved anywhere yet.
