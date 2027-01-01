---
id: RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD
title: "dd meets three more refusals behind its size, two of which the compiler itself calls its own errors"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BYTES-AT-COMPUTED-INDEX, LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL]
blocks: []
github: null
origin: "Research evt_69fc68p4z8pgr, 2026-12-31, asked by the Steward why dd and sort do not build natively, for the operator's ruling of that day: clear the common native refusals before linux ABI 2. L1."
---

# The loops of dd

## Objective

The parts of `dd` that copy, that write each block and that open only the output
build natively and equal `ken run`.

## Fixed inputs

Each of these shows in 10 to 20 s, in
`/workspaces/ken/tmp/research-ddsort.4Anf/`:

| Part | Refusal | What it needs |
|---|---|---|
| `dm_copy`, `copy_from` | E0079, a call performs a computation where it is built | goes away without one of the two calls of `last_blocks`, or without the call of `last_held` |
| `dm_write`, `write_each` | N0003, a source join "was classified outside its owning function" | the `thaw` and the write to a file inside the loop over the blocks |
| `dd_c2`, `dd_c4` | N0002, "no derivable successor response row … please report this compiler bug" | the output is opened and nothing is copied; not reduced |

- **`bytes_at` with a computed index** in `is_nul_at` is
  `RT-NATIVE-BYTES-AT-COMPUTED-INDEX`.
- **Thirteen tries for a small program** of the first two build. The cuts are
  the shortest form today.
- `LANG-NATIVE-PERFORMED-CALL-TAKEN-AS-DATA` repairs a refusal with the first
  text; its result may repair this one.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **First of all,** build the three cuts and `dd` whole with
  `LANG-NATIVE-PERFORMING-HELPER-WRITTEN-OUT-AT-EVERY-CALL`. Its prototype
  builds `dd` whole in 86 s (`evt_zmcjz5z5bn7e`). If the three build and are
  right, post that and stop: this package is then closed without code.
- **AC-0 (Architect), before code.** For each of the three a program of at most
  60 lines and the place that refuses it. If two need repairs in different parts
  of the compiler, this package takes the N0003, and the others get packages of
  their own.
- **AC-1.** The small programs build and equal `ken run`.
- **AC-2.** The three cuts of `dd` build, or their next refusal is quoted.
- **Mutation.** Without the repair AC-1 is red. CI is green.

## Stop

- A program would perform an action earlier than `ken run`, or twice.

Checks: 6 fired: the refusals are from the cuts, not from `dd` whole, whose
build does not get that far.
