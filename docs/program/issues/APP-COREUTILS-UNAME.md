---
id: APP-COREUTILS-UNAME
title: "The coreutils uname tool does not exist: print the name, release, version and machine of the system"
status: merged
owner: ergo
size: S
tier: T2
gate: qa
depends_on: [RT-HOST-FACTS-OF-THE-SYSTEM]
blocks: [APP-COREUTILS-NPROC]
github: null
origin: "Process slot (operator 2026-12-18), after realpath. Steward-framed 2026-12-27; GNU 9.7 measured the same day."
---

# The uname client

## Objective

A new tool, `examples/uname/uname.ken.md`, literate as `examples/pwd/pwd.ken.md`
is. With `LC_ALL=C`, `uname [OPTION]...` writes what GNU `uname` 9.7 writes and
exits as it does.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-uname-gnu.0nEe/out.txt`, down to the
  line that names `nproc`. The options: `-a`, `-s`, `-n`, `-r`, `-v`, `-m`, `-p`,
  `-i`, `-o`, their long names, which may be cut short, and the old `--sysname`
  and `--release`.
- **What the rows show, and is easy to miss:**
  - The order of the output is fixed: `-rs` prints as `-sr` does, and a letter
    given twice prints once.
  - `-p` and `-i` print `unknown`, and `-a` leaves both out, also in `-ap`.
  - `-o` prints `GNU/Linux`.
  - `--kernel` could be three options and is an error that names all three.
- `RT-HOST-FACTS-OF-THE-SYSTEM` gives the five texts.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- The standing list (`evt_3bjbtwcp2k4n4`, `evt_3jp842vvmg5fn`).

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for every command in the inputs
  that is not about `--help` or `--version`; those two as the landed tools do
  them.
- **AC-2.** Laws, in the module: the output depends only on the set of letters
  given, not on their order or number; every word printed is one of the five texts
  or one of the two fixed ones.
- **AC-3.** Mutations, each red in its row: the output follows the order of the
  letters; `-a` prints `unknown`; an operand is ignored.
- **AC-4.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- It needs an operation beyond the one named.

Checks: 4 fired: the tool needs the five texts, which no operation gives today, so
the package that adds them is its dependency.
