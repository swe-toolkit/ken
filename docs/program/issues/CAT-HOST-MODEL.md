---
id: CAT-HOST-MODEL
title: "A catalog package that runs an action against a pure model of files and the console, with the laws that a proof about a tool needs"
status: merged
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [SPEC-HOST-MODEL, LANG-HOST-ANSWERS-DESCRIBED]
blocks: [APP-COREUTILS-CAT-IS-PROVED, CAT-SYSTEM-IO-OPERAND-SOURCE, CAT-HOST-MODEL-OPENING-THAT-CHANGES-A-FILE]
github: null
origin: "Operator 2026-12-31: \"yes, schedule the host model and cat proofs, and include proofs in the coreutils program in addition to breadth and GNU equivalence.\" Steward-framed the same day. L3."
---

# The host as a pure function

## Objective

The package of `SPEC-HOST-MODEL` exists, its laws are proved, and a small
program that copies a file to standard output is proved against it.

## Fixed inputs

- **The contract** is `SPEC-HOST-MODEL`; its laws decide when the package is
  complete.
- **What names private operations stands in the prelude already**
  (`LANG-HOST-ANSWERS-DESCRIBED`). This package holds the world, `says` and
  `after`, and the laws of the wrappers that ask once and of `repeat_turns`.
- **The sentence in `Capability.System.IO`** that no law can say that a loop
  asks the host once for each answer is no longer true and goes.
- **Checking cost counts:** every tool that is proved imports the package. The
  handoff gives the time of `ken check` for it.

## Acceptance

- **AC-1.** Every law of the contract is a theorem, with no `Axiom` and no
  postulate of the package's own.
- **AC-2.** A program of about 30 lines opens a file, copies it in pieces and
  closes it. Theorem: it writes the content of the file, for every content,
  every size of piece and every short read and short write.
- **AC-3.** The same program run by `ken run` on five real files, one empty and
  one missing, does what the model says.
- **AC-4.** No tool builds differently: a program that does not import the
  package is unchanged, and one that does carries none of it in its native code.
- **Mutation.** The program with one fault (a piece written twice) makes the
  theorem fail to check. CI is green. A close that is left out is no fault that
  the model can see: the language closes the file itself.

## Stop

- A law of the contract is false for the operations as they are.

Checks: 4 fired: both things it depends on are framed and have a probe.
