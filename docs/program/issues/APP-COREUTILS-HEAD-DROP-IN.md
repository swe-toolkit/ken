---
id: APP-COREUTILS-HEAD-DROP-IN
title: "The head tool reads one file with -n up to 100000 and nothing else. Bring it to parity with GNU head 9.7: every option, any count, standard input, several files, GNU's messages"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WC-HEAD, APP-COREUTILS-LOST-OUTPUT-SHARED, RT-CONSOLE-WRITE-LOST-UNFINISHED-LINE]
blocks: []
github: null
origin: "Cycle 9, parity slot (operator 2026-12-18, 2026-12-22: one landed tool to feature parity). Steward-framed 2026-12-25; GNU 9.7 measured the same day."
---

# head as a drop-in replacement

## Objective

`examples/head/head.ken` becomes the literate `examples/head/head.ken.md`, and
its README goes. With `LC_ALL=C` it writes what GNU `head` 9.7 writes, with its
messages and exit codes, for every option.

## Fixed inputs

- **GNU's answers.** `/workspaces/ken/tmp/stw-head-gnu/measure.sh DIR` prints about
  190 cases; `out.txt` beside it holds them. It works only in a new folder under
  `DIR`. Among them, where `g` holds `a`, `b`, `c` and no last newline:

| Command | Exit | Output or message |
|---|---|---|
| `head -n -1 g`, `head -c -4 g` | 0 | `a`, `b`; the first octet |
| `head -n 99999999999999999999999 g` | 0 | the whole file |
| `head d g`, `d` is a directory | 1 | the header of `d`, then an empty line, the header and text of `g`; `head: error reading 'd': Is a directory` |
| `head -n 0 d` | 0 | nothing: it is opened and not read |
| `head -vq g e` | 0 | no headers: the last of the two options wins |
| `head -2q f g`, `head -1kc f` | 0 | the old form, with trailing letters |
| `head -n 3 -1 f` | 1 | `head: invalid trailing option -- 1` |
| `head -c K g` | 0 | a suffix without digits counts as 1 of it |
| `head -c 1g g` | 1 | `head: invalid number of bytes: '1g'` |
| `head - - <g` | 0 | two headers; all the text is under the first |

- **What is there.** `Data.Text.Lines` proves `head_chunked` and the laws of
  `tail_bytes` and `front_records`. `wc`, `cat` and `uniq` have the option
  parsing, the quoting and the lost-output record that `head` needs.
- **The old cap** of 100000 lines comes from carrying the count as a `Nat`.

If a fixed input is false on the landed base, stop and report the mismatch.

## Deliverable

- The tool, with every option of `head --help`.
- **A count of any size,** and no cost that grows with the count itself.
- **It stops reading** when nothing more is owed, and prints each part before the
  next read, so `head -n 1` on an endless input ends. The negative forms hold
  only what may still be dropped, not the file.
- **Proved in the text or in `Data.Text.Lines`:** for `-n N`, `-n -N`, `-c N` and
  `-c -N`, the output does not depend on where the reads split the input. Use
  the laws that exist; no new axiom.

## Accepted divergences, each with its own row

- The standing list for coreutils tools, and `--help` and `--version` with the
  tool's own text. Paths stay inside the working directory.
- **What is left on standard input.** GNU moves a seekable input back to the end
  of what it printed, so in `(head -n 1; cat) <f` the second command goes on at
  line 2. If Ken has no operation for that, state it.

## Acceptance

- **AC-1.** Rows for every case the script prints, in the interpreter: stdout,
  stderr and exit.
- **AC-2.** A row splits a line, and the last lines that a negative count drops,
  across two reads.
- **AC-3.** `head -n 1` and `head -c 1` of a pipe that never ends both finish.
  `-n -2` of 256 KiB takes no more memory than of 64 KiB.
- **AC-4.** Mutations, each red on a named row: print the header of a file that
  cannot be opened; keep one line too few for `-n -N`; read on after the last
  owed line.
- **AC-5.** The handoff gives the first native refusal, or that it builds. The
  one-byte helpers and other users of the old file still work. CI is green.

## Stop

- A count of any size needs a change to a law of `Data.Text.Lines` that another
  tool uses.

Checks: 3 fired: `examples/head` is named by its test
`cat_coreutils_head`, the read-set table and its README. 4 fired: no landed
example repositions standard input, so the text allows that divergence.
