---
id: LANG-NATIVE-KEPT-RECORD-HAS-NO-TYPE
title: "An unoptimized native-build panics on a program that keeps the answer of a function over a record in a let"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED]
blocks: []
github: null
origin: "Adversary evt_3s2n8med35agj, point 1 (hunt of UNION-41; older than it). Steward-framed 2026-12-28. L1b."
---

# A kept value has its type

## Objective

The program below builds with an unoptimized compiler too, and equals `ken run`.

## Fixed inputs (`8ddd9377a`)

```ken
def Two = (_ : Int) × Int
record R { a : Int, b : Int }
fn g (r : R) : Two = match leq_int r.a (5 : Int) {
  True ↦ ((r.a, r.b) : Two); False ↦ ((r.b, r.b) : Two) }
fn answer (n : Int) : Int =
  let z : Two = g ({ a = n, b = add_int n n } : R) in add_int z.1 z.2
```

| Program | Unoptimized | Optimized |
|---|---|---|
| as above | panic, "a kept value does not have its type: cannot infer an introduction form" | builds, right |
| a pair type in the place of the record | builds, right | builds, right |
| no `let`: `(g ..).1` | builds, right | builds, right |

- **Place:** the assertion in `Scope::bind`, `omega_erasure.rs`. It says that a kept
  value has its type once `reascribe_motives` has hinted it. For this program, which
  the kernel accepts, that is false.
- Compilers since UNION-24 at the latest panic; UNION-18 refused the program with
  E0075. No wrong answer is known: the optimized build leaves the variable without a
  value.
- 2 of 45 random programs over pairs, records and data hit it.
- Programs: `/workspaces/ken/tmp/adversary-scratch/kept-record-argument-panics/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** The kept value of this program gets its type. A row builds the program
  with the test compiler and equals `ken run` for 9 and 32.
- **AC-2.** The assertion stays, and it holds for the two random programs (seeds 31
  and 41 of `lv.py`) as well.
- **Mutation.** Without the repair the row panics. CI is green.

## Stop

- The value has no type that the hints can give. Then the Architect rules whether the
  assertion or the value is wrong.

Checks: 7 fired: the pair in the place of the record builds, so the record's type
name is what the hint does not see through.
