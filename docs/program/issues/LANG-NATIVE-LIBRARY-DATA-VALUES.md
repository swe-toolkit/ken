---
id: LANG-NATIVE-LIBRARY-DATA-VALUES
title: "A compiled library refuses an export that takes or gives text, a list or a type of its own. Build and import such exports"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-OPERATOR-FIXITY, RT-NATIVE-CONSTRUCTOR-NUMBER-FROM-ITS-NAME, SPEC-NATIVE-LIBRARY-DATA-VALUES]
blocks: [LANG-CHECKED-CORE-HASH-COVERS-TEXT-CONSTANTS, LANG-NATIVE-REFUSAL-DOUBLES-WITH-EACH-PROJECTION]
github: null
origin: "Architect evt_j3awhhq8pxxt (AC-0 of SPEC-NATIVE-LIBRARY-DATA-VALUES). Native libraries, the stage after the first import (operator 2026-12-27). Steward-framed 2026-12-28."
---

# Exports with text and data

## Objective

`ken native-build --library` accepts exports over text and closed first-order data.
A program that imports the library matches on its results and gives the answers of a
build from source.

## Fixed inputs

- **The contract** is chapter 49 as SPEC-NATIVE-LIBRARY-DATA-VALUES leaves it, with
  the seed of the conformance-validator. Until it lands, sections 2 to 7 of
  `evt_j3awhhq8pxxt`.
- **Today** a `List Int`, a `String` or `Shape = Dot | Box Int Int` is refused, with
  "argument 1 is neither an Int nor a Bool". The programs are in
  `/workspaces/ken/tmp/stw-libdata/`.
- **Two traps that the Architect names** (section 9): a library's matches do not
  read the borrowed form of the program's arguments (`joins.rs:953`,
  `source.rs:4918`), and the test for a class must come before each unfolding step.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** Every case of section 8 of the ruling is a row, built and compared with
  the build from source and with `ken run`.
- **AC-2.** `f : List Bytes → ...` works with the program's own arguments.
- **AC-3.** The consumer names the library's constructors in a match, and a type
  that the library does not list can be held and handed back.
- **AC-4.** An archive of the old profile is refused at step 1; a changed order of
  constructors at step 4. Mutation: with the comparison of the type strings
  dropped, the second one links. CI is green.

## Stop

- One of the points under "Comes back to me" in the ruling.

Checks: 4 fired: the three refusals of today were measured. 8 fired: AC-2 is the
case that a library tested only with its own lists would pass by accident.
