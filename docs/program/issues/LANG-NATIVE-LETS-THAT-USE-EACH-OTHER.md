---
id: LANG-NATIVE-LETS-THAT-USE-EACH-OTHER
title: "The time and the memory of a native build double with every name that uses the names before it twice: 40 such names in front of a value do not build"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE]
blocks: []
github: null
origin: "Adversary evt_7mhjapqph1ns7 (hunt of UNION-46), 2026-12-29. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# Names that use the names before them

## Objective

A function that names values with `let`, where each name uses earlier names any
number of times, builds natively in a time that grows with the length of its text.

## Fixed inputs (compiler of `cde8f2423`; `e41e172cb` behaves the same)

```ken
let v0 : Int = n in let v1 : Int = add_int n (1 : Int) in
let v2 : Int = add_int v1 v0 in let v3 : Int = add_int v2 v1 in
… mod_int v39 (200 : Int)
```

| names | processor time of the build | object file |
|---|---|---|
| 16 | 1.1 s | 48,176 |
| 20 | 1.2 s | 50,968 |
| 24 | 1.7 s | 53,784 |
| 28 | 5.9 s | 56,832 |
| 40 | runs out of memory at 4 GB | none |

- **The program that comes out is right and small:** its size grows evenly. Only the
  build repeats work, so a step takes the chain apart as if each use were a copy.
- **It is not the check:** `ken check` takes 0.5 s for 40 links that are used twice.
- **Controls:** 60 names that each use the one before once, and 60 names that do not
  use each other and are each used twice, build in about 1.1 s.
- The rows of `RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE` have names that do not use
  each other, so they cannot show it.
- Programs:
  `/workspaces/ken/tmp/adversary-scratch/names-that-use-the-name-before-them/`. Keep
  `ulimit -v 4000000`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Name the step, or the steps, by measurement, and tell the Architect
  before code if the repair changes what is kept as a `let` or written out.
- **AC-1.** Rows for the chain with 40 and with 200 names, and for 40 names that use
  the one before twice, equal to `ken run`. The time from 100 to 200 names is stated
  and grows by a factor of four at most.
- **AC-2.** The same with a record, a `Bool` and a `Bytes` among the names, and with
  a `match` on one of them.
- **AC-3.** The programs of `examples/` that build natively give the same objects.
- **Mutation.** The old step turns AC-1 red by a limit of time or memory. CI is
  green.

## Stop

- The repair would evaluate a name twice, or drop one that can fault.

Checks: 4 fired: six of the programs were built here. 3 fired: `docs/program/issues`
has no package for it; the growth of the checker with the number of names is another
step.
