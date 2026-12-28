---
id: RT-NATIVE-CLOSED-STANDARD-STREAMS
title: "A native program that is started with closed standard streams writes its console output into a file that it has open. The native start opens /dev/null for each closed stream first, as ken run does"
status: merged
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: [RT-CONSOLE-STANDARD-INPUT-METADATA]
github: null
origin: "foundation-implementer evt_7kfts2rvhxga0, measuring for RT-CONSOLE-STANDARD-INPUT-METADATA. Steward-framed 2026-12-28."
---

# Closed standard streams damage no file

## Objective

A native program that is started with any of its standard streams closed never
writes console output into a file, and never reads one as its standard input. It
behaves as `ken run` does.

## Fixed inputs

- **Measured** on a build of `ee11e2b60`, with `<&- >&-`: a program that opens the
  existing file `kept` for writing and prints `stdout text` overwrites the start of
  `kept`. Under `ken run` the file is unchanged. Program and artifact:
  `/workspaces/ken/tmp/fi-stdin-meta-ev/probe/`, `over.ken` and
  `art2/ken-starter`.
- **Cause:** the native `main` (`object_linker_packaging.rs`) does not look at
  descriptors 0 to 2. The next files that are opened get the free numbers: 0 is
  the root directory of the `FS` capability, and 1 is `kept`.
- `ken run` is safe because Rust opens `/dev/null` for closed streams before `main`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

Before it opens anything else, the native start opens `/dev/null` for each of the
descriptors 0, 1 and 2 that is closed. If that fails, the program ends with an
error before its first effect.

## Acceptance

- **AC-1.** Native rows for each of the seven ways to close one or more of the
  three streams. The program opens an existing file for writing and writes to both
  output streams. The file is unchanged, and the exit code equals that of
  `ken run`.
- **AC-2.** With standard input closed, a read answers the end in both lanes, and no
  descriptor from 0 to 2 belongs to a file that the program opened.
- **AC-3.** With all streams open, the start opens nothing more: one row, or the
  existing rows that count descriptors.
- **Mutation.** The repair undone reddens AC-1 where two streams or more are closed,
  and where the error stream is one of them. CI is green.

## Stop

- An open stream would have to be replaced or duplicated.

Checks: 2 fired: the finder read the start-up code on `c08a35409`, and it has no
such check. 8 fired: with open streams the same program leaves the file unchanged
in both lanes, so the row needs the closed ones.
