---
id: KERNEL-RECHECK-SAVED-EXPORT
title: "Checked terms can be written to octets but nothing reads them back, so a saved library cannot be checked again: read one export with everything it depends on, and have the kernel admit it"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
blocks: [LANG-NATIVE-LIBRARY-CHECKED-IMPORT, SPEC-SAVED-EXPORT-FORMAT, LANG-SAVED-MODULE-IN-MEMORY, LANG-CHECK-LOADS-SAVED-MODULES, RT-NATIVE-LIBRARY-SAVED-EXPORTS]
github: null
origin: "Architect evt_3hhgsymtqw5nb, DESIGN-REUSE-LIBRARY-CHECKS, package 2 (choice B, part 1). Operator 2026-12-23: \"yes, start A now and wait on B\"; B follows the Linux ABI exit, with the native libraries of 2026-12-05. Steward-framed 2026-12-27."
---

# Check one saved export again

Merged as `592dee0eebf2130cd2adeb1349afa8060afddc40` (PR #6511).

## Objective

A program reads one saved export and everything that it depends on from octets,
and the kernel admits them as it admits fresh terms. Octets that were changed
never give an accepted false proof.

## Fixed inputs

- **The design** is the Architect's (`evt_3hhgsymtqw5nb`, choice B). The reader
  stands outside the kernel and is not trusted: the kernel checks every
  declaration that it hands over.
- **The writer exists,** `canonical_term_bytes` and the canonical octets of a
  package. A complete reader does not: `checked_core.rs` decodes only the bodies
  that the native build supports.
- **The size of the work saved:** `wc` checks 1,110 imported declarations and
  reaches 174. The kernel admits those 174 in 0.011 s and all 1,110 in 2.1 s.
- **Two users:** step 3 of §6 of
  `spec/40-runtime/49-library-artifact-contract.md`, and later the saved modules
  of `ken check` and `ken run`. One reader serves both.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What the octets must hold that they do not
  hold today (declarations, data types, levels, postulates, primitives), how the
  reader names what an export depends on, and where the reader stands. Any change
  to `ken-kernel` is named here with its reason.
  **Ruled:** `evt_t6x2wt45kcw5`. `ken-kernel` stays unchanged, the prelude and
  its registrations are the reader's own, and the digest covers the whole export.
- **AC-1.** For at least three exports of the catalog, one with a data type of its
  own, one with a proof, and one that depends on a postulate: written, read in a
  new process that has not seen the source, and admitted. The types and
  definitions equal the first ones.
- **AC-2.** The report of assumptions, `trusted_base()`, is the same after reading
  as after the check of the source.
- **AC-3.** Refused, each by its own row: octets cut short, a term changed so that
  it no longer has its type, a proof put in the place of another, a dependency
  left out, and an unknown version. None of them panics.
  The table of the ruling (section 4) replaces this list.
- **AC-4.** The time to read and admit everything that `wc` reaches is measured
  and stated. It decides whether the next package is worth doing.

## Stop

- The kernel would have to trust something in the octets.

Checks: 1 fired: the design and its numbers are the Architect's, measured on
2026-12-23; AC-4 measures what was left open. 4 fired: the writer was found in
`checked_core.rs`, and no reader of whole declarations.
