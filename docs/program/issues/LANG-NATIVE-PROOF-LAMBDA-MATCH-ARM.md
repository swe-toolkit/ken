---
id: LANG-NATIVE-PROOF-LAMBDA-MATCH-ARM
title: "native-build refuses a match whose arms are functions of a proof, such as λp. Suc (s m p), with E0079, and a recursive result applied to a premise with E0074. ken run accepts both"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE]
blocks: []
github: null
origin: "Architect evt_5wa565pv5hbg3, successor B of LANG-NATIVE-ERASURE-RECURSIVE-PREMISE; measured by language-implementer in evt_5bytfw8q6hktf. L1b language. Steward-framed 2026-12-22."
---

# A match arm may be a function of a proof

## Objective

A checked `match` on `Nat` whose arms take a proof and then recurse builds
natively and equals the interpreter.

## Fixed inputs (measured at `e60f526ca`)

- **The program** is `h3_single_match.ken` in
  `/workspaces/ken/tmp/language-erasure-recursive-premise-e60f526ca/ken/`:
  one match on `Nat` with arms `λp. Suc (s m p)`. It is refused with `E0079`,
  and the predecessor's repairs do not change that.
- **A second refusal on the same shape:** a recursive result applied to a
  premise, `(recursive result for xs) q`, stops with `E0074` "computational IH
  application result". The site is `ComputationalIHTemplateCollector`, which
  infers a hypothesis application's type in the opaque view
  (`compiler_driver.rs:2286` at that base). Repaired alone it would build
  nothing: the next stop is the `E0079`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: why the arm is refused, and one repair
that covers both refusals. Then the repair.

## Acceptance

- **AC-1.** `h3_single_match.ken` and a program that applies a recursive
  result to a premise build natively and equal the interpreter.
- **AC-2.** The proof argument is absent from the emitted call; name the row
  that shows it. CI is green.
- **Mutation.** Typing the hypothesis in the opaque view again reddens
  AC-1's second program.

## Stop

- The repair drops an argument that is present at run time.

Checks: 4 fired: the shape is checked Ken source. 9 fired: the Architect ran
the hypothesis form with an acyclic premise and with a plain `Nat`, and
neither builds.
