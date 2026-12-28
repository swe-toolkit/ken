---
id: RT-NATIVE-CONSTRUCTOR-NUMBER-FROM-ITS-NAME
title: "Each native object numbers its constructors and fields by their place in its own table, so two objects compiled apart disagree. Take the number from a hash of the name"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT]
blocks: [LANG-NATIVE-LIBRARY-DATA-VALUES]
github: null
origin: "Architect evt_j3awhhq8pxxt sections 1 and 9 (AC-0 of SPEC-NATIVE-LIBRARY-DATA-VALUES). First part of the code for data values in compiled libraries (operator 2026-12-27). Steward-framed 2026-12-28."
---

# A constructor's number comes from its name

## Objective

Two native objects that were compiled apart give one constructor one number. No
program changes its behaviour. This part lands alone, because it changes every
native object once.

## Fixed inputs (on `5377314ee`)

- **Today** the number is the place of the name in the program's own table. Two
  small libraries that hold the same type `Three` gave its constructors different
  numbers (measured by the Architect).
- `pack_identity` (`semantic_ir.rs:495`) is the one place that makes it. Emitted
  code only stores and compares it. Six finished-code checks convert it to `i64`.
- **The rule** is section 1 of `evt_j3awhhq8pxxt`: the first 8 octets of a SHA-256,
  big-endian, the top bit cleared. That section gives the preimages for a
  constructor of the prelude, for one of any other package, and for a record field.
- **Two refusals:** a result of 0, and two different names with one number in one
  object.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Two libraries that know different other types give the three
  constructors of one type the same numbers. The row is red on the base.
- **AC-2.** Two packages with a type of one spelling get different numbers, and a
  prelude type gets one number everywhere.
- **AC-3.** Both refusals have a unit test that hands the function a made-up hash.
- **AC-4.** For `wc`, `cat` and `tr` the object differs from the base's only in these
  numbers and what encodes them; the size of the code moves by less than 1 %. CI
  is green.

## Stop

- A place that needs the numbers to be small or dense, such as a jump table.

Checks: 2 fired: the Architect listed the makers of the number; two functions, one
packing function. 8 fired: AC-1 compares two objects, since one object agrees with
itself under either rule.
