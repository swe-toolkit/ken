---
id: SPEC-SAVED-EXPORT-FORMAT
title: "The format of a saved export has no text in the specification: write it before a second program reads it"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: [KERNEL-RECHECK-SAVED-EXPORT]
blocks: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT, LANG-SAVED-MODULE-IN-MEMORY, LANG-CHECK-LOADS-SAVED-MODULES, RT-NATIVE-LIBRARY-SAVED-EXPORTS, SPEC-LIBRARY-IMPORT-ONE-PIN]
github: null
origin: "Architect evt_t6x2wt45kcw5 section 6.2, ruling KERNEL-RECHECK-SAVED-EXPORT. Steward-framed 2026-12-27."
---

# The saved export, in the specification

## Objective

`/spec` says what a saved export holds, which checks a reader makes and in which
order, and what its digest covers, so that a second reader can be written from it.

## Fixed inputs

- **The format** is the Architect's ruling `evt_t6x2wt45kcw5`, sections 1 to 3, as
  `KERNEL-RECHECK-SAVED-EXPORT` lands it. Where the two differ, the landed one
  counts.
- **The digest** is SHA-256 over the whole export. The octets of the root alone do
  not fix it: they hold the names of what it depends on, not the contents.
- **Chapter 49** fixes the package that a library was built from by a 64-bit FNV
  value, and chapter 46 itself says that this is no authentication.

## Acceptance

- **AC-1.** A chapter or a section states the order of the file, the rule for
  names and for literals, the checks in order and the refusal of each, and the
  limit on depth. Every sentence agrees with the landed reader.
- **AC-2.** Chapter 49 says how a library's companion fixes the saved export: by
  the SHA-256 digest, or by another value with a reason.
- **AC-3.** It says that an open obligation comes back as an ordinary assumption:
  it is reported, but not as open.
- **AC-4.** A conformance seed for each kind of refusal.

## Stop

- The text would need a check that the landed reader does not make.

Checks: 4 fired: the package waits for the reader to land, so that the text can be
checked against it.
