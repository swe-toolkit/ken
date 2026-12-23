---
id: SPEC-EVALUATION-UNREAD-RECURSIVE-RESULT
title: "Chapter 42 says a method is applied to its recursive results and does not say that an unread one is not evaluated. State it, so both lanes answer to one rule"
status: merged
owner: spec
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect ruling evt_35ez6eb1tra6e, RT-INTERP-NESTED-PATTERN-RECURSION-DOUBLES AC-0. Steward-framed 2026-12-23."
---

# An unread recursive result is not evaluated

## Objective

Section 3.3 of the evaluation chapter (`42`) states that a recursive result
which the selected method does not read is not evaluated, so it cannot fault.

## Fixed inputs

- The ruling: "unread" means that the variable does not occur in the selected
  method, following a nested match into its arms. A result read in only one arm
  counts as read.
- Section 2's strict-fault rule covers computations that the program contains,
  such as an unread `let`. It does not change.
- The recursive result is made by the elaborator; the source never asks for it.

If the section already says this, or says the opposite, stop and report it.

## Acceptance

- **AC-1.** The sentence is in section 3.3 and agrees with section 2. CV and
  Architect review, then a Decision.
- **AC-2.** The conformance corpus has one case, in the chapter's existing
  seed: a match with a nested pattern whose first entry answers and whose
  second would divide by zero. It answers; the same division under an unread
  `let` still faults.

## Stop

Hand back if the wording needs a change to section 2.

Checks: 8 fired: the `let` case separates "an unread recursive result is not
evaluated" from "nothing unread is evaluated".
