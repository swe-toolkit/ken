---
id: KERNEL-METHOD-TYPES-ARE-WELL-FORMED
title: "Nothing shows that the kernel builds a well-formed type for every arm of a match"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-RECURSIVE-OCCURRENCE-AT-ITS-OWN-PARAMETERS]
blocks: [LANG-NESTED-MATCH-CARRIES-EVIDENCE-NOBODY-ASKS-FOR]
github: null
origin: "Architect evt_7mwkbwcvqjhf2 and language-implementer evt_3x0b8x03cgw8m, after the proof of Bottom of evt_2mmnayvk3xdwz. Steward-framed 2026-12-28. Built by the Language ring; the kernel ring is down."
---

# Every arm of a match has a type that is a type

## Objective

A kernel test builds the method types of each kind of family that the kernel admits
and shows that they are well formed. If one is not, that is a hole like the one that
gave a proof of `Bottom`, and it is repaired first.

## Fixed inputs

- `method_type_in` (`crates/ken-kernel/src/inductive.rs`) builds the type of an arm,
  and nothing checks it. An ill-formed one was the way to the proof of `Bottom`.
- **A check at each match was tried and dropped.** `classify` on the method type in
  `infer_elim` refuses `Data/Serialization/JsonText.ken.md` and a five-line program,
  both sound: "cannot infer an introduction form". It meets a bare `λ` and has no
  type to hold it against. The false proof gets the same answer, so that answer says
  nothing.
- **One look at the declaration covers every match.** With variables for the
  parameters and for the motive, a method type at a use is an instance of it. The
  rows of `recursive_occurrence_at_own_parameters` do this for a motive in `Type 0`.
- For families under a `λ`, `method_type_in` gives an error today; a match on them is
  refused.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The test covers every family of the prelude and one family for each form
  that positivity admits: a field, a function's result, either half of a pair, inside
  another family, inside a family of itself, with an index, at several levels. Each
  with a motive in `Type` and one in `Ω`.
- **AC-2.** An answer that rests on a bare `λ` is not counted as well formed: the
  test gives the term its type, or the row names the form as not shown.
- **AC-3.** Once, in a scratch build, the same question is asked of every family of
  the catalog. The handoff gives the number asked, shown and not shown. No scan stays
  in the repository.
- **Mutation.** Without `check_own_parameters` a family at another parameter turns
  the test red, with an answer that its sound twin does not get. CI is green.

## Stop

- A method type is refused for another reason than a bare `λ`. It goes to the
  Architect at once, before anything else in this package.

Checks: 8 fired: the dropped guard gave the sound and the unsound program one answer,
so AC-2 and the mutation ask for two different ones.
