---
id: LANG-NATIVE-LIBRARY-FUNCTION-COMPUTES-BETWEEN-ITS-ARGUMENTS
title: "A native program that gives a library function only some of its arguments loses what the function computes before the next one: a division by zero is not reported, and the program ends with an answer"
status: active
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT]
blocks: [LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED, LANG-NATIVE-PERFORMED-CALL-TAKEN-AS-DATA]
github: null
origin: "Architect evt_6x8wtz0zen390, found while reviewing PARTLY-APPLIED-OR-MOVED; on main since UNION-35. Reproduced by the Steward 2026-12-31. L1b."
---

# A library function that computes between its arguments

## Objective

A program that uses a function of a compiled library gets the answer, or the
fault, of `ken run`, also when it gives the function only some of its arguments.

## Fixed inputs (measured on UNION-77-B, `72d472510`)

```ken
pub fn half (a : Int) : Int → Int =
  match leq_int (div_int 60 (sub_int a 1)) 20 { True ↦ λb. add_int 1 b; False ↦ λb. add_int 2 b }
```

`pin` hands its function on, and calls it only for a number over 100.

| The answer of the program, `n` = 0 | `ken run` | Native, `half` from the library |
|---|---|---|
| `let h : Int → Int = half 1 in add_int n 40` | faults | **40** |
| the same `let`, and `h n` only in the arm for `n` over 100 | faults | **40** |
| `match Some (Int → Int) (half 1) { None ↦ 7; Some h ↦ pin Zero n h }` | faults | **40** |
| `pin (Suc Zero) n (half 1)` | faults | **50** |
| `half 1 n` | faults | faults |
| `half 3 n`; `let h : Int → Int = half 3 in add_int (h n) (h 40)` | 2; 44 | 2; 44 |
| `pin (Suc Zero) n (whole 1)`, with `whole (a : Int) (b : Int)` | 50 | 50 |

- **Cause (Architect).** `eta_long` in `native_library.rs` writes one `λ` for each
  arrow of the export's type. So the archive holds a function that takes all its
  arguments at once, and the division moves behind the second one.
- **It's not only about faults:** the work between the arguments is also done again
  at each call.
- `LANG-NATIVE-FUNCTION-PARAMETER-PARTLY-APPLIED-OR-MOVED` lets one more form reach
  this (`out Zero n half` ends with 50). So this package lands before it, or with it.

Programs: `/workspaces/ken/tmp/stw-between.Cxqa/` (`go.py cb`) and the
Architect's `/workspaces/ken/.scratch/arch-partly/lib2/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

The repair that the Architect proposes. No change of format:

- `export_type` in `library_types.rs` also gets the body. If the body has fewer
  leading `λ`s than the type has arguments, it answers "it computes before it has
  all its arguments". Such an export goes into the second table, whose bodies the
  program compiles itself.
- The producer and the importer ask this one function. A library built before the
  repair that holds such an export is refused at import, and has to be built again.
- Chapter 49 §4.1 gets one sentence for the first table: the body takes all the
  arguments of its type before it computes. The Spec enclave writes it.

## Acceptance

- **AC-1.** Every program of the table equals `ken run`. The note of the build names
  `half` and the reason.
- **AC-2.** `whole`, with two leading `λ`s, stays linked: the archive has its symbol,
  and the program calls it.
- **AC-3.** A library with `half` in its first table, as an older compiler builds it,
  is refused at import, and the refusal says why.
- **AC-4.** The handoff lists each library row whose export moves to the second table
  or whose object changes. A body that only names another function
  (`fn also (a : Int) : Int → Int = whole a`) moves too, and that is stated.
- **Mutation.** Each side alone goes back to the old question: AC-1 or AC-3 is red.
  CI is green.

## Stop

- An export that is a class, a record of functions or a function over a class
  changes its table for another reason than this one.

## Not in scope

- A program's own functions: `ken native-build` from source gives the right answer.

Checks: 2 fired: `export_type` has two callers, `native_library.rs:808` and
`library_import.rs:736` on `0cfbc8891`. 4 fired: the programs were built here with
the compiler of UNION-77-B. 7 fired: the control with all arguments given is right.
