---
id: RT-NATIVE-KEPT-FUNCTION-WITH-A-RUN-TIME-MATCH
title: "One match in a small function stops it and every function that calls it from being compiled once: builds that took 4 seconds are refused as too large or do not end"
status: merged
owner: runtime
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-KEPT-FUNCTION-MEASURED-WITHOUT-ITS-CONSTANTS]
blocks: [RT-NATIVE-KEPT-FUNCTION-FOLD-OF-TWO-PARAMETERS, RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR]
github: null
origin: "Adversary evt_7cgmtcjhvgj49 on UNION-26 (c0167dec3), a regression. Reproduced by the Steward 2026-12-27. Steward-framed 2026-12-27."
---

# A match that no constant decides does not stop a function from being kept

## Objective

A program that built before `RT-NATIVE-KEPT-FUNCTION-NEEDS-ITS-ARGUMENT` builds
again in about the same time and size, and the programs that package repaired
still build.

## Fixed inputs

- **The programs** and `run.sh KEN LIB_A` are in
  `/workspaces/ken/tmp/adversary-scratch/one-match-keeps-every-caller-out/`. `f0`
  is a large function with one special match. Each of `f1` to `f8` calls the one
  before twice.

| Program | The match in `f0` | `806f68478` | `c0167dec3` |
|---|---|---|---|
| `control-plain8` | answers a plain type | 4 s | 4 s |
| `indexed8` | answers `Vec (Suc Zero)` | 4 s | N0002, "too large", after 62 s |
| `fold4` | folds a tree with its children in a list | 4 s, 1.5 MB | 17 s, 3.2 MB |
| `fold8` | the same | 6 s | not ended after 110 s |

- **One such function called 30 times**, without a chain: 4 s and 1.7 MB before,
  41 s and 4.2 MB now.
- **The package before this one does not cover it.** With its rule, `indexed8` is
  refused in the same words after 23 s, `fold8` has not ended after 100 s, and
  `fold4` takes 11 s (`evt_zdf9gaqtr4x1`).
- **Cause, from reading:** `needs_a_form`
  (`crates/ken-elaborator/src/omega_erasure/kept_functions.rs`) says yes to every
  match whose answer is not `plain`, and to every match that recurs, also where no
  constant argument decides it. A function that is not kept stands written out in
  its caller, so the caller fails the same test.
- **The fold's reason may be gone.** It was a refusal on `5fb93405b`. `fold4` and
  `fold8` build since UNION-25.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The rule: which matches still need the
  constant, and why a match that no constant argument reaches does not. Say
  whether the exception for folds can go.
- **AC-1.** `indexed8`, `fold4`, `fold8` and the function called 30 times build,
  equal `ken run`, and take no more than a quarter longer than on `806f68478`.
- **AC-2.** The rows of the two packages before this one stay green, and the
  functions kept in `env`, `mv` and `cp` stay the same by name, or each change is
  explained. `env` builds.
- **AC-3.** A row for each kind of match, with a chain long enough that the build
  is refused or does not end without the repair. CI is green.

## Stop

- A program that builds on `c0167dec3` is refused by every rule that repairs
  these.

Checks: 9 fired: `control-plain8` differs from `indexed8` only in the type that
the match answers. 7 fired: the compiler of the package before this one was tried
on `indexed8` and refuses it.
