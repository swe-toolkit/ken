---
id: LANG-NATIVE-PROOF-ABOUT-A-COMPUTED-NUMBER
title: "A native build does not end when a named value holds a proof about a number that takes long to compute"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED]
blocks: []
github: null
origin: "Architect evt_6e070se3q4rbg, section 5; repeated by the Steward on UNION-36's compiler, who framed it 2026-12-28."
---

# The build does not compute what the program computes

## Objective

A program that names a value with a proof about its own computed number builds
natively in the time that the same program without the proof takes.

## Fixed inputs

```ken
data Held : Type where { MkHeld : (k : Int) → Equal Int k k → Held }
let h : Held = mk (heavy n) in …
```

- **`held.ken`** in `/workspaces/ken/tmp/stw-ctorfind.0Gwf/`: the build had not
  ended after 60 s here, nor after 100 s and with 6 GB for the Architect. `ken
  run` answers.
- **Likely cause, from reading only:** `mk (heavy n)` is reduced to
  `MkHeld (heavy n) Refl`, so each later question about the type of the proof reduces
  `Equal Int (heavy n) (heavy n)`, which computes `heavy n`.
- **Limit memory in every probe:** `ulimit -v 5000000`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The step that computes, by measurement, and the
  smallest change that asks about a proof without reducing its sides.
- **AC-1.** The program builds within twice the time and memory of its twin
  without the proof, and equals `ken run`. A second row has the proof two fields
  deep.
- **AC-2.** `heldo.ken` (the value inside `Some`) still builds.
- **Mutation.** The old question turns AC-1 red by its limit. CI is green.

## Stop

- The erasure would have to take a value for a proof without knowing that its type is
  one.

Checks: 4 fired: the build was repeated here with the compiler of UNION-36.
