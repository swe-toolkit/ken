---
id: RT-RUN-PROGRAM-OPENS-THE-INTERPRETERS-PIPES
title: "Under ken run a program can open the interpreter's own pipes by name. cp f /dev/fd/4 ends with 0 and the copy is lost; cp f /dev/fd/5 kills the tool without a message"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary 2026-12-31, evt_46vjx6700ra2m, on UNION-80. Framed by the Steward the same day. L1b."
---

# The interpreter's own pipes have no name for a program

## Objective

A program under `ken run` cannot open a descriptor that belongs to the
interpreter. The name is answered as if nothing stood there, as for GNU.

## Fixed inputs

- **Measured** on `b29c68d0e`, descriptors 3 to 12 closed before each command
  (`/workspaces/ken/tmp/adversary-scratch/tool-opens-the-interpreters-own-pipes/`,
  `run.sh KEN`, output `u80.txt`). GNU answers each with `No such file or
  directory` and exit 1.

| Command | Ken |
|---|---|
| `cp f /dev/fd/4` | exit 0, no message, the text is lost |
| `cp f /dev/fd/5` | killed, exit 137, no message |
| `cp big /dev/fd/4` (200,000 octets) | does not end |
| `cat /dev/fd/5` | does not end |

- **Cause.** The worker process of `ken run` holds four pipes to its parent
  (`crates/ken-cli/src/worker_process.rs`, `run_parent`), and Linux gives every
  open descriptor a name in `/proc/self/fd`. The worker already knows each
  pipe's device and inode (`pipe_identity`). A single octet read from the
  lifeline ends the process.
- **Right today, and it stays:** a descriptor that the caller did open, for
  example `cp f /dev/fd/7 7>n` or `<(cmd)`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0.** Ask the Architect in the thread, before the code, where the refusal
  stands: at the one place where the host opens a name (compare the opened
  object with the four pipes), or by taking the pipes out of the program's view.
  Say what a native program holds beside the descriptors of its caller.
- **AC-1.** The four commands above, and the same through `/proc/self/fd/N`, end
  with 1 and the message for a missing file. A program that reads the name gets
  `NotFound`. No octet reaches or leaves the four pipes.
- **AC-2.** Descriptors of the caller equal GNU as before: a file, a pipe, and
  `<(cmd)`, on low and on high numbers.
- **Mutation.** Without the refusal the rows of AC-1 are red. CI is green.

## Not in scope

- The interpreter's own folder descriptors in a listing of `/dev/fd`.
- A program that is handed the number of a descriptor: Ken has no such
  operation.

Checks: 2 fired: the opening by name is in `ken-host`, the pipes in `ken-cli`;
the place of the refusal is AC-0. 3 fired: `/dev/fd` and `/proc/self/fd`
searched in `docs/program/issues`; no other package takes this.
