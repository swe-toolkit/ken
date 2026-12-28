---
id: APP-COREUTILS-NPROC
title: "The nproc client: print how many processors a program may use, with the options and the environment variables of GNU nproc"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [RT-HOST-FACTS-OF-THE-SYSTEM, APP-COREUTILS-UNAME]
blocks: []
github: null
origin: "Process slot (operator 2026-12-18), after readlink. Steward-framed 2026-12-28; GNU 9.7 measured the same day."
---

# The nproc client

## Objective

A new tool, `examples/nproc/nproc.ken.md`, literate as `examples/uname/uname.ken.md`
is. With `LC_ALL=C`, `nproc [OPTION]...` writes what GNU `nproc` 9.7 writes and
exits as it does.

## Fixed inputs

- **GNU's answers:** `/workspaces/ken/tmp/stw-nproc-gnu.EMeD/out.txt`, 154 commands,
  made by `measure.sh` beside it on a machine with 8 processors. `|` marks the end
  of a line of the output.
- `system_processors` of `Capability.System.Host` gives both numbers. `taskset`
  lowers the usable one only.
- **What the rows show, and is easy to miss:**
  - `--all` ignores both variables. Without it, `OMP_NUM_THREADS` replaces the
    number, even with a larger one, and `OMP_THREAD_LIMIT` then only lowers it.
  - A variable counts if it is decimal digits, with blanks before and after, up to
    the end or a comma: `2,4` and `3,x` are 2 and 3. Otherwise, and for 0, it is
    as if it were not set: `+2`, `2x`, `-1` and `0x10`.
  - A variable of 2^64 or more counts as 2^64 - 1.
  - `--ignore=N` is taken off last, and the answer is never below 1. The last
    `--ignore` counts. `+2`, `02` and ` 2` are accepted, `2x`, `1k` and `2 ` are not,
    and a number of any length is.
  - Long names may be cut short. An operand is refused, the empty one too.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences, each with its own row

- The standing list for coreutils tools.
- If the system does not know one of the two numbers, the tool says so and exits 1.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for every command in the inputs,
  with the installed `nproc` run beside the tool: the number depends on the
  machine. One row runs both under `taskset -c 0`.
- **AC-2.** One pure function takes the two numbers, the two variables and the
  options, and gives the answer. Proved: the answer is at least 1, and with `--all`
  it does not depend on the variables.
- **AC-3.** Mutations, each red in its row: `--ignore` before the limit;
  `OMP_NUM_THREADS` can only lower the number; `2x` counts as 2.
- **AC-4.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish with the time after which it was stopped. CI is green.

## Stop

- A row can only pass if the tool reads a file of `/proc` or `/sys`.

Checks: 4 fired: `system_processors`, `processors_usable` and
`processors_installed` are on main since UNION-29, and `printenv` reads variables.
