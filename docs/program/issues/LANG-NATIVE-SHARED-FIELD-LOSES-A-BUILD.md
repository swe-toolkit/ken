---
id: LANG-NATIVE-SHARED-FIELD-LOSES-A-BUILD
title: "Two kinds of ordinary programs built natively before UNION-46 and do not any more: a record read twice with an unread field that native code cannot compile, and one whose field type names a computed number"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED]
blocks: []
github: null
origin: "Adversary evt_2z5p91agesjee and evt_6yymx1tqdc25c (hunt of UNION-46), 2026-12-29. Both repeated by the Steward with both compilers. Steward-framed 2026-12-29. L1b."
---

# Sharing a field takes no build away

## Objective

Every program that built natively before `LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED`
builds again, in about the same time, and a field that is read twice is still
computed once.

## Fixed inputs (`e41e172cb` before, `cde8f2423` now)

**1. An unread field stops the build.**

```ken
let p : (_ : Int) × Int64 = (add_int n n, int_to_int64_raw n) in add_int (p.1) (p.1)
```

Before: builds, 4 and 24, as `ken run`. Now: "primitive int_to_int64_raw is not in
the supported native set". The same with a record, with a `Bool` from `eq_float`, and
with an `Int` from a fold that native code refuses. With `p.1` read once it builds.

- **Cause, from reading:** `enter` in `omega_erasure.rs` binds the field and then
  calls `drop_single_uses` on a head in which `p.1` still stands as `(x, field).1`,
  once for each read. The field counts as used twice and keeps its `let`; the later
  reduction takes both uses away and leaves the `let`.
- Programs: `/workspaces/ken/tmp/adversary-scratch/unread-field-stops-the-build/`.

**2. A number in the type of a field.** `Of : (k : Int) → Tagged k → Any`, and
`let a : Any = Of (many n) (tag (many n)) in …` reads `a` twice; `many n` takes k × k
steps.

| k | before | now |
|---|---|---|
| 64 | 1.1 s | 2.5 s |
| 128 and more | 1.1 s | not done after 25 s (Steward), 60 s (Adversary) |

- **Cause, likely:** `share_field` leaves data alone if it holds a proof
  (`holds_proof`). Here the type names the number without a proof, so the field is
  taken apart, and each later question about its type computes `many n`.
- Programs:
  `/workspaces/ken/tmp/adversary-scratch/number-in-a-type-does-not-end-the-build/`.
  `run.sh u45` and `run.sh u46` in both folders; give names, since all of them
  together take minutes.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling

AC-0 is ruled in `evt_5hhrz8trxtc6a` and `evt_7avsn4vh0356b`. A binding that cannot
fault goes if nothing that runs reads it, asked after the body is normalized. An
argument is not bound if a type names it, unless the other form that
language-implementer measures keeps such a field shared and every build ends. The
rows, mutations and test files of the ruling count as part of the acceptance.

It lands together with `LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME`, whose first
candidate had the first fault too (`evt_7vqk505a2rxec`).

## Acceptance

- **AC-0 (Architect), before code.** The rule for each of the two, as a class: when a
  binding that nothing reads goes, and which types make a field stay as it was. Say
  whether the second rule contains `holds_proof`.
- **AC-1.** Rows for the four programs of 1, and for a value handed to a function,
  made by a function, and read once in each of two arms: built, and equal to `ken
  run`.
- **AC-2.** Rows for 2 at k = 128 and for `Some Any (Of …)`: built within twice the
  time of the twin without the number in the type.
- **AC-3.** An unread field that can fault still faults where `ken run` faults. A
  field that is read twice is still computed once (the landed rows).
- **AC-4.** The programs of `examples/` that build natively give the same objects, or
  smaller ones.
- **Mutations.** Each of the two rules off: red in its own row. CI is green.

## Stop

- One of the landed rows of the package before this one would have to go.

Checks: 4 fired: the four programs of 1 and two sizes of 2 were built with both
compilers. 3 fired: `LANG-NATIVE-PROOF-ABOUT-A-COMPUTED-NUMBER` is about a program
that did not build before either; it stays a package of its own.
