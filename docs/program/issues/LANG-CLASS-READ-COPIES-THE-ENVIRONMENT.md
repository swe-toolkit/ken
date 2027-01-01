---
id: LANG-CLASS-READ-COPIES-THE-ENVIRONMENT
title: "Checking gets slow as soon as a class with an effect is in scope: each read of a record field copies the whole environment"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-EFFECT-ROW-A-CLASS-HIDES-ITS-EFFECT]
blocks: []
github: null
origin: "Adversary evt_2jvs96p2w16ec on UNION-87. Steward-framed 2027-01-01. L1b."
---

# A read of a field costs the same beside any class

## Objective

A file with 480 reads of a plain record field checks in about the same time beside
`class Acts a { proc go : Int →[Console] Int ; size : Int }` as beside the same
class with a pure field. Today it takes 4.0 s of processor time instead of 0.6 s.

## Fixed inputs

- **Measured by the Adversary** with `ken check`, optimised builds, saved modules
  warm: about 7 ms for each read, and 13 ms with
  `import Core.Classes.EffectfulClasses (Applicative)`, which brings such a class
  along. With 2,400 reads of records and of an alias of a pair: 22 s. UNION-86 does
  not have the cost. The folder is
  `/workspaces/ken/tmp/adversary-scratch/every-read-copies-the-environment/`
  (`run.sh KEN FILE...`, `gen.py`). Copy it before you run it.
- **Cause, by reading:** `class_of_value` in `crates/ken-elaborator/src/elab.rs`
  calls `with_recursion_barriers` (`crates/ken-kernel/src/env.rs`) for each read,
  which starts with a copy of the `GlobalEnv`. Nothing keeps the copy.
- **The answers are right** and may not change.
- **Who meets it:** every program that declares a class with an effect or uses
  `Applicative`. In the catalog `Data/Sums/Validation` and
  `Algorithm/Statistics/Exact` import that module; they were not timed.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

A read copies no environment. A change in `ken-kernel` may only offer a cheaper view
of what exists; it may not change what the kernel accepts.

## Acceptance

- **AC-1.** A row that counts, not one that measures time: the number of copies does
  not grow with the number of reads. 60 reads and 480 reads give the same number.
- **AC-2.** The files of the Adversary before and after, in processor time, in the
  handoff. The one with 480 reads is at most 1.5 times its pure twin.
- **AC-3.** The rows of `class_read_releases_its_row.rs` and
  `class_field_action_in_a_let.rs` stay green.
- **Mutation:** the copy for each read is back, and AC-1 is red.

## Stop

- It needs a change to a rule of the kernel. Stop to the Architect.

Checks: 2 fired: one place in the elaborator calls `with_recursion_barriers` during
a read (Adversary, by reading).
