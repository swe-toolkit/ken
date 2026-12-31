---
id: LANG-NATIVE-LIBRARY-EFFECT-CHECK-MISSES-A-DICTIONARY-IN-A-PAIR
title: "A library whose export writes to the console, and says that it is pure, builds if the class instance that it calls is the second half of a pair. The walk counts the field's place from the start of the pair and follows the wrong field"
status: merged
owner: language
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-CLASSES]
blocks: []
github: null
origin: "Adversary evt_386fgf9jyvzve on UNION-72, a regression of a safety check. Steward-framed 2026-12-31. L1b."
---

# The library's effect check finds a dictionary inside a pair

## Objective

`ken native-build --library sly` refuses this library with E0092, as it did before
UNION-72:

```ken
class Acts a { proc go : Int →[Console] HostIO AFull (Result IOError Unit) ; size : Int }
instance Acts Bool { go = say ; size = 7 }
const both : (k : Int) × Acts Bool = (1, Acts_instance_Bool)
pub fn sly (n : Int) : HostIO AFull (Result IOError Unit) = (both.2).go n
```

## Fixed inputs

- **Repeated by the Steward** with the compilers of UNION-71 and UNION-72. UNION-71
  refuses it with E0092. UNION-72 builds it, and a program that calls `sly` from a
  `fn` without `visits` prints `say`. The same with the pair as an argument,
  `(p.2).go n`.
- **Still refused, rightly:** the instance under another name, as the first half of a
  pair, behind a `let`, and as a field of a record.
- **Programs and script:**
  `/workspaces/ken/tmp/adversary-scratch/pair-hides-an-effect-from-the-library-check/`
  (`run.sh KEN LIBSUPPORT.a [NAME...]`).
- **Cause, by reading:** `of_projections` in
  `crates/ken-elaborator/src/compiler_driver/library_effects.rs` records the place
  from the root of the whole chain. `(both.2).go` is `Proj1 (Proj2 both)`, so it
  records place 1, although `go` is field 0 of the instance. The table in 49 §6 says
  the same, so **the text has the same gap**.
- The importer and the check of an instance's own fields use the same walk.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **AC-0, before code: the Architect rules** which places a chain of projections
   over an unknown head reads. The rule may refuse too much, and may never admit an
   effect that the row does not state. It names what it newly refuses.
2. The table of 49 §6 (Spec enclave) and the seed row, then the code.

## Acceptance

- **AC-1.** Rows for the pair as a constant and as an argument, for a pair in a pair,
  and for an instance behind two or more other values: each E0092, from the builder.
  One row plants a companion with the false row, and the importer refuses it.
- **AC-2.** An honest export builds in each of these shapes: the same calls with the
  row stated, and a pure export that reads only a pure field (`size`) of such an
  instance. If the ruling refuses the second, the row says so.
- **AC-3.** The rows of `rt_native_library_classes` and
  `cat_rt_native_library_classes` stay green.
- **Mutation.** The place counts from the root of the chain again: the new rows are
  red. CI is green.

## Stop

- The rule refuses an export of the catalog that builds today.

Checks: 7 fired: the landed row for an instance under another name stays refused
with the gap open, so AC-1 has the pair itself.
