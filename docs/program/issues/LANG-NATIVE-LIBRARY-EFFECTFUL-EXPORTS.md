---
id: LANG-NATIVE-LIBRARY-EFFECTFUL-EXPORTS
title: "A compiled library cannot export a function that does input or output"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [LANG-EFFECT-ROW-OF-AN-IMPORTED-MUTUAL-PROC, LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS]
blocks: [LANG-NATIVE-LIBRARY-CLASSES, LANG-NATIVE-LIBRARY-REQUIRES-AND-TYPES-ALONE, RT-NATIVE-LIBRARY-LINKED-HOST-CODE, DOC-COMPILED-LIBRARIES-AND-NATIVE-BUILD]
github: null
origin: "Operator 2026-12-29: 'yes, do input/output in libraries next.' Refusals measured the same day by the Steward. L1."
---

# A library exports functions with effects

## Objective

A library exports the function below. A program that is built with the library alone
does the same host operations in the same order as one built with its source:

```ken
pub proc hello (a : Auth) (n : Int) : HostIO a Int visits [Console] =
  host_bind a (Result IOError Unit) Int
    (host_console a (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode "hello\n")))
    (λ_. host_pure a Int (add_int n 1))
```

## Fixed inputs

Compiler of UNION-51, programs in `/workspaces/ken/tmp/stw-libio.S4Cd/`.

- **Refused today:** `hello` with E0092, "it has effects". `library_roots` in
  `native_library.rs` refuses each export whose effect row is not empty, because the
  saved export does not state the row (49 §4.1).
- **The action itself crosses already.** `act (a : Auth) (n : Int) : HostIO a Int =
  host_pure a Int n` goes into the second export table. A program that binds it
  builds natively with the library alone and answers right (`c/M.ken`).
- **`HostIO`, `IOError`, `Resource`, `ResourceError` and `BufferHandle` are types of
  the prelude,** so both sides have the same ones.
- **A type that carries a row gets no name** in the program, for the same reason
  (49 §2.3).
- **Saved modules hold the rows** (`effects_by_id` and `carried_by_id` in
  `saved_module.rs`), and the preconditions.
- **The catalog** has 16 public functions with a row; services and tools have more.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, before candidate code: a report with measurements, and the Architect
   rules.** Such an export goes into the second table: the program compiles its
   checked body. To answer:
   - Does the program compute the row again from the readmitted body, or does the
     companion state it? If it states it, what stops a companion that states less
     than the function does? A program must not take an effect for pure.
   - Do types that carry a row get their names by the same way?
   - What does a function need that opens a resource (a bracket), or that takes a
     function with effects as an argument?
2. **The change**, with the text of chapter 49 (§1, §2, §4.1, §6) by the Spec enclave
   after the ruling.

Out of scope: code with effects that is linked from the archive
(`RT-NATIVE-LIBRARY-LINKED-HOST-CODE`); classes; `requires`; types of a catalog
package shared by both sides.

## Acceptance

- **AC-1.** `hello`; a function that opens, reads and closes a file; one that takes a
  function with effects as an argument. Each is built from the library alone and from
  source: same output, exit and ordered host operations.
- **AC-2.** The program's own declaration must state the effect. A caller of `hello`
  without `visits [Console]` is refused as it is with the source.
- **AC-3.** A companion that hides the effect of an export is refused before the
  link, or the program's check does not depend on it, as ruled.
- **AC-4.** `Capability.System.IO` builds as a library with those of its public
  functions that the rules admit; the handoff lists the others with the reason. A
  program copies a file with it.
- **AC-5.** A library without effects, and a program without a library, give the same
  object as before.
- **Mutation:** drop the row on the way into the program; a row of AC-2 is red.

## Stop

- The kernel or the format of the saved export would have to change.

Checks: 4 fired: the refusal, the crossing action and the prelude's types were
measured. 6 fired: the 16 functions are counted from written signatures.
