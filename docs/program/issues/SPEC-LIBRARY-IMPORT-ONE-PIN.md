---
id: SPEC-LIBRARY-IMPORT-ONE-PIN
title: "Spec 49 lets a foreign archive pass all seven checks before a library is linked: a program pins the library's identity and meaning, but nothing that covers the archive"
status: merged
owner: spec
size: S
tier: T1
gate: architect
depends_on: [SPEC-SAVED-EXPORT-FORMAT, RT-NATIVE-LIBRARY-EMIT]
blocks: []
github: null
origin: "runtime-implementer evt_8mepjctfbtxf section 2, AC-0 of LANG-NATIVE-LIBRARY-CHECKED-IMPORT; Architect evt_5c692qvnre7wb section 6. Steward-framed 2026-12-28."
---

# A program names a library by one digest

## Objective

Chapter 49 asks a program for one value for each library, `companion_hash`. It covers
the archive, the saved exports and every other field. The chapter and its seed refuse
an exchanged archive at the second step.

## Fixed inputs

- **The gap.** With the pins of today, L's true identities, L's true saved exports,
  another archive and a companion with that archive's digest pass all seven steps.
- **The text** is section 6 of the ruling `evt_5c692qvnre7wb`: the changes of §1, §2,
  §2.2, §5, §6, §7.2 and §7.3. It replaces the Stage 1 ruling on separate pins.
- **The import set** of §5 is the one that the library build on main allows:
  `free`, `malloc`, `ken_text_v1_nfc`, and five names of `ken_activation_v1`.

## Acceptance

- **AC-1.** The chapter says what section 6 of the ruling says, and no other sentence
  of chapters 46, 48, 49 or 63 still asks for a provider pin, for the provider's
  package beside the companion, or for the step on dependency hashes.
- **AC-2.** `conformance/runtime/seed-native-library-contract.md` has the five
  refusals of the new §7.2, each at its step, the new first lane, and the pin of
  AC-1. The foreign archive with a companion of its own is the first row.
- **AC-3.** The eight names are compared with the constant in the library build.

## Stop

- The ruling's text contradicts another chapter in a way that needs a choice.

Checks: 7 fired: the exchanged archive is refused at step 2 under the new text.
