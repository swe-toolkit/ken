---
id: RT-INTERP-MATCH-ARM-BINDS-ITS-FIELDS-AT-ONCE
title: "ken run takes about a microsecond for each field of a value that a match takes apart, used or not"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "foundation-implementer 2026-12-29, evt_6xsd0rf78wrt9 section 2, AC-0 of APP-KV-SERVICE-STARTS-FROM-A-LONG-LOG. Steward-framed 2026-12-29. L1."
---

# A match arm is entered in one step

## Objective

`ken run` enters a match arm with n fields in one step. Programs that take values
apart in a loop run about three times as fast. No program gives another answer.

## Fixed inputs (compiler of UNION-50, a loaded machine)

- **The cause, read in the source:** an arm with n fields is n nested functions. For
  each one, `share_code` (`crates/ken-interp/src/eval.rs`) hashes the rest of the
  arm, and the environment is copied. For each match, `elim_step` (`eval/machine.rs`)
  works out again which fields are recursive.
- **Measured with two experiments,** all fields bound at once and a function's code
  found by its address:

| `ken run` | today | with both |
|---|---|---|
| a value of 32 fields taken apart 20,480 times | 0.83 s | 0.15 s |
| the checksum of `kv_service`, 250 records | 4.7 s | 1.6 s |
| a new pass over 1,000 records into the ordered table | 42 s | 14 s |
| the same into a trie | 12 s | 3.0 s |

- **The experiments are not a repair.** They use an address as a key, and nothing
  keeps the term at that address alive. Patches: `interp-experiment.patch` and
  `interp-experiment-2.patch` in `/workspaces/ken/tmp/fi-log-ev/`, with `fields.ken`,
  `stages.ken` and `fused.ken`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** What identifies a body and an arm, and what
  keeps that key true while the store lives. What an arm with a recursive field does,
  and one whose method has fewer functions than the value has fields. Whether
  equality of two closures still means what `code_ids` promises today.
- **AC-1.** A row counts work, not time: entering an arm costs one step whatever the
  number of its fields, and a body is hashed once in a run.
- **AC-2.** The handoff has the table above again, before and after, in processor
  time. The first two lines are at least twice as fast.
- **AC-3.** Laziness and faults stay: a field that faults and is not used does not
  fault. The landed tests of `ken-interp` that the change touches are green, and so
  are `RT-INTERP-LAZINESS-WITNESS`'s rows.
- **AC-4.** Mutations, each red: two different bodies get one key; the fields of an
  arm are bound in the other order. CI is green.

## Stop

- The peak memory of a landed program grows by more than a tenth.
- The kernel or the checker would have to change.

Checks: 4 fired: both places were found in the source, and both patches read. 6
fired: four programs were timed, all with `ken run`; the effect on the elaborator's
own use of the evaluator is not measured.
