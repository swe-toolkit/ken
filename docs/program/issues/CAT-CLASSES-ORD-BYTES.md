---
id: CAT-CLASSES-ORD-BYTES
title: "The coreutils `sort` client orders lines as bytes, and the catalog has DecEq for UInt8 and Bytes but no Ord. Add lawful Ord UInt8 and Ord Bytes in Core.Classes.LawfulClasses by transport through the existing injections, so Bytes order is byte-wise lexicographic"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). First Foundation dependency of `sort`. Steward-framed."
---

# Byte-wise order for sorting lines

## Objective

`Core.Classes.LawfulClasses` registers `instance Ord UInt8` and
`instance Ord Bytes`. `Ord Bytes` compares two byte strings
lexicographically by unsigned byte value, the order of `sort` under
`LC_ALL=C`. Client: the coreutils `sort` tool, through
`SPEC-SORTING-MERGE-SORT` (Spec, in parallel).

## Settled inputs (main `52e8c5bcc`)

- `DecEq UInt8` (`LawfulClasses.ken.md:2393`) goes through
  `uint8_to_int` and `uint8_to_int_injective` (`:2353`).
- `DecEq Bytes` (`:2446`) goes through `bytes_to_list` and
  `bytes_to_list_injective`, and compares with the List instance.
- `Ord Int` (`:241`) and `Ord (List a) where Ord a` (`:2233`) exist with
  `refl`, `antisym`, `trans` and `total`. `Ord String` (`:2526`) is the
  same transport shape over `List Char`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

- `Ord UInt8`: `leq` is `Ord Int` leq on `uint8_to_int`. `antisym` uses
  `uint8_to_int_injective`.
- `Ord Bytes`: `leq` is `Ord (List UInt8)` leq on `bytes_to_list`.
  `antisym` uses `bytes_to_list_injective`.
- Both in `LawfulClasses.ken.md` beside their DecEq instances, with no
  postulate and `trusted_base()` unchanged. The Architect may rule a
  different home at AC-0.

## Acceptance

- **AC-0 (Architect).** Rules the home and confirms the lexicographic
  order is the one the `sort` client needs.
- **AC-1.** Checked rows: `[0x61]` <= `[0x61, 0x00]` (prefix),
  `[0x61, 0xff]` <= `[0x62]` (the first differing byte decides), the
  empty string is <= every string, and `0x80` is above `0x7f`
  (unsigned). A refused twin with `0x80` below `0x7f` fails.
- **AC-2.** `trusted_base()` is the same identity set before and after,
  and the four laws are kernel-checked fields, not `Axiom`.

## Stop

Hand back if `antisym` or `total` needs a premise about the opaque byte
primitives beyond the existing roundtrip and injectivity facts.

Checks: 4 fired: every enabler is named above at its line on
`52e8c5bcc` (injections, Ord Int, Ord List). 3 fired: new instances
have no consumers; grep shows no `Ord Bytes` or `Ord UInt8` in
`catalog/` or `spec/`.
