---
id: RT-NATIVE-ENVIRONMENT-ENTRY-SHAPES
title: "A native program stops before it starts, without a message, when one environment entry has no equals sign, and the two lanes split an entry that begins with one differently"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-PRINTENV]
blocks: []
github: null
origin: "Adversary evt_22v49q6qvvdmj on landing 8f4d97ec9. Framed 2026-12-25."
---

# One rule for what an environment entry gives a program

## Objective

A native program starts whatever its environment holds, and both lanes give a
program the same list of pairs.

## Fixed inputs (main `8f4d97ec9`)

1. One program that prints its pairs, started with exactly these entries:

   | entries | `ken run` | native |
   |---|---|---|
   | `NOEQ`, `A=1` | `A` = `1` | exit 1, nothing printed |
   | an empty entry, `A=1` | `A` = `1` | exit 1, nothing printed |
   | `=x`, `A=1` | `A` = `1` | empty name = `x`, then `A` = `1` |
   | `=x=y`, `A=1` | name `=x`, value `y`, then `A` = `1` | empty name, value `x=y`, then `A` = `1` |
   | `Z=1`, `A=1`, `A=2` | all three, in order | the same |

2. Native: the starter in `ken-runtime/src/object_linker_packaging.rs` returns 1 at
   an entry without `=`, in `main` (`:2711`), and `environment` fails there too
   (`:2683`). Both split at the first `=`.
3. Interpreter: `ken-cli/src/main.rs:820` takes `std::env::vars_os`, which leaves out
   an entry without `=` and looks for the `=` from the second octet on.

If a fixed input is false on the landed base, stop and report the mismatch.

## Decided

An entry is split at its first `=`, also when that is its first octet. An entry
without `=` gives no pair. So a program that prints name, `=` and value prints every
entry that has an `=` as it was given.

## Deliverable

- Both lanes follow that rule. In the starter, the count and the list leave out the
  same entries, so the arena is still filled exactly.
- `Capability.Process.Environment` states the rule where it describes the list.
  `printenv`'s text and the comment in `cat_cli_run_environment` follow it.

## Acceptance

- **AC-1.** Every row of the table in both lanes, through
  `support/exact_environment.rs`. Add one entry without `=` after the last pair, and
  an environment that holds nothing else.
- **AC-2.** `KEN_HOST_OBSERVATION_PATH` stays hidden, beside an entry without `=`.
- **AC-3.** Mutations: the old `return 1`; the entry counted but not listed; the
  split from the second octet. Each reddens a named row. CI is green.

## Stop

- If the interpreter can read the raw entries only through new `unsafe` code outside
  `ken-host`, ask the Architect for its place first.

Checks: 4 fired: the Adversary ran every row of the table in both lanes
(`/workspaces/ken/tmp/adversary-scratch/environment-entry-shapes/run.py`). 2 fired:
read both walks over `envp` in the starter; no third one exists.
