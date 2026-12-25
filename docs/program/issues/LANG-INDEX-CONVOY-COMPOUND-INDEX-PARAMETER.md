---
id: LANG-INDEX-CONVOY-COMPOUND-INDEX-PARAMETER
title: "A match on v : Vec Nat (Suc (len n w)) is refused when an arm uses the tail with w, a parameter whose type names n: the arm gets a second copy of w"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary evt_50qjq6gbk2v5v, hunt of b944510a3; older than that landing. Reproduced by the Steward on 8f1564fb8. L1b language: elaborator gaps. Steward-framed 2026-12-25."
---

# A parameter in a compound index keeps its meaning in the arm

## Objective

This program checks. It is a single match, and the tail has the type
`Vec Nat (len n w)`:

```ken
fn t (n : Nat) (w : Vec Nat n) (v : Vec Nat (Suc (len n w))) : Nat =
  match v { VCons b h r ↦ len (len n w) r }
```

## Fixed inputs (main `b944510a3`)

- Refused with `K0004`: expected `Vec Nat (len @8 @1)`, found `Vec Nat (len @8 @7)`.
  The two sides agree on `n` and have two variables for `w`.
- The Adversary's 13 programs and `run.sh` are in
  `/workspaces/ken/tmp/adversary-scratch/index-term-over-dependent-parameter/`. Six
  are refused, among them the plain `tail` as a result, and an inner match on `w`
  whose arms are both `Zero`. Six controls check; one ill-typed twin is refused.
- **What it takes:** the index is a compound term, it mentions `w`, and the type of
  `w` mentions `n`. With `w` a `List Nat`, or at a constant length, it checks.
- **Contract:** spec 34 §3.3, "Other ordinary parameters retain their meanings".
- **Likely cause, read and not tested:** `compute_context_convoy`
  (`crates/ken-elaborator/src/elab.rs`) starts from every free variable of the index.
  It limits match fields to variables that the motive abstracts, and has no such
  limit for parameters.

If a fixed input is false on the landed base, stop and report the mismatch.

## Scope

`crates/ken-elaborator/src/elab.rs` and one test file with its
`scripts/ci-read-sets.d/<test-stem>.tsv` row. No kernel or `catalog/` change.

## Acceptance

- **AC-0 (Architect), before code.** Which variables may start the convoy, and why
  no program that checks today needs one that the rule removes.
- **AC-1.** The six refused programs check, and the values of two of them equal the
  expected number in the kernel. The controls keep their results.
- **AC-2.** For each of three programs, a twin that is wrong by one `Suc` is refused.
- **AC-3.** The repair undone, AC-1 is red. The catalog and the examples check as
  before: CI is green.

## Stop

- A catalog file is newly refused, or the inner-match programs have another cause.

Checks: 7 fired: the 13 programs were run on `8f1564fb8`, with the results above. 3
fired: no node in `docs/program/issues/` has a parameter in a compound index.
