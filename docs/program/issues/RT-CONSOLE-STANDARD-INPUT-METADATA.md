---
id: RT-CONSOLE-STANDARD-INPUT-METADATA
title: "A Ken program cannot learn whether its standard input is a file or a pipe, nor read it at an offset, so tail -f must give up a file that a shell opened for it. Two host operations on standard input: its metadata and a read at an offset"
status: active
owner: foundation
size: M
tier: T1
gate: architect
depends_on: [APP-COREUTILS-TAIL-DROP-IN, RT-NATIVE-CLOSED-STANDARD-STREAMS]
blocks: []
github: null
origin: "ergo-implementer evt_2ec39988cs75k, APP-COREUTILS-TAIL-FOLLOW. Steward-framed 2026-12-27."
---

# Standard input that says what it is

## Objective

A program with `Console` can ask for the metadata of its standard input, and can
read it at an offset when it is a file. `tail -f <log` then follows the file, and
`cmd | tail -f` ends when the pipe ends, as with GNU.

## Fixed inputs

- `ConsoleOp` has `Read`, `Write`, `Flush` and `IsTerminal` (spec 36, "exactly four
  constructor signatures"). A read answers octets or `Eof`, and a file and a pipe at
  their end both answer `Eof`.
- `/dev/stdin` and `/proc/self/fd/0` lie outside the scope that a tool declares.
- `Capability.System` has the metadata record of a file already: kind, size,
  device and inode. `readRange` reads an open file at an offset.
- GNU `tail` uses three things of standard input that Ken lacks: whether it is a
  pipe, its size, to see that it was truncated, and a read at an offset. `cat` and
  `cp` compare device and inode of their input and output the same way.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before code.** Whether these are two new `ConsoleOp` cases or
  a way to hold standard input as the open file it is, so that the operations on a
  file serve as they stand. The second adds less to the trusted base, if a program
  without `FS` can still not reach any other file through it. Which error a pipe
  gives at an offset. Whether the same design can also tell a program that the
  reader of its standard output has gone: GNU `tail -f f | head -n 1` ends at once,
  Ken's `tail` only at the next write (`evt_9zqkmsafyrzy`). If it cannot, leave it
  out. And whether a program can move in it: `head -n 1` leaves a file just after
  line 1 in GNU, ours after a whole read (`evt_6w8p1dtk71fgs`).
- **AC-1.** The spec states the operations first; the CV approves them.
- **AC-2.** Rows in both lanes with standard input as a file, a pipe, a terminal,
  `/dev/null` and closed: the kind of each, the size of the file before and after
  it grows, and a read at an offset. A pipe answers the error of AC-0.
- **AC-3.** A read at an offset does not move the position that `Read` uses.
- **AC-4.** A mutation that answers "file" for every kind reddens AC-2. CI is
  green.

## Stop

- The design would give a program with `Console` alone access to a file that it was
  not given as standard input.

Checks: 3 fired: `ConsoleOp` was read in the spec and in the host; neither
operation exists. 4 fired: the metadata record and `readRange` exist for an open
file.
