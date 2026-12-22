---
id: APP-COREUTILS-TEE
title: "No Ken program copies one stream to several outputs. Build examples/tee so tee [-a] [-p] [FILE]... matches GNU's bytes, messages and failure policy in a live pipeline"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle 5 process slot (pipelines). nice, nohup and kill need host operations that Ken does not have; tee needs none. Steward measured GNU tee 9.7 here, LC_ALL=C, and ran two Ken probes, 2026-12-22. Steward-framed 2026-12-22."
---

# tee

## Objective

A new literate tool, `examples/tee/tee.ken.md`, that copies standard input to
standard output and to each FILE as the input arrives. One failed output does
not stop the others.

## Settled inputs (main `77d9926fa`, GNU coreutils 9.7, `LC_ALL=C`)

- **Model.** `examples/numfmt/numfmt.ken.md` at the routed batch `bab9018d6`
  for the standard-input loop, and `examples/unexpand/unexpand.ken.md` at
  `16bfa1a7b` for options and messages. Copy from them; do not base on them.
- **Probes**, both working, in `/workspaces/ken/tmp/tee-probe/`. You may copy
  their code.
  - `tee_probe.ken` opens the files with nested `withResource` over the
    operand list and `CreateOrTruncate`, and writes each chunk with
    `writeBytesAt` at a running offset. 100 files work. Memory stays near
    50 MB from 0 to 160 KB of input, and time is linear.
  - `ap.ken` is `-a`: `append_file` with empty bytes creates or checks each
    file before the first read, then `append_file` adds each chunk. This is a
    real append, so another writer's lines survive.
- **Flush.** `write` to standard output is buffered, and errors appear only at
  `flush`. Flush after every chunk. A full device gives `IOError.Other 28`,
  so the tool names that one errno itself; `SPEC-SYSTEM-IO-ERROR-TEXT` will
  replace the table later.
- **Options.** `-a`/`--append`, `-p`, clustered or apart, before or after
  operands; `--` ends them. The operand `-` is a file named `-`.
- **Rows.** `d` is a directory.

  | command | stderr | exit | effect |
  |---|---|---|---|
  | `tee x y` | none | 0 | both files and stdout equal the input |
  | `tee -a x`, `x` holds `old` | none | 0 | `x` is `old` then the input |
  | `tee s s` on `hey` | none | 0 | `s` is `hey` |
  | `tee -a s s` on `hey`, no `s` | none | 0 | `s` is `heyhey` |
  | `tee d no/such z` | `tee: d: Is a directory`, then `tee: no/such: No such file or directory` | 1 | `z` and stdout get the input |
  | `tee ''` | `tee: '': No such file or directory` | 1 | stdout gets the input |
  | `tee f < d` | `tee: read error: Is a directory` | 1 | `f` is created, empty |
  | `tee w > /dev/full` | `tee: 'standard output': No space left on device` | 1 | `w` gets the input |
  | `tee -p f`, reader closed | none | 0 | `f` gets all the input |

  Names go through `shell_escape_bytes`. An output that failed gets no
  further writes and no second message. The tool stops reading once no output
  is left, so `yes | tee -p | true` ends.
- **Divergences**, recorded in the literate file:
  - without `-p`, GNU dies of SIGPIPE when the reader closes. Ken ignores
    SIGPIPE, so the tool stops, prints nothing and exits 3;
  - `-i` and `--output-error` print usage and exit 1, as any other unknown
    option does;
  - a path outside the working directory is refused;
  - under `-a`, a file removed while the tool runs is created again.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Acceptance

- **AC-1.** Every row above matches GNU's bytes, stderr and exit. Expected
  bytes are recorded constants. Add one input of 10,000 bytes, so three reads
  reach two files.
- **AC-2.** With the input pipe held open after its first bytes, those bytes
  reach both the file and the reader of standard output before the pipe
  closes. The test waits on the bytes with a deadline, not on a fixed sleep.
- **AC-3.** Mutations, each red on a named row and green on restore: drop the
  `flush`; write every chunk at offset 0; stop at the first output that
  fails. The file states usage, divergences and authoring findings, among
  them the cost of `writeBytesAt` per byte and any code copied from another
  tool. The new test has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI
  is green.

## Stop conditions

- A row above cannot be met without a new host operation or catalog change.
- The number of open files needs a fixed limit in the source.

Checks: 4 fired: both probes ran; nested writers, append, flush errors, the
directory, missing and closed-reader cases all gave the causes the rows need.
6 fired: `Capability` on main has no operation for priority, ignored signals
or signalling another process; package names and `crates/ken-host` were
grepped for them, not every host call read. 8 fired: without `flush` the probe left
standard output empty after 7 s while the file already held the bytes, so
AC-2 rejects it.
