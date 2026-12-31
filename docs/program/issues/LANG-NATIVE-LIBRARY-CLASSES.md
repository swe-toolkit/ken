---
id: LANG-NATIVE-LIBRARY-CLASSES
title: "A compiled library cannot export a function whose type has a class in it, nor a class or its instances"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS, LANG-NATIVE-LIBRARY-SHARES-CATALOG-TYPES]
blocks: [LANG-NATIVE-LIBRARY-INSTANCES, LANG-NATIVE-LIBRARY-EFFECT-CHECK-MISSES-A-DICTIONARY-IN-A-PAIR]
github: null
origin: "Operator 2026-12-29: proceed with filling the library gaps, except shared libraries and calls from C. Steward-framed the same day. L1."
---

# Classes across the library boundary

## Objective

A library exports a function that asks for `Ord` of the catalog, and a class of its
own with an instance. A program that is built with the library alone calls the first
with the catalog's instance and the second with the library's, and with an instance
that it declares itself. It answers as with the library's source.

## Fixed inputs

Compiler of UNION-51, `L.ken` in `/workspaces/ken/tmp/stw-libio.S4Cd/`.

- **Refused today:** "argument 2 is or holds a class". The type table leaves classes
  out with a report (49 §2.3), because the program would take one for a plain record.
- **Of the catalog's 1,831 public declarations** about 80 name one of its 9 public
  classes in their type; there are 49 instances.
- **A class is a record** for the kernel (33 §5), so nothing new is needed there. The
  elaborator keeps which records are classes, and one instance for each type
  (ADR 0008).
- **Saved modules hold both** (`instances`, `class_module` in `saved_module.rs`).
- A class of the catalog must be the same one on both sides, or the catalog's
  instances do not fit.

If a fixed input is false on the landed base, stop and report the mismatch.

## Narrowed 2026-12-30

AC-0 is ruled (`evt_79p35a9mm2x6c`). This package is part A of it: classes and
instances in the companion, two versions of one instance refused, `big`, assumptions
of a module that the program has loaded, and the orphan check for the program's own
file (33 §5.3). A library's own instances for the program are part B,
`LANG-NATIVE-LIBRARY-INSTANCES`; the program of the objective that uses the library's
instance belongs there. Also here: the note for a proposition that a library passes
on (Adversary, `evt_2eyhe53mg2hpb`, point 1).

## Deliverable

1. **AC-0, the Architect:** what the companion says of a class and of an instance;
   how two instances of one class at one type, from two libraries or from a library
   and the program, are found and refused; which instance a body of the library uses
   when the program compiles it.
2. The text of chapter 49 (Spec enclave), and the change.

## Acceptance

- **AC-1.** The program of the objective, and one that sorts with an exported
  function over `Ord`.
- **AC-2.** Two instances for one type are refused by name, as from source.
- **AC-3.** One module of the catalog with classes in its signatures builds as a
  library with every public function that the rules admit.
- **AC-3a.** `big` below is pure and exportable. Until this package it is refused,
  because its body reaches an instance that holds an effect
  (Architect, `evt_2v992m3g4ewy` section 5; `J.ken` in
  `/workspaces/ken/.scratch/arch-libio/q/`):

  ```ken
  class Acts a { proc go : Int →[Console] HostIO AFull (Result IOError Unit) ;
                 size : Int }
  instance Acts Bool { go = say ; size = 7 }
  fn size_of (a : Type) (d : Acts a) : Int = d.size
  pub fn big (n : Int) : Int = add_int n (size_of Bool Acts_instance_Bool)
  ```
- **AC-4.** A class that a library does not export is still reported, and nobody
  takes it for a plain record.

## Stop

- The kernel would have to change, or a program could end with two instances.

Checks: 4 fired: the refusal was run. 6 fired: the 80 are counted by the names of
the 9 public classes in written signatures.
