---
id: LANG-NATIVE-CONSTRUCTOR-VALUES-THAT-USE-EACH-OTHER
title: "A chain of names that hold constructor values doubles a native build with every name: 24 of them do not build"
status: ready
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN]
blocks: [LANG-NATIVE-NAMES-INSIDE-AN-ARGUMENT]
github: null
origin: "Adversary evt_30d26sbdwqfmk (hunt of UNION-54), 2026-12-29. Repeated by the Steward. Steward-framed 2026-12-29. L1b."
---

# Constructor values that use the values before them

## Objective

A function that names constructor values with `let`, where each uses the ones before
it, builds natively in a time and to a size that grow with the length of its text.
`LANG-NATIVE-LETS-THAT-USE-EACH-OTHER` did this for numbers, pairs and records.

## Fixed inputs (compiler of `cf0e938af`, UNION-54)

```ken
data Two = MkTwo Int Int
let v1 : Two = MkTwo (match v0 { MkTwo _ b ↦ add_int b (1 : Int) })
                     (match v0 { MkTwo a _ ↦ add_int a (2 : Int) }) in
let v2 : Two = MkTwo (match v1 { … }) (match v1 { … }) in …
```

Processor time of the build, and what comes of 24 names at a limit of 4 GB:

| names | `data Two` | `Option Int`, read twice | `Bool` that decides the next |
|---|---|---|---|
| 12 | 3.0 s | 1.6 s | 1.3 s |
| 14 | 9.3 s | 3.2 s | 1.9 s |
| 16 | 37.4 s | 9.9 s | 4.8 s |
| 24 | out of memory | out of memory | out of memory |

- **The programs that come out are right and small** (`data`: 53 to 55 KB).
- **It is not a regression.** UNION-53 fails on the same programs.
- **A second form doubles the program too:** `let v1 : Tree = Node v0 v0 in …`. 8
  names give an object of 439 KB, 12 are not done in 30 s, 24 run out of memory. A
  constructor whose fields compute nothing is written out at each use by an earlier
  decision (`LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED`, AC-3).
- **Controls, which build and answer as `ken run`:** the same chain as a record, 100
  names; the same `data` with one `match` around the new value, 100 names;
  `Node v0 (Leaf n)`, 100 names, 165 KB.
- **Where, not proved:** for `data`, samples of the stack lie in `normalize_in` and
  in `Scope::bind`, which gives the kernel the text of each name as it is written.
  For `Node v v`, `StrictHead::enter` in `omega_erasure.rs`.
- Programs:
  `/workspaces/ken/tmp/adversary-scratch/values-that-use-the-value-before-them/`
  (`gen.py KIND N`, `run.sh`). Keep `ulimit -v 4000000`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Run the programs on the base first: the packages before this one may have
  moved them. Name the step for each of the four forms by measurement, and tell the
  Architect before code. If `Node v v` needs another repair than the other three, say
  so in the thread; it then becomes its own package.
- **AC-1.** Rows with 24 and with 100 names for `data`, `Option` and `Bool`, equal to
  `ken run`. The time from 50 to 100 names is stated and grows by a factor of four at
  most.
- **AC-2.** The same for `Node v v` with 24 names, read along one path. The size of
  the object is stated and grows evenly.
- **AC-3.** A field that can fault faults when `ken run` faults, and only then.
- **AC-4.** The programs of `examples/` that build natively give the same objects, or
  the handoff names each that changed, with both sizes.
- **Mutation.** The old step turns AC-1 red by a limit of time or memory. CI is
  green.

## Stop

- The repair would evaluate a name twice, or drop one that can fault.

Checks: 4 fired: ten of the programs were built here with the compiler of UNION-54;
four of them run out of memory, three controls build. 3 fired: `docs/program/issues`
has no package for a chain of constructor values.
