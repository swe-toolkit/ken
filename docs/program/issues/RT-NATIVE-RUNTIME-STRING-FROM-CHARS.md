---
id: RT-NATIVE-RUNTIME-STRING-FROM-CHARS
title: "A native build refuses any program that turns a run-time number or id into text: list_char_to_string accepts only a list known at compile time, and string_to_list_char has no native lowering. Build both on run-time values"
status: merged
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "verify-implementer evt_54gg08w8756cz: with division landed, the primitive refused inside SPENT's sentinel is list_char_to_string. datagram_probe, a Linux ABI exit program, renders ports, times and ids this way. L1b (operator 2026-11-27). Steward-framed 2026-12-22."
---

# Text made at run time

## Objective

A native program can render a run-time `Int` as decimal text and write it, and
can append two run-time strings. `examples/datagram_probe` does both.

## Fixed inputs (main `e60f526ca`)

- **`list_char_to_string`** is `SpecializedOnly`
  (`lowering/core/primitive.rs`, `operand_route`). A carried operand is
  refused with "BoundaryCarrier: a primitive-call operand is a
  specialized-only surface". Its lowering folds a closed list at compile time
  (`lowered_char_list`).
- **`string_to_list_char`** is not in the `NativePrimitive` table. No
  production file under `crates/ken-runtime/src` names it.
- **`bytes_decode`** is `SpecializedOnly` too, and `datagram_probe` calls it.
- **What already exists.** `BoundaryClass::String` is a byte span, stored as
  `Bytes` is. `bytes_encode`, `bytes_to_list`, `list_to_bytes` and
  `bytes_concat` have emitted routes. `ken-runtime-support` already depends on
  `unicode-normalization`.
- **Contract.** `RT-NATIVE-STRING-CONSTRUCTION` (merged): a constructed
  `String` is the NFC form of its scalars, and every engine agrees.
- **Users.** `datagram_probe` (`decimal_text`, `id_text`, `append_text`),
  `CivilDate`, `HumanSize`, `sum`, `wc`, `nl`, `cksum`, `factor`, `join`.

The Steward read these sites and did not build a program. Treat anchors as
perishable. If a fixed input is false on the landed base, stop and report the
mismatch.

## Deliverable

**AC-0, to the Architect before code.** Two small programs, each refused on
the base: one renders a number read from argv, and one appends two run-time
strings. State whether `datagram_probe`'s `bytes_decode` can meet a run-time
operand. Then the proposed route for each operation. The default follows
`list_to_bytes` and `bytes_to_list`: an emitted walk over the list, with the
UTF-8 and NFC work in `ken-runtime-support`.

Then the routes: the first two operations, and `bytes_decode` if AC-0 shows
that the program needs it.

## Acceptance

- **AC-1.** Both programs build natively and match `ken run` for 0, a negative
  number, and a number wider than 64 bits.
- **AC-2.** Run-time characters that do not come normalized (`e` followed by
  U+0301) and one above U+FFFF give the interpreter's bytes. Removing the NFC
  step reddens the first by name.
- **AC-3.** An empty list and a list of 10,000 characters work. A list that
  exceeds the declared profile fails as a typed capacity fault.
- **AC-4.** The handoff states `datagram_probe`'s first native refusal with
  this change, or that it builds. CI is green.

## Stop

- The route needs a new host operation or a new trusted entry.
- An unnormalized string becomes visible to a program at any point.

`byte_length` and `char_length` on run-time operands are out of scope, because
no exit program calls them.

Checks: 3 fired: grepped `catalog/` and `examples/` for both names; 27 files
use `list_char_to_string`. 4 fired: the storage class, the list walks and the
NFC dependency exist on main. 8 fired: `RT-NATIVE-STRING-CONSTRUCTION`'s rows
use closed lists, so they stay green without this change.
