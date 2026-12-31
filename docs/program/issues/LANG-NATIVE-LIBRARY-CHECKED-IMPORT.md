---
id: LANG-NATIVE-LIBRARY-CHECKED-IMPORT
title: "No program can call a separately compiled Ken library. Build a program against a library's archive, companion and saved exports with the library's source absent, refuse before linking on any failed check, and link the exact archive that was checked"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LIBRARY-EMIT, RT-NATIVE-LIBRARY-SAVED-EXPORTS, KERNEL-RECHECK-SAVED-EXPORT, SPEC-SAVED-EXPORT-FORMAT]
blocks: [LANG-NATIVE-LIBRARY-OPERATOR-FIXITY, SPEC-NATIVE-LIBRARY-DATA-VALUES, RT-NATIVE-CONSTRUCTOR-NUMBER-FROM-ITS-NAME, LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS]
github: null
origin: "Native libraries Stage 2, consumer half (operator 2026-12-05, approving the post-Linux-ABI roadmap: \"yes to all three\"). AC-0 ruled 2026-12-28, evt_5c692qvnre7wb. Steward-filed per COORDINATION section 2."
---

# Import and link one checked library

## Objective

Program C, built from library L's archive, companion and saved exports alone,
gives the same answers as C built with L's source. A library that was exchanged
for another is refused before the linker runs.

## Settled by AC-0

The report is `evt_8mepjctfbtxf`, the ruling `evt_5c692qvnre7wb`. Sections 1 to 5 of
the ruling are the contract for the code. In short:

- **One pin.** `ken native-build` takes `--import-library` with two words: the
  companion's path and its `companion_hash`. That digest covers every other field.
  Before this, a foreign archive with a companion written for it passed every check.
- **The provider's package does not travel**, and the step that compared dependency
  hashes goes.
- **One pass** of the saved-export reader puts the exports into C's environment
  before any source of C. An assumption of the prelude is reported; any other is
  refused. `f` stays transparent for C's proofs.
- **A call of `f`** is a primitive operation whose name is the native name. Neither
  `f` nor its helpers appear in C's object.
- **No change** of the kernel, the saved export or the companion's fields.

The text of `/spec` follows in `SPEC-LIBRARY-IMPORT-ONE-PIN`. The code does not wait
for it: section 6 of the ruling fixes the words.

## Acceptance

- **AC-1.** Both builds of C return `42` and `9223372036854775809`. C's object
  refers to the derived name and has no lowered unit for `f`. The `x + 2` control
  returns `43` and `9223372036854775810`.
- **AC-2.** The seven rows of section 4 of the ruling: a loop on a value above
  `2^63`, `f` given to `map`, `Int` with `Bool`, a call that is used twice, a
  division by zero beside another fault, two exports and two libraries that share
  names, and a theorem of C that holds by unfolding `f`.
- **AC-3.** The five refusals of section 6, each at its own step and before the
  linker runs. The trust report has exactly the three lanes of spec 49 §7.3.
- **AC-4.** A program without a library gives the same object as before.
- **Mutation.** The pin comparison dropped: row 1 links. The archive digest skipped:
  row 3 links. The test for postulates dropped: row 4 builds. CI is green.

## Stop

- Any point of section 5 of the ruling: it goes back to the Architect.

Checks: 7 fired: a foreign archive with a matching companion is refused by the one
pin. 8 fired: under the old pins the same case passes all seven steps.
