---
id: APP-COREUTILS-PRINTENV
title: "The printenv client: print the environment, or the values of the names given, as GNU printenv 9.7 does; and ken run gives a program its environment unsorted and complete"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-ENV, APP-COREUTILS-LOST-OUTPUT-SHARED]
blocks: []
github: null
origin: "Cycle 9, process slot (operator 2026-12-18). Steward-framed 2026-12-25; GNU 9.7 measured the same day."
---

# The printenv client

## Objective

A new tool, `examples/printenv/printenv.ken.md`, literate as
`examples/env/env.ken.md` is. With `LC_ALL=C`, `printenv [-0] [--] [NAME]...`
writes what GNU `printenv` 9.7 writes and exits as it does.

## Fixed inputs

- **The environment** is `process_environment` in
  `Capability.Process.Environment`; `env` prints it.
- **A lost line of output** is reported with the shared record of
  `APP-COREUTILS-LOST-OUTPUT-SHARED`, not with a new copy.
- **GNU's answers**, all with output and exit, are in
  `/workspaces/ken/tmp/stw-printenv.bqbi/out.txt`. With `A=1` and `B=` set:

| Command | Output | Exit |
|---|---|---|
| `printenv A nope B` | `1` and an empty line; nothing for `nope` | 1 |
| `printenv A`, where `A=1` and `A=2` both stand | `1`, then `2` | 0 |
| `printenv A=1`, `printenv ''`, `printenv -` | nothing | 1 |
| `printenv A -0` | `1` and a newline: options end at the first name | 1 |
| `printenv -0 A` | `1` and a NUL | 0 |
| `printenv -x` | `invalid option -- 'x'` and the `Try` line | 2 |
| `printenv A > /dev/full` | `write error: No space left on device` | 2 |

- **`ken run` changes the environment before the program sees it**: it sorts the
  entries and keeps one of each name, because `run_parent`
  (`crates/ken-cli/src/worker_process.rs`) starts its worker with `Command::env`
  (`evt_cve75mv3qe98`). `env` prints a wrong order for this reason.

If a fixed input is false on the landed base, stop and report the mismatch.

## The repair in `ken run`

Its own commit, first in the branch. The worker starts with the entries that `ken`
was given, in their order, and the marker of the worker reaches neither the program
nor its children. A row starts `ken run` by `execve` with names out of order and one
name three times; going back to `Command::env` reddens it. `env` gets a row for the
order.

## Accepted divergences, each with its own row

- When more than 4,096 octets cannot be written, GNU sometimes leaves out the reason.
  The tool always gives it.
- Long options are refused as unknown ones are, with exit 2.
- An entry without `=`, and one that starts with `=`: if the host does not show
  them to a program as GNU prints them, state what the tool does.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for each command in that file that is
  not a stated divergence: stdout, stderr and exit.
- **AC-2.** A row starts the tool with a name that stands twice, through `execve`
  and not through a shell, which would keep only one.
- **AC-3.** Mutations, each red in a named row: stop at the first entry with the
  name; exit 0 when one of several names is missing.
- **AC-4.** The first answer of `ken native-build` is recorded in the text. CI is
  green.

## Stop

- A name that is set is reported as missing, or a value differs by one octet, in any
  case not stated above.

Checks: 4 fired: `env` lists the environment through the same function. 3 fired: no
other node names `printenv`. 8 fired: a tool that looks up only the first entry gives
one line where the table has two.
