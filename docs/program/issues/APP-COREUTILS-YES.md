---
id: APP-COREUTILS-YES
title: "The yes client: write its operands, or y, until the reader goes, as GNU yes 9.7 does"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-PROCESS-ENVIRONMENT-LOOKUP]
blocks: []
github: null
origin: "Cycle 12, process slot (operator 2026-12-18). Steward-framed 2026-12-26; GNU 9.7 measured the same day."
---

# The yes client

## Objective

A new tool, `examples/yes/yes.ken.md`, literate as `examples/pwd/pwd.ken.md` is.
With `LC_ALL=C`, `yes [--] [STRING]...` writes what GNU `yes` 9.7 writes, for as long
as somebody reads, in memory that does not grow. It is the first client whose
ordinary run has no end of its own.

## Fixed inputs

GNU's answers are in `/workspaces/ken/tmp/stw-yes-md5.bDF0/out.txt`; `p.sh` beside it
made them.

- **The line** is the operands joined by one space, or `y` when there is none, and a
  newline. Operands are octets, so `\377` and a newline inside pass unchanged. An
  empty operand gives an empty line.
- **`--`** is dropped wherever it ends the options: `yes a -- b` writes `a b`, and
  `yes -- --` writes `--`.
- **Options** may follow an operand: `yes a -n` is refused. With `POSIXLY_CORRECT`
  set, even empty, it writes `a -n`. The texts are `yes: invalid option -- 'n'` and
  the line that names `--help`, with exit 1.
- **A write that fails** ends the run with exit 1 and one line,
  `yes: standard output: ` and the reason. The text is not `write error`.
- **A reader that goes:** with `SIGPIPE` ignored, as a Ken program has it, GNU writes
  `yes: standard output: Broken pipe` and exits 1.

If a fixed input is false on the landed base, stop and report the mismatch.

## Design limits

- **One write carries many lines.** The tool repeats the line to at least 8 KiB
  before the loop and writes that block on each turn. A line longer than that is
  written whole.
- **The loop has a bound** of at least 2^54 turns, stated in the text, with a message
  and exit 1 at its end. The standing list allows this without a row.

## Accepted divergences

- The standing list (`evt_3bjbtwcp2k4n4`), each with its row. A closed standard
  output is not reported, so `yes >&-` runs on: the text says so, and no test runs
  it without a time limit.
- Long options are refused as `pwd` refuses them, with exit 1.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter, each with a reader that takes a
  fixed number of octets and leaves: every command in that file that is not a stated
  divergence, and a line of 20,000 octets. Compared are the octets, stderr and exit.
- **AC-2.** Memory: the resident size after 200 turns and after 2,000 turns differs
  by less than 5 MiB in the interpreter. If the interpreter needs more than a minute
  for that, use fewer turns and give the numbers.
- **AC-3.** Mutations, each red in a named row: join with two spaces; keep the `--`;
  write one block and stop; say `write error`.
- **AC-4.** The native clause: the first refusal of `ken native-build`, or that it
  builds, or after how long it was stopped. If it builds, the rows of AC-1 run
  natively too, and the handoff gives its octets for one second. CI is green.

## Stop

- Memory grows with the number of turns. Report where, with the numbers.

Checks: 3 fired: no other node or example names `yes`. 4 fired: `pwd` and `cat` have
the pieces, a look-up in the environment and a console write in a loop. 8 fired: a
tool that writes once and stops passes a row that reads less than one block, so AC-1
has readers that take more.
