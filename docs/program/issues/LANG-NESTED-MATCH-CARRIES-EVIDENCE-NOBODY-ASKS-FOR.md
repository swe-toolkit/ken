---
id: LANG-NESTED-MATCH-CARRIES-EVIDENCE-NOBODY-ASKS-FOR
title: "A match inside a match is refused with a message about positivity, though no arm recurses, when the inner type holds itself inside a list"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [KERNEL-METHOD-TYPES-ARE-WELL-FORMED]
blocks: []
github: null
origin: "Architect evt_1bkc8a4f9pxmv and evt_54s9jrdgnzhwe, found in KERNEL-METHOD-TYPES-ARE-WELL-FORMED. Steward-framed 2026-12-28. L1b."
---

# An inner match takes only the evidence that an arm uses

## Objective

This program checks, and equals its form with the inner match in a function:

```ken
data Rose a = End a | More (List (Rose a))
data X = Leaf Int | Mk (Rose X)
fn f (x : X) : Int = match x {
  Leaf n ↦ n; Mk r ↦ match r { End y ↦ 1; More rs ↦ 2 } }
```

## Fixed inputs (UNION-43)

- It is refused with K0007, a message about positivity, although `f` never calls
  itself and both types are admitted.
- **Cause:** the inner match carries the evidence `All_Rose` along. That is a match
  on a generated `All` family whose host holds itself inside another family. The
  kernel builds no method type for it (14 §1, §3.2), and that is right.
- With the inner match in a function of its own the program passes, also when the two
  functions call each other.
- 3 of the Architect's 12 programs are refused this way:
  `/workspaces/ken/.scratch/arch-allsup/` (`e.ken` is the one above, `k.ken` and
  `m.ken` the way out).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The three programs check, and those that run equal the form with a
  function. The elaborator leaves the evidence out where no arm asks for it; the
  kernel does not change.
- **AC-2.** Where an arm does ask for it, the refusal names the inner match and says
  that a function of its own is the way out. A row pins it.
- **AC-3.** One sentence in 14 §1 (the Spec enclave writes it): an eliminator of a
  generated `All` family whose host holds itself inside another family is refused.
- **Mutation.** With the evidence always carried, AC-1's rows are red. CI is green.

## Stop

- An arm that does not name the evidence needs it for its termination check.

Checks: 7 fired: the form with a function passes today, so the evidence is what
refuses. 8 fired: AC-1 compares answers, not only that the program checks.
