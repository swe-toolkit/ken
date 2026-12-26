---
id: RT-NATIVE-LIST-HEAD-FROM-CARRIED-LIST
title: "A native build refuses list_to_bytes and list_char_to_string on a list that the program builds from an element of another run-time list, so tree_mirror and every tool with a one-byte helper cannot build. Accept such an element"
status: merged
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN]
blocks: []
github: null
origin: "verify-implementer's sentinel in RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN: tree_mirror, a Linux ABI exit program, stops here next. L1b (operator 2026-11-27). Steward-framed 2026-12-24."
---

# One byte from a list, as bytes

## Objective

`list_to_bytes (Cons UInt8 octet (Nil UInt8))` builds natively when `octet`
came out of a run-time list, and gives what `ken run` gives.

## Fixed inputs (measured at `a67aafa51`, equal to `20ee3fde3`)

The programs are in `/workspaces/ken/tmp/stw-l2b/p/`, and `one.sh` beside them
builds and runs one. Each was run with the argument `a/b\c`.

- **The smallest program** is `first.ken`: match `bytes_to_list t`, then make
  bytes from the one element. `ken run` prints `a`. The build is refused:
  "PrimitiveCall: list_to_bytes requires a statically shaped List UInt8 in
  native lowering". Main before that package refuses it with the same text.
- **Refused alike:** the element behind a function parameter (`param.ken`), in
  a list returned by a function (`viafn.ken`), second in the list (`two.ken`),
  in a recursive fold (`single.ken`), and in front of the rest of its own list
  (`headrest.ken`).
- **`list_char_to_string` has the same gap** (`charl.ken`): "list_char_to_string
  requires a List Char in native lowering".
- **These build and are right:** the element read with `bytes_at`
  (`optbyte.ken`), a head chosen by a run-time test (`choose_head.ken`), a
  known head on a run-time tail (`consrun.ken`), and a list built the same way
  and only counted (`lenrun.ken`). So the element's source matters, not the
  list's length or position.
- **Read, not traced.** `lower_list_to_bytes`
  (`lowering/core/primitive.rs`) and `char_template_heads`
  (`lowering/core/primitive/text.rs`) accept a template head only as
  `Lowered::Int`. The Steward did not establish which form the element has.
- **Users.** `tree_mirror` (`display_path_bytes`), and the one-byte helpers of
  `basename`, `dirname`, `split`, `csplit`, `sleep`, `timeout` and `mkdir`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

**AC-0, to the Architect before code.** Name the form the element has when it
reaches the two functions, and where it gets that form. Propose one repair for
both functions. Say which other primitives read a list template's head and
whether they have the gap.

Then the repair.

## Acceptance

- **AC-1.** The seven refused programs build and match `ken run` for `a/b\c`,
  an empty argument, and one with a byte above 127.
- **AC-2.** The four programs that build today still build, with the same
  output. Reverting the repair reddens AC-1 with the two texts above.
- **AC-3.** The handoff states `tree_mirror`'s first native refusal with this
  change, or that it builds, and its sentinel row is retargeted. CI is green.
  **Decided** in `evt_2144f5xdc2j7r`: on main the build gives no answer in 31
  minutes, so the refusal is measured, and the row retargeted, on the language
  union, which has WC-BUILD. This package lands after that union.

## Stop

- The repair changes how an ordinary `match` binds an element of a run-time
  list for programs that build today.
- An element outside the type's range could be stored without a check.

Checks: 3 fired: grepped `docs/program/issues/`; four files name the refusal's
primitive, all landed or for other shapes. 4 fired: 7 refused and 4 accepted
programs were built at the base above. 8 fired: the accepted programs differ
from the refused ones only in where the element comes from.
