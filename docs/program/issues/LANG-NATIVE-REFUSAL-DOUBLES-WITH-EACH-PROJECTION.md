---
id: LANG-NATIVE-REFUSAL-DOUBLES-WITH-EACH-PROJECTION
title: "A native build that refuses a program takes twice as long for each projection around the refused part"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: [LANG-NATIVE-LIBRARY-DATA-VALUES]
blocks: []
github: null
origin: "Adversary evt_3kajkv8sfjz5t (hunt of UNION-41), point 2. A regression of 8ddd9377a. Steward-framed 2026-12-28. L1b."
---

# One look at a base that is refused

## Objective

A program with something that native code refuses, inside nested projections of
matches, is refused in the time that it took before UNION-41.

## Fixed inputs

The shape is `(match .. { True ↦ (E, n); False ↦ .. }).1`, where `E` is again such a
projection. The innermost one holds what native code refuses with E0075.

| Depth | `36df42cf9` | `8ddd9377a` |
|---|---|---|
| 2 | 2.6 s | 2.5 s |
| 13 | 2.6 s | 4.3 s |
| 16 | not run | 16.7 s |
| 17 | not run | not done after 60 s |
| 18 | 2.7 s | not run |

- **Cause:** in `checked_core.rs`, where the base of a projection is decoded after
  its type was found, a failure ends in `else { return Ok(None) }`. The ordinary
  route then decodes the same base again. A base without a type is already caught
  before that.
- The accepted twin at depth 18 builds in 3.4 s.
- Program maker:
  `/workspaces/ken/tmp/adversary-scratch/refusal-doubles-with-each-projection/`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** At depth 18 the refusal comes with E0075, at most a second later than at
  depth 2. A row counts the decoded bases, or bounds the time in a way that a loaded
  machine does not break.
- **AC-2.** No program is refused with another text, and none that built is refused:
  the rows of `rt_native_library_data_values` and of the nested patterns stay.
- **Mutation.** The code of today turns AC-1 red. CI is green.

## Stop

- The ordinary route accepts a base that the first one refuses. Then name one, and
  ask the Architect which refusal is the right one.

Checks: 7 fired: the accepted twin does not double, so the refusal is what repeats.
