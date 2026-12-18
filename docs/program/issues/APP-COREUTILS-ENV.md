---
id: APP-COREUTILS-ENV
title: "The coreutils env tool does not exist. Build examples/env over Capability.Process.Environment and Capability.Process.Child so env [-i] [-u NAME]... [NAME=VALUE]... [COMMAND [ARG]...] matches GNU env"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: interleave coreutils across text, filesystem and process breadth plus one existing tool for depth; cycle 1 is seq, ls, env, then cat depth. Process slot of cycle 1. Steward-framed 2026-12-18."
---

# The env client

## Objective

A new tool, `examples/env/env.ken.md`: a literate program in the
catalog's style (operator 2026-12-18), prose interleaved with `ken`
fences. The prose explains the program and carries the usage,
divergences and authoring findings; there is no separate README.

- `env [-i] [-u NAME]... [NAME=VALUE]...` prints the resulting environment
  as `KEY=VALUE` lines.
- With a COMMAND, env runs it in that environment, with standard streams
  inherited, and exits with its status.

The cycle has three purposes (operator 2026-12-18): a practical program, a
demo, and a search for weaknesses in the language or compiler. Record each
authoring obstacle in the literate file as an authoring finding, and name the
`crates/` or catalog cause where one is known.

## Settled inputs

- **Literate entry.** `ken run`, `ken check` and the native build accept
  a `.ken.md` whose `main` sits in a plain `ken` fence. A `main` in a
  `ken example` fence is refused as an entrypoint
  (`crates/ken-cli/tests/verify_example_main_not_entrypoint.rs`). The
  catalog's `.ken.md` packages are the style model.
- **Base.** `origin/main` `cc33ebd67`.
- **Environment.** `process_environment` (`Capability.Process.Environment`)
  gives the ordered, raw `Bytes` pairs. Print them in that order.
- **Children.** Run children with the `Capability.Process.Child` spawn plan
  (`spec/30-surface/38-ffi-io.md` §1.11; `examples/supervisor` is the
  landed client). The spawn has no PATH search, and its environment is
  exactly the plan's. The tool therefore does its own PATH search over the
  resulting environment's `PATH`. GNU's `execvp` behaviour is the reference.
- **Measured GNU 9.7 behaviour** (`LC_ALL=C`):
  - `env -i A=1 B=2 env` prints `A=1` then `B=2`.
  - Adding `-u A` leaves only `B=2`.
  - `env -i A=1 A=2 env` prints `A=2` once.
  - A command exiting 7 makes env exit 7.
  - A missing command prints `env: 'nosuchcmd': No such file or directory`
    and exits 127.
  - A non-executable file prints `env: './lsd/b': Permission denied` and
    exits 126.
- **Divergence to document, not fix.** GNU execs in place, while Ken spawns
  and waits. A child killed by a signal therefore cannot be reproduced
  exactly. Map it to 128+N and state this in the literate file.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** The print rows above are byte-equal to GNU `env` under `-i`,
  so the host environment does not leak into the expected output.
- **AC-2.** The command rows give exit codes 7, 127 and 126 and the GNU
  stderr lines. A bare command name is found through PATH.
- **AC-3.** Mutations: keep the first of two assignments to one name;
  skip the PATH search; return 0 instead of the child's status. Each must
  fail a named row and pass again once restored. CI is green.

## Stop conditions

- `ProcessInput`'s environment, or a Process grant, cannot be reached from
  an interpreted example program.
- The tool needs a new catalog component or law.
