---
id: RT-NATIVE-ANSWER-OF-BYTES-AT-KEPT-AS-DATA
title: "A native program cannot keep the answer of bytes_at in a list, or hand it out of a recursive function: the build is refused, and the same match written out by hand builds"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-AT-COMPUTED-INDEX]
blocks: []
github: null
origin: "verify-implementer evt_2841v6pk43ytc (Watch, first point) and Architect evt_452x9w2phkyxx, on RT-NATIVE-BYTES-AT-COMPUTED-INDEX. Steward-framed 2027-01-01. L1b verify."
---

# The answer of `bytes_at` is data like any other

## Objective

A native program stores the `Option UInt8` that `bytes_at` answers, and hands
it out of a recursive function, as `ken run` does.

## Fixed inputs (compiler of `2a1a3f1a7`)

Programs in `/workspaces/ken/tmp/stw-bytesat-stored.kedd/`, operands `AB x`:

| Program | Form | `ken run` | Native |
|---|---|---|---|
| `list.ken` | two answers in a list, read by a fold | 74 | refused |
| `rec.ken` | the last arm of a recursion answers it | 66 | refused |
| `pair.ken` | in a field, taken apart by another function | 69 | 69 |
| `rec2.ken` | as `rec`, with the match written out in the arm | 66 | 66 |

- **The refusal** is N0001, "the carrier producer does not yet emit borrowed
  ingress", `lowering/aggregates.rs`, the arm for `BorrowedOption`. A known
  index is refused the same way.
- **`rec2` writes** `match bytes_at s n { Some x ↦ Some UInt8 x; None ↦ None
  UInt8 }` in place of `bytes_at s n`. The two are equal for every `s` and `n`,
  so the value that the program means can already be stored.

Treat anchors as perishable. If a fixed input is false on the landed base, stop
and report the mismatch; do not build around it.

## Deliverable

`list` and `rec` build and equal `ken run`. The Architect decides where the
answer becomes a stored node. Other producers of the same lowered form get the
same treatment, or the handoff names each one that stays refused and why.

## Acceptance

- **AC-1.** `list.ken` and `rec.ken`, with an octet, with `None` at the length and
  below zero, and with an index from the program and a literal one.
- **AC-2.** The octet is still right when the text it came from is no longer
  used: a row whose text is a joined one made in the same round of a loop.
- **AC-3.** `pair.ken`, `rec2.ken` and the rows of `rt_native_bytes_at` build to
  the same objects as before.
- **AC-4.** A mutation that stores the wrong octet reddens AC-1.
- CI green.

## Stop

- The answer needs a new kind of value at a function's boundary. Stop to the
  Architect.

Checks: 4 fired: all four programs were run and built with the compiler named
above. 8 fired: `pair` and `rec2` separate the stored answer from `bytes_at`
itself.
