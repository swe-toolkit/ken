---
id: LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE
title: "native-build refuses a match whose result type carries an equation or proof about its index (E0075 unsupported_dependent_motive), so a function that recurses on an indexed value under a premise does not build. ken run accepts it"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-ERASURE-RECURSIVE-PREMISE]
blocks: [LANG-NATIVE-ARGUMENT-OF-AN-ARM-HAS-TWO-NAMES]
github: null
origin: "Architect evt_5wa565pv5hbg3, successor A of LANG-NATIVE-ERASURE-RECURSIVE-PREMISE; measured by language-implementer in evt_5bytfw8q6hktf. L1b language. Steward-framed 2026-12-22."
---

# A match motive may carry an erased premise

## Objective

A match whose answer type follows its value, or carries a premise about it, builds
natively and prints what `ken run` prints.

## Fixed inputs (measured at `e60f526ca` with the predecessor's prototype)

- **The programs** are `r1_arrow.ken`, `r2_nat.ken` and `r3_lambda.ken` in
  `/workspaces/ken/tmp/language-erasure-recursive-premise-e60f526ca/ken/`.
  Each is refused at `s` with `E0075` `unsupported_dependent_motive`. The
  predecessor lands them as sentinels at that refusal.
- **Two motives cause it:**
  - the outer match has `Π(Eq ..). Π(y : Fin k). Π(p : Eq Bool (feq k x y)
    True). Nat`, the accepted convoy telescope with one more erased premise;
  - the inner match has a motive that is itself an eliminator on the index. It
    gives one function type for `Zero` and another for `Suc`, and the
    classifier has no reading for it.
- Allowing trailing `Eq` binders gets past the outer motive; the inner one is
  then refused. What comes after the inner one is not known.
- The refusal does not need the premise to be used or passed on.
- **2026-12-31, with the compiler of PARTLY-APPLIED:** the three programs are still
  refused at `s`. `examples/factor` stops at `factor_fuel`, `tsort` at `fin_elements`
  of `Data.Finite.Finite`, `sha256sum` at `padding_plan`, each with this message for
  `Nat` (a compiler of the same day, `/workspaces/ken/tmp/stw-refused.NHY2/res`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling (Architect `evt_kmas5e1vzqhc`, 2027-01-01)

- Both halves are one package: the reading of the motive (its section 1), and the
  arguments that go into the arms, with one writer for the binders (section 2).
- `r1_arrow`, `r3_lambda` and `factor_fuel` also answer a function. That is refused
  without any dependent type, and it belongs to
  `LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION`.
- An argument that can fault does not move in front of the match.

## Deliverable

AC-0, to the Architect before code: the reading of each motive, and the first
refusal, if any, after both are read. Then the repair.

## Acceptance

- **AC-1.** `r2_nat` and the rows of section 4 of the ruling build natively and
  equal the interpreter. `r1_arrow` and `r3_lambda` are sentinels at their next
  refusal; each names the package that retires it.
- **AC-1b.** The three examples are built once each; the next first refusal of each
  is quoted, or it builds.
- **AC-2.** A motive whose branches differ in a type that is present at run
  time is still refused; name the row. CI is green.
- **Mutation.** Reading the `Suc` branch's type for both branches reddens a
  named row.

## Stop

- The repair treats a premise as erased without the classifier's proof that
  it is one.
- A new first refusal after both motives. Report it; do not build past it.

Checks: 4 fired: the shape is checked Ken source that runs under `ken run`.
8 fired: accepting every eliminator motive would also pass AC-1, so AC-2 keeps
a refused one.
