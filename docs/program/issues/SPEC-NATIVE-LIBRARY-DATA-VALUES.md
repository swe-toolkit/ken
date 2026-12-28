---
id: SPEC-NATIVE-LIBRARY-DATA-VALUES
title: "A compiled library takes and gives only Int and Bool, which about 10 of the catalog's 880 public functions use. Specify how text and closed first-order data types cross the library boundary"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT]
blocks: [LANG-NATIVE-LIBRARY-DATA-VALUES]
github: null
origin: "Native libraries, the stage after the first import (operator 2026-12-05 and 2026-12-27; the choice of what to widen first is the Steward's, told to the operator 2026-12-27). Steward-framed 2026-12-28."
---

# Data values across the library boundary

## Objective

Chapter 49 admits exports whose parameters and results are text or closed
first-order data, precisely enough that one code package can build it. A consumer
that matches on a result of the library gives the answers of a build from source.

## Fixed inputs (on `5377314ee`)

- **Today** (`/workspaces/ken/tmp/stw-libdata/`): an export with a `List Int`, a
  `String` or `Shape = Dot | Box Int Int` is refused with "argument 1 is neither an
  Int nor a Bool", or "its result is ...". Spec 49 §4 says so.
- **What users would export.** A rough count by signature (`shapes.py` beside the
  programs) of the 880 public functions of the catalog:

| Signature | Functions |
|---|---|
| `Int` and `Bool` only | 10 |
| adds `Char`, `String`, `Bytes` | 17 |
| adds `List`, `Option`, `Nat`, pairs | 32 |
| adds other data types and fixed-width integers | about 480 |
| type parameter or class, effects, proofs, function arguments | about 340 |

  So text and lists alone are not enough: a type of the library itself must cross.
- **Constructor numbers are issued per program.** The carrier's tag and field-name
  identities come from the program's own authority (`issue_carrier_identity`,
  `boundary_value.rs`; an unissued one fails closed). Two objects that were
  compiled apart have no common numbers. A wrong one selects the wrong arm.
- **Ownership is settled for large integers:** they live in the caller's activation
  arena (49 §4, §5). `Int` and `Bool` keep their carriers.
- **The consumer has the types:** the saved exports put the library's data types
  into its environment, re-admitted by its own kernel.

Treat anchors as perishable. If a fixed input is false on the landed base, stop and
report the mismatch; do not build around it.

## Deliverable

1. **AC-0, the Architect, before the text.** The admitted types; how a constructor
   and a field are identified on both sides, and which check before the link binds
   that; the carrier of text and data, and who owns it; what is erased (a type
   index, a proof field); whether this is a new `library_abi_profile_id` and how an
   archive of the old one is then refused.
2. **The text** of chapter 49 (§3 to §6), and the sentences elsewhere that it
   makes false.
3. **The seed** of the conformance-validator, with the cases below.

Out of scope: type parameters, functions as arguments, effects, exported constants, a
library that uses another library, the C interface.

## Acceptance

- **AC-1.** The chapter decides each of these without a second reading: a list of
  records that holds a large integer and a text; an empty list; a type with one
  constructor and no field; two libraries that each bring a type with the same
  spelling; a type of the consumer's prelude; a type with a function field, refused.
- **AC-2.** The seed has a pair that a wrong numbering fails: the library returns the
  second constructor of a type of three, once from an object whose program knows
  other types first. The consumer's match must take the second arm.
- **AC-3.** A changed order of constructors in the library's source is refused
  before the link, by a named step of §6.

## Stop

- A crossing value needs a change of the native heap's representation, or something
  new in the trusted kernel. Both come back before any text.

Checks: 4 fired: the three refusals were measured, and the issuing authority was
read in the code. 6 fired: the count reads signatures by pattern, so its rows are
rough; only their order of size is used.
