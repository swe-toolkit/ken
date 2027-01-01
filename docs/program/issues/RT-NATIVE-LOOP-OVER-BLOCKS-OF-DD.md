---
id: RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD
title: "A native build stops with an error of the compiler about itself: a source join was classified outside its owning function"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-AT-COMPUTED-INDEX, LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL]
blocks: []
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31; cut down after verify-implementer evt_21e05bz3fe8n1, 2027-01-01. L1."
---

# A loop over blocks, called straight from main

## Objective

A program that calls the loops of `dd` over its blocks straight from `main` builds
natively and equals `ken run`.

## Fixed inputs

- **`examples/dd` is not affected.** It builds and equals 565 of 565 recorded rows
  of GNU. Only programs cut from its page meet this error.
- **Programs** in `/workspaces/ken/tmp/helper/cuts/`, with their differences from the
  page (`.diff`) and `cmp.py` for the comparison:

| Cut | Native |
|---|---|
| `dm_write`, `write_each` called from `main` | N0003 after 11 s |
| `dm_copy`, `copy_from` called from `main` | the same N0003 |
| `dd_c2`, `dd_c4` | build; 18 of 18 command lines equal `ken run` |

- **The error:** "module operation failed: source join StaticOriginId(…) was
  classified outside its owning function". The compiler blames itself, not a form
  of the program.
- **Known so far of its place:** the `thaw` and the write to a file inside the loop
  over the blocks. Thirteen tries for a small program of it build.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** The cause, and the smallest program that was
  found for it, with the function that owns the join and the one that classified
  it.
- **AC-1.** That program, `dm_write` and `dm_copy` build and equal `ken run`, or
  the next refusal of a cut is quoted.
- **AC-2.** `dd` keeps its object.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- The check would be loosened instead of the join being classified where it
  belongs.
- A program would perform an action earlier than `ken run`, or twice.

Checks: 4 fired: the cuts were built with the compiler of `69d5e912d`, not read.
