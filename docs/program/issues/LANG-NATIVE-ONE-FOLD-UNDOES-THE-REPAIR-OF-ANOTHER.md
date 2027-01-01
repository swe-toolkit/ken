---
id: LANG-NATIVE-ONE-FOLD-UNDOES-THE-REPAIR-OF-ANOTHER
title: "A native fold reads a result that the program never asks for, because another fold in the same definition cannot become a function"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-OUTER-RESULT-INSIDE-A-MATCH-WITH-ITS-OWN, LANG-NATIVE-FOLD-THAT-ANSWERS-DATA-GROWS-THE-BUILD]
blocks: [LANG-NATIVE-FOLD-THAT-STAYS-IS-WALKED-TWICE, LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK]
github: null
origin: "Adversary 2027-01-01, evt_950stwvsf1rd (UNION-83): the repair of OUTER-RESULT holds only if every fold of the definition can become a function. Steward-framed the same day. L1."
---

# One fold does not decide for its neighbour

## Objective

A fold that reads a child's result inside the match on another container equals
`ken run` whatever other folds stand in the same definition.

## Fixed inputs

- **`sum` is the repaired shape** (a child that divides by zero and is not read
  if there is an operand). `total` is another fold over another type, with two
  children in a pair. `main` adds the two answers:

| Program | `ken run`, 0 to 3 operands | native |
|---|---|---|
| `w_sum`, `w_pairs`: each fold alone | | the same |
| `w_both`: `sum` and `total` | fault, 59, 91, 123 | fault for all four |
| `w_keys`: the other fold has `(_ : Int) × P` | fault, 61, 88, 115 | fault for all four |
| `w_plainpairs`, `w_apart` | | the same |

- **The refusal comes back too.** `w_ref_sum` builds alone. `w_ref_both`, beside
  `total`, stops with E0079, `checked_computational_ih_outside_its_frame`.
- **Ordinary code:** a fold outside a recursive function is written into the
  definition that calls it, so "the same definition" is often most of a program.
- **Cause, by reading (Adversary):** `define_folds` stops at the first fold that
  has no form as a function (`FoldStays` in `folds_as_functions.rs`), and
  `with_definitions` takes back every function made so far. Then
  `compiler_driver.rs` finishes the whole body with the results bound in front.
- **The contract:** chapter 42 §3.3. A child's result is evaluated where it is
  read.
- **The older ruling:** `evt_53tm29625951d` §5 sends the whole body back if a
  *definition* fails. It does not speak of a fold that has no form.
- **Programs:** `/workspaces/ken/tmp/adversary-scratch/one-fold-undoes-the-repair-of-another/`.
  Copy them before running them.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What stays and what goes back if one fold
  has no form as a function, also for a fold inside that fold and for one that
  calls it; and whether children in a pair can get a form at all.
- **AC-1.** `w_both`, `w_keys` and `w_ref_both` equal `ken run` for 0 to 3
  operands. So do the twins with the two folds in the other order, and with one
  fold inside the other.
- **AC-2.** A fold that stays as it was says so in the header of the test file,
  with its shape, and has a row.
- **AC-3.** The rows of OUTER-RESULT stay green. A body without such a neighbour
  gives the same object as before, measured at the handoff on the rows of this
  file and its neighbours. The same functions in another order count as the
  same, if the handoff names the program and the reason.
- **Mutation.** Taking back every function at the first fold without a form
  turns AC-1 red. CI is green.

## Stop

- Keeping one function would need a second copy of the other fold.

Checks: 9 fired: the pair alone, the second match alone and the separate
definition each have a control. 2 fired: the cause is by reading.
