---
id: LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS
title: "A compiled library cannot export a function that has a type parameter or takes a function"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-RECORDS-AND-TYPE-NAMES]
blocks: [LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS, LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES]
github: null
origin: "Operator 2026-12-27: compiled libraries come next in L1. Steward-framed 2026-12-29 after records; refusals measured the same day. L1."
---

# A library of generic functions

## Objective

A library exports the three functions below, and a program that is built with the
library alone answers as it does when built with the library's source:

```ken
pub fn second (a : Type) (n : Int) (x : a) (y : a) : a = y
pub fn count (a : Type) (xs : List a) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ rest ↦ add_int 1 (count a rest) }
pub fn twice (f : Int → Int) (n : Int) : Int = f (f n)
```

## Fixed inputs

- **Refused today** with E0092: `second` and `count` with "it is polymorphic:
  argument 1 is a type", `twice` with "argument 1 is a function". A library whose
  export only uses `count` at `Int` inside builds. Programs:
  `/workspaces/ken/tmp/stw-libgen.NF7S/`.
- **Why it is next.** Of the 873 public functions in the catalog's packages, 275 have
  a type parameter and 116 take a function; 294 have at least one of the two (counted
  from the written signatures). Records, text and lists are admitted already.
- **The saved export already holds the checked body** of each export and of all that
  it reaches; the program admits it again (46 §1.3, 49 §6 step 3).
- **49 §4.1** refuses both kinds, and §4.3 says that no closure, frame or host
  context crosses the boundary.
- **49 §7.1** asks that a program takes the value from the library's code. That stays
  true for every export that is admitted today.

If a fixed input is false on the landed base, stop and report the mismatch.

## Ruling

AC-0 is ruled in `evt_76dsgfq2q9f9b` on the measurements `evt_q8e56b207e3m`: the
program compiles such an export itself, from the checked body in the saved export.
The companion gets a second table. Constants, theorems and functions on types are
admitted too. The rows and mutations of the ruling count as part of the acceptance.

## Deliverable

**AC-0, before candidate code: report with measurements, and the Architect rules.**
Two designs at least, on the three functions above:
1. **The program compiles such an export itself,** from the checked body in the saved
   export, as it does with the library's source. No closure crosses and the calling
   convention stays. To answer: what does the native build need that the saved export
   does not hold; how does the companion say which exports have no native name; what
   does the trust report say of them.
2. **One compiled body for all types,** with a value and a function in a form that
   crosses. To answer: what is the form of a value of type `a`, and who owns the
   memory that a function from the other side makes.

Say for each what it costs in build time and size on one catalog module that is
mostly generic. The spec text follows the ruling (Spec enclave).

## Acceptance

- **AC-1.** The three functions, each used at `Int` above `2^63`, at `String`, and at
  a record of the program's own; `twice` with a function that keeps a local value.
  Each answers as built from source.
- **AC-2.** A library with one export of each kind, plain and generic. The plain one
  still comes from the archive: the test of 49 §7.1 with `x + 2` holds for it.
- **AC-3.** A catalog module that is mostly generic builds as a library with every
  public function that the new rules admit, and a program uses three of them.
- **AC-4.** What stays refused is refused by name: a type class in the type, also
  behind a field; a function that has effects or a `requires` clause; a result that
  is a type. (Amended 2026-12-29 after the ruling.)
- **AC-5.** A program without a library gives the same object as before.
- **Mutations** as the ruling names them, each red on a named row. CI is green.

## Stop

- The kernel or the saved-export format would have to change.
- Every design makes a program compile the plain exports again.

Checks: 4 fired: the three refusals and the control were run with the compiler of
UNION-46. 6 fired: the count reads signatures as written; a type definition that
hides a function is not counted.
