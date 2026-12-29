---
id: LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED
title: "A let value that is a constructor or a pair is written at each use together with the work in its fields: a program that ken run completes ends with exit 1. Compute the fields once"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LET-VALUE-AROUND-A-FUNCTION-REPEATED]
blocks: [LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME, LANG-NATIVE-KEPT-RECORD-HAS-NO-TYPE, LANG-NATIVE-PROOF-ABOUT-A-COMPUTED-NUMBER, LANG-NATIVE-SHARED-FIELD-LOSES-A-BUILD]
github: null
origin: "Architect evt_2th606vf3pst9, a finding of the AC-0 of LANG-NATIVE-LET-VALUE-AROUND-A-FUNCTION-REPEATED. L1b (operator 2026-11-27). Steward-framed 2026-12-28."
---

# The fields of a named constructor are computed once

## Objective

`let o : Option Int = Some Int (heavy n) in map (λb. add (get o) b) xs` computes
`heavy n` once in a native build, as `ken run` does.

## Fixed inputs (measured by the Architect on `c11494368`)

The programs are `/workspaces/ken/.scratch/arch-letlam/{vsomeo,vsome,vpair}.ken`;
`one.sh NAME` runs two compilers and `ken run`. `heavy` takes about a million steps,
and the list has 80 elements.

| Form of the value | Native, 80 elements | `ken run` |
|---|---|---|
| `Some Int (heavy n)`, named before the call | exit 1, no message | 83886245 |
| the same, named inside the argument | exit 1, no message | 83886245 |
| `(heavy n, 1)`, read by `p.1` | exit 1, no message | 83886245 |

- With one element all agree. No wrong answer was seen.
- **Cause, by reading:** the normalizer binds a repeated value only if the value
  itself still computes (`computed` in `omega_erasure.rs`). `Some (heavy n)` counts
  as built, so it is written at each use with the work in its field.
- `rt_native_function_built_once.rs` names this as its GAP.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: where the computing fields are bound, and how
many programs of `examples/` get another object. Then the repair.

## Acceptance

- **AC-1.** The three programs give the interpreter's answer for one and for 80
  elements. A control shows that the field is computed once for each length. The GAP
  leaves the test file.
- **AC-2.** A field that can fault faults when `ken run` faults, also for an empty
  list and in a field that no path reads.
- **AC-3.** A constructor whose fields compute nothing gives the same object as
  before. No program of `examples/` that builds today is refused, and the handoff
  gives the change in build time and in size for `wc`, `cat` and `tr`.
- **AC-4.** Reverting the repair reddens AC-1. CI is green.

## Stop

- It refuses a program that builds today, or a landed count moves by more than the
  bound fields.

Checks: 3 fired: no other package under `docs/program/issues` names this gap. 4
fired: the three programs were built and run by the Architect on this base.
