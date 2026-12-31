---
id: RT-FS-TRANSFERS-IN-ORDER
title: "A program reads and writes a pipe or a terminal that it opened by its name"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-FS-ABSOLUTE-PATHS]
blocks: [APP-COREUTILS-ABSOLUTE-PATHS]
github: null
origin: "runtime-implementer evt_1g0zhapyk4dd1 and Architect evt_3jtnpr30jrzkg, 2026-12-30, from RT-FS-ABSOLUTE-PATHS. It serves the operator's aim of the same day that a program can open what other programs open. Steward-framed 2026-12-30."
---

# Reading a pipe by its name

## Objective

A program that opens a pipe or a terminal by a name can read it to its end, or
write to it, in order. So `cat p`, `cat <(cmd)` and `cmd | wc /dev/stdin` work
as with GNU.

## Fixed inputs (measured 2026-12-30, compiler of `91d11e502`)

| Command, `p` a named pipe with a writer | GNU | Ken |
|---|---|---|
| `cat p`, `wc p`, `head p` | the text, its counts | `Illegal seek`, exit 1 |

- **Why.** A file that was opened by name is read only at an offset (`readAt` is
  `pread`, `writeAt` is `pwrite`), and `readFile` seeks to 0 first. A pipe and a
  terminal refuse both with `ESPIPE`.
- **The system can do it.** A pipe held with `O_PATH` and opened again through
  `/proc/self/fd/N` reads and writes in order.
- **`38` rules it out today:** §1.7.1 has no relative file reads, and its table on
  standard input gives a pipe at offset 0 as `IOError.Other 29`.
- **What exists.** The ends of a child's pipe are read and written in order with
  `ResourceStreamRead` (0x0408) and `ResourceStreamWrite` (0x0409).
- **An open must not wait** for the other end of a pipe unless the text says so.
  Today a write-only open without a reader is refused.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

1. **The contract** (Architect, then the Spec enclave with seeds): how a program
   that opened a name transfers in order. Prefer the operations that exist.
   `readAt` and `writeAt` keep their meaning for every program.
2. **The code,** in both lanes, with a named pipe, `<(cmd)` through `/dev/fd/N`,
   `/dev/stdin` from a pipe, and a terminal.
3. **One tool, `cat`,** reads such an operand. The other tools follow in a
   package of the ergo ring.

## Acceptance

- **AC-0 (Architect), before code.** The form, and what an open does while the
  other end is missing: GNU waits there. A program that waits must still end on a
  signal.
- **AC-1.** `cat` gives the octets of a named pipe, of `<(cmd)` and of
  `/dev/stdin` from a pipe, also for more than 64 KiB and for a writer that
  pauses. A regular file behaves as before, with the same operations.
- **AC-2.** A program that reads at an offset still gets `ESPIPE` from a pipe.
- **AC-3.** The page of `cat` no longer lists a named pipe as a difference.
- CI is green.

## Stop

- A transfer in order on a regular file changes what a later `readAt` gives.
- The change needs a kernel rule.

Checks: 4 fired: three tools were run on a named pipe; the two stream operations
stand in `crates/ken-host/src/effect_v1.rs`. 3 fired: no work order names reading
a pipe that was opened by name.
