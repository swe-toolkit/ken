---
id: APP-COREUTILS-READLINK
title: "The coreutils readlink tool does not exist: print the text of a symbolic link, or a path without links"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-REALPATH]
blocks: [RT-NATIVE-READLINK-LINK-TEXT]
github: null
origin: "Filesystem slot (operator 2026-12-18), after the parity tool cut. Steward-framed 2026-12-27; GNU 9.7 measured the same day."
---

# The readlink client

## Objective

A new tool, `examples/readlink/readlink.ken.md`, literate as
`examples/pwd/pwd.ken.md` is. With `LC_ALL=C`, `readlink [OPTION]... FILE...`
writes what GNU `readlink` 9.7 writes and exits as it does. The part of `realpath`
that follows links becomes a catalog module that both tools import.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-readlink-gnu.V6mf/out.txt`, 157
  commands, made by `measure.sh` beside it in a new folder that the text calls
  `<W>`. NUL is printed as `@`, and `|` marks the end of the output. The options:
  `-f`, `-e`, `-m`, `-n`, `-q`, `-s`, `-v`, `-z`, and their long names, which may be
  cut short.
- **What the rows show, and is easy to miss:**
  - Without `-v` a failure prints nothing and exits 1. The later operands are still
    answered. A missing operand and a bad option do print a message.
  - The last of `-f`, `-e` and `-m` counts, and so does the last of `-q` and `-v`.
  - `-n` with one operand leaves out the end mark, the NUL of `-z` too. With more
    than one it is ignored, with a message, and the exit is 0.
  - `readlink ld/`, where `ld` leads to a directory, fails: that is no link.
  - With `POSIXLY_CORRECT` set, `readlink lf -n` takes `-n` as a second operand.
  - `-m loop1` prints the path of the link itself and exits 0.
- **`-f`, `-e` and `-m` are `realpath`, `realpath -e` and `realpath -m`.** Measured
  on 19 paths each: the same output for all of them.
- `examples/realpath/realpath.ken.md` holds that code, from "Names that a path may
  hold" to "Links that lead back to themselves". Its refusal of a path outside the
  working directory comes with it.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and those of `realpath` for `-f`, `-e` and
  `-m`.

## Acceptance

- **AC-0 (Architect), before code.** The name of the module, what it exports, and
  which of `realpath`'s laws move with it.
- **AC-1.** Rows against GNU in the interpreter for every command in the inputs.
- **AC-2.** `realpath` imports the module, holds no copy of it, and its test file is
  unchanged and green.
- **AC-3.** Mutations, each red in its row: a failure stops the later operands; the
  first of `-f` and `-e` counts; `-n` with two operands leaves out the end mark.
- **AC-4.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- The two tools need different answers from the module for the same path and mode.

Checks: 4 fired: `read_link` is on main and `realpath` uses it. 3 fired: no catalog
module follows links today; `realpath` is the only tool that does.
