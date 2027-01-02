---
id: LANG-NATIVE-MATCH-IN-AN-ARM-THAT-ANSWERS-A-FUNCTION
title: "A native build refuses a match in the arm of a match if both answer a function whose type names the number that is matched. factor stops there"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION]
blocks: [LANG-NATIVE-RECURSION-ANSWERS-DATA-WITH-A-FUNCTION]
github: null
origin: "language-implementer evt_5nbafks4ax5sm, 2027-01-01: factor's next refusal. Operator 2026-12-31: clear the common native refusals before Linux ABI II. L1b."
---

# A match in an arm, where the answer is a function with a proof

## Objective

A function that matches twice and answers a function that takes a proof about the
number builds natively and equals `ken run`. `factor` gets past its refusal.

## Fixed inputs

- **The smallest program** is `n_nest.ken` in
  `/workspaces/ken/tmp/stw-census93.w9xg/`. `c.sh KEN STATICLIB TAG NAME` compares
  it with `ken run` for 0 to 6 operands:

```ken
fn s (n : Nat) : (d : Nat) → Holds (small n) → Nat =
  match n {
    Zero ↦ λd p. d;
    Suc m ↦ match m { Zero ↦ λd p. Suc d; Suc k ↦ λd p. Suc (Suc d) }
  }
```

- **The refusal:** E0075, "checked-core body view … failed in lane
  unsupported_dependent_motive … uses unsupported dependent motive for `Nat`".
  Measured with the compiler of `61751598c`; `ken run` ends with 11, 12 and then 13.
- **The control** `n_flat.ken` has one `match` and the same type.
- **No recursion is needed for it.** In `factor` the function is `factor_fuel`, and
  the refusal comes only after
  `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION`.
- **Near rulings:** `evt_kmas5e1vzqhc`, `evt_74fh9260n50qd` and `evt_tcg4n483er45` on
  dependent motives, and `evt_1srh1cdpy8hjn` step 5, which puts a proof behind a
  match into its arms.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The step that leaves the inner match with a
  type that names the number, and the rule that removes or accepts it.
- **AC-1.** `n_nest` builds and equals `ken run` for 0 to 6 operands.
- **AC-2.** `examples/factor` builds and equals `ken run` on its recorded rows, or
  its next refusal is quoted with a small program.
- **AC-3.** A program in which the proof stands for work that faults is not built
  without its fault.
- **Mutation.** Without the rule AC-1 is red. CI is green.

## Stop

- A type that really depends on the number, as data of a family with an index, would
  be read as one that does not.
- A fault of `ken run` would be lost.

Checks: 4 fired: `n_nest` was built and run on `61751598c`, not read. 7 fired:
`n_flat` differs from it in one match.
