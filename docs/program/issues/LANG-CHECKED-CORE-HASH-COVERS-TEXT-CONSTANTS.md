---
id: LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS
title: "Two packages that differ only in the value of a constant have one semantic hash, so two compiled libraries with different answers get the same native names"
status: active
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-DATA-VALUES]
blocks: [LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES]
github: null
origin: "runtime-implementer evt_psg21phnnywj, found in LANG-NATIVE-LIBRARY-DATA-VALUES. Native libraries (operator 2026-12-27). Steward-framed 2026-12-28. L1."
---

# A package that says something else has another identity

## Objective

If two checked packages differ in the value of a constant, their `core_semantic_hash`
differs, and so do the native names that are made from it.

## Fixed inputs

- **Measured by runtime-implementer:** two libraries that differ only in `"one"` and
  `"three"` get the same native names, on `3b2a2b870` too. Both values are text.
- **The spec asks for the difference.** 46 §3: a change to a checked term changes the
  canonical input of the hash. A reference to a primitive's constant encodes as the
  name of the primitive, and the value behind it is not in the encoding.
- **What still tells the two apart:** the digest of the archive and the pin that an
  importing program carries.
- **An `Int` constant stands in the term itself** (46 §1.3), so it is covered.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling

AC-0 is ruled in `evt_2qwzxehqfw0tj`. **The defect is wider than text:** octets, the
fixed-width integers but `UInt8`, `Float`, `Float32` and `Decimal` are outside the
term too, also in an imported module. The declaration of a literal gets its kind and
its value. The package stays version 0 and the companion becomes version 3. A program
that imports both libraries is refused before linking, since a module path can be
claimed once; AC-2 is met by that refusal, with a row for both orders.

## Acceptance

- **AC-0 (Architect), before code.** Which constants live outside the term (text,
  octets, `Char`, floats, others), where their values enter the canonical input, and
  whether the profile or the version of the encoding changes with it. State what a
  program that imports both libraries of the first bullet does today: refused by the
  linker, or a call that reaches the wrong library.
- **AC-1.** For each kind of constant from AC-0: two packages that differ only in it
  have different semantic hashes and different native names. Two that differ only in
  a comment or in formatting still have the same.
- **AC-2.** One program imports both libraries and gets the answer of each, or is
  refused with a message that names the reason.
- **AC-3.** A saved check or a saved export made before the change is not taken for
  one made after it.
- **Mutation.** The value of a text constant left out of the input: AC-1 turns red.
  CI is green.

## Stop

- The kernel would have to change.

Checks: 2 fired: the archive digest and the pin are guards beside the hash, so AC-2
asks what happens where only the names decide. 6 fired: only text was measured; AC-0
lists the other kinds.
