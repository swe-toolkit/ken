---
id: CAT-DATA-BINARY-BYTES-JOIN
title: "Twelve files each carry their own function that joins a list of byte strings into one. Give the catalog one, with its law"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-PRINTENV, APP-COREUTILS-YES]
blocks: []
github: null
origin: "Architect review of APP-COREUTILS-PRINTENV (evt_47e959sdapazc). Operator 2026-07-11: an idiom seen twice belongs in the language's own support. Steward-framed 2026-12-25."
---

# One function that joins byte strings

## Objective

`Data.Binary` exports `bytes_join : List Bytes → Bytes`, with a proved law, and
the twelve files that carry a copy use it.

## Fixed inputs

- **Eight copies are a plain recursion:** `joined` in `examples/csplit`, `date`,
  `mv`, `cat`, `wc`, `uniq` and `head`, and `join_text` in
  `Data.Time.CivilDate`. Each step copies the whole tail again.
- **Four join in pairs,** round after round, so an octet is copied once in each
  round: `joined` and `paired` in `examples/echo`, `printf` and `printenv`, and
  the one in `examples/yes`. This is the form to keep. `echo.ken.md` says why,
  and the row of `yes` with 5,000 operands guards it.
- **The law is within reach.** `bytes_concat_list_view` in
  `Data.Binary.BytesPrimitiveContracts` relates `bytes_concat` to `list_append`,
  and `Data.Collections.Derived` has `list_concat`. No new axiom is needed.
- `joined` in `base64`, `base32` and `sha256sum` returns a list of octets, and
  the one in `rm` renders a path. They are other functions and stay.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** A theorem: the octets of `bytes_join parts` are the octets of the
  parts, in order: `bytes_to_list (bytes_join parts)` equals `list_concat UInt8
  (map Bytes (List UInt8) bytes_to_list parts)`. It uses no axiom besides the
  one above and the prelude's `list_bytes_roundtrip`, which the empty list needs
  (`evt_6y1jq56jjkr2k`).
- **AC-2.** The twelve files import it, their copies are gone, and their
  existing tests pass unchanged. Text that explained the copy goes too.
- **AC-3.** A row joins 0, 1, 2, 3 and 1,000 parts, some of them empty, in the
  interpreter, and natively if the program builds. A mutation that drops the
  last part of an odd number of parts is red in it. CI is green.

## Stop

- The law needs a new axiom.
- A tool that builds natively today no longer does.

Checks: 3 fired: grepped `catalog/` and `examples/` for functions from `List
Bytes` to `Bytes` named `join` or `paired`; ten carry this one, and `yes` is the
eleventh. 4 fired: the axiom is at `BytesPrimitiveContracts.ken.md:454` and four
landed packages import it. 8 fired: a dropped last part also gives a `Bytes`, so
AC-3 compares the octets.
