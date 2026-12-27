---
id: APP-COREUTILS-TAIL-DROP-IN
title: "tail prints what GNU tail prints for every option except those that follow a growing file, and reads only the end of a large file"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-HEAD-DROP-IN]
blocks: []
github: null
origin: "Cycle 12, parity slot (operator 2026-12-18, 2026-12-22: one landed tool to feature parity). Steward-framed 2026-12-26; GNU 9.7 measured the same day."
---

# tail as a drop-in replacement

## Objective

`examples/tail/tail.ken` becomes the literate `examples/tail/tail.ken.md`, and
its README goes. With `LC_ALL=C` it writes what GNU `tail` 9.7 writes, with its
messages and exit codes, for every option that does not follow a file.
`APP-COREUTILS-TAIL-FOLLOW` comes after it and completes the parity.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-tail-gnu/measure.sh DIR` prints 268
  cases; `out.txt` beside it holds them. It works only in a new folder under
  `DIR`. Among them, where `g` holds `a`, `b`, `c` and no last newline:

| Command | Exit | Output or message |
|---|---|---|
| `tail -n +2 g`, `tail -c +2 g` | 0 | from line 2; from octet 2. `+0` and `+1` print everything |
| `tail -n -1 g` | 0 | the last line: a minus sign changes nothing |
| `tail -n 0 no`, `no` does not exist | 0 | nothing: with a count of 0 no file is opened |
| `tail d g`, `d` is a directory | 1 | both headers, then `tail: error reading 'd': Is a directory` |
| `tail -1 g`, `-1c`, `-1l`, `-1b`, `+2 g`, `+2c g`, `-l f` | 0 | the old form, for at most one file |
| `tail -2 f g`, `tail -2q f`, `tail -1 -2 f` | 1 | `tail: option used in invalid context -- 2`, or `-- 1` |
| `tail +2 f g` | 0 | `+2` is a file name here |
| `tail -c +K g`, `tail -c 1g g` | 1 | `tail: invalid number of bytes: '+K'`; the same with `'1g'` |
| `tail --pid=1 g`, `tail --retry g` | 0 | the text, and a warning that the option is ignored without following |
| `tail big -n +2 >/dev/full`, `tail f f >/dev/full` | 1 | two different texts for a lost write |

- **What is there.** `head.ken.md` has the option parsing, the counts of any size,
  the headers and the quoting. `Data.Text.Lines` proves `tail_chunked` and the
  laws of `tail_bytes`.
- **What is wrong today** (its README): a count above 100000 is refused, 64 KiB
  take 134 s, one line of 4 KiB takes 540 s, and the options are `-n N` alone.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The tool, with every option of `tail --help`. **The options that follow** (`-f`,
  `-F`, `--follow`) are read and checked as GNU does, then refused with a plain
  message and exit 1. `--retry`, `--pid`, `-s` and `--max-unchanged-stats` without
  them do what GNU does.
- **A count of any size,** and no cost that grows with the count itself.
- **It reads a regular file from its end.** `tail -n 10` of a file of 1 MiB reads
  only the blocks it needs. A file whose size does not say what it holds, as in
  `/proc`, and standard input are read from the start, and only what may still be
  printed is kept.
- **It prints `+N` as it reads,** so it holds no more than a block.
- **Proved in the text or in `Data.Text.Lines`:** the output of `-n N` and `-c N`
  does not depend on where the reads split the input, for reading from the start
  and from the end. Use the laws that exist; no new axiom.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and `--help` and `--version` with the
  tool's own text. Paths stay inside the working directory.
- The options that follow, until the next package.

## Acceptance

- **AC-1.** Rows for every case the script prints, in the interpreter: stdout,
  stderr and exit. Cases with `/proc` and `/dev/full` are tested as `head` does.
- **AC-2.** A line that crosses two reads, and one that is longer than two blocks,
  read from the start and from the end.
- **AC-3.** `-n 10` of 1 MiB takes no more time and memory than of 64 KiB, within
  the noise that the handoff states. `-n +2` of 256 KiB takes no more memory than
  of 64 KiB.
- **AC-4.** Mutations, each red on a named row: the end of the file is not read
  when it lacks a last newline; one block too few from the end; `+N` counts from
  0; a count of 0 opens the file.
- **AC-5.** The handoff gives the first native refusal, or that it builds, or that
  the build did not finish and when it was stopped. The other users of the old
  file, among them `cat_coreutils_follow_links` and
  `rt_console_write_lost_unfinished_line`, still work. CI is green.

## Stop

- Reading from the end needs a law that `Data.Text.Lines` cannot state without a
  change to one that another tool uses.

Checks: 3 fired: `examples/tail` is named by three test files, two read-set tables
and its README. 4 fired: `System.IO.readRange` takes an offset, and an open file
gives its size, so reading from the end needs no new host operation; not run.
