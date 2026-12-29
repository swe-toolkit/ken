---
id: LANG-NATIVE-NAMES-INSIDE-AN-ARGUMENT
title: "Names that use each other double a native build when they stand inside an argument: 24 names of numbers do not build"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CONSTRUCTOR-VALUES-THAT-USE-EACH-OTHER]
blocks: []
github: null
origin: "Adversary evt_6mmx20b1qa63f (hunt of UNION-54), 2026-12-29. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# Names inside an argument

## Objective

A chain of `let` names builds natively in a time that grows with the length of its
text wherever it stands, also inside an argument.
`LANG-NATIVE-LETS-THAT-USE-EACH-OTHER` did this for names in front of a value.

## Fixed inputs (compiler of `cf0e938af`, UNION-54)

```ken
fn answer (n : Int) : Int =
  mod_int (let v0 : Int = n in
           let v1 : Int = mod_int (add_int v0 (add_int v0 (1 : Int))) (999 : Int) in
           … v23) (200 : Int)
```

- **24 names run out of memory at 4 GB;** 20 take 7.5 s of processor time, 16 take
  1.5 s. In front of the value, 24 names take 1.2 s and 100 names 1.4 s.
- **Naming the result does not help:** `let r : Int = (let v0 … in v23) in …` fails
  too.
- **They fail with 24 names as an argument of** `add_int`, `leq_int`, `eq_int`,
  `mod_int`, and of a small function.
- **They build** as a field of `Some` and as one side of a pair.
- **It is not a regression.** UNION-53 fails on the same programs.
- **An ordinary program builds:** six calls, one inside the other, of a function with
  three such names (`in_real.ken`, 5 s, with the check).
- **Where, not proved:** 542 of 707 samples of the stack lie in `whnf_admitted`,
  called from `StrictHead::head`. For an application whose head is a built-in
  operation, `omega_erasure.rs` gives the whole application to the kernel, which
  writes each name out at each use. Names in front go through `StrictHead::enter`.
- Programs: `/workspaces/ken/tmp/adversary-scratch/names-inside-an-argument/`
  (`gen.py PLACE N`, `run.sh`) and
  `/workspaces/ken/tmp/stw-argchain.lst1/in_real.ken`. Keep `ulimit -v 4000000`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Run the programs on the base first: the package before this one may have
  repaired them. If all build, land the rows of AC-1 and close. If not, tell the
  Architect the step before code.
- **AC-1.** Rows with 24 and with 100 names for: an argument of `mod_int`; a test
  that a `match` decides on; an argument of a small function; a named result that is
  used once. Each equals `ken run`. The time from 50 to 100 names is stated and grows
  by a factor of four at most.
- **AC-2.** The order of what can fault stays: a row where the first argument divides
  by zero, and one where the second does.
- **AC-3.** The programs of `examples/` that build natively give the same objects, or
  the handoff names each that changed, with both sizes.
- **Mutation.** The old step turns AC-1 red by a limit of time or memory. CI is
  green.

## Stop

- The repair would evaluate a name twice, or drop one that can fault.

Checks: 4 fired: nine programs were built here with the compiler of UNION-54; three
of them run out of memory. 3 fired: `docs/program/issues` has no package for names
inside an argument.
