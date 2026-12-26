---
id: APP-COREUTILS-PR
title: "The pr client: split text files into headed pages of one column, as GNU pr 9.7 does"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-PROCESS-ENVIRONMENT-LOOKUP, APP-COREUTILS-SHARED-INPUT-LOOP]
blocks: []
github: null
origin: "Cycle 12, text slot (operator 2026-12-18). Steward-framed 2026-12-26; GNU 9.7 measured the same day."
---

# The pr client

## Objective

A new tool, `examples/pr/pr.ken.md`, literate as `examples/pwd/pwd.ken.md` is.
With `LC_ALL=C` and `TZ=UTC`, it writes what GNU `pr` 9.7 writes for one column
of text:

    pr [+FIRST[:LAST]] [-dFfrtT] [-h TITLE] [-l LINES] [-n[SEP][DIGITS]]
       [-N NUMBER] [-o MARGIN] [--] [FILE]...

It reads each file as a stream: a file larger than memory can be paged.

## Fixed inputs

GNU's answers are in `out.txt` and `out2.txt` in
`/workspaces/ken/tmp/stw-pr-gnu.r3Op`; `p.sh` and `p2.sh` beside them made them.

- **A page** is 66 lines, or `-l`: two blank lines, the header, two blank lines,
  the text, five blank lines. With `-l` 10 or less there is no header and no
  trailer, as with `-t`. The last page is filled with blank lines.
- **The header** is 72 columns: the file's modification time, as in
  `2026-03-04 05:06`, the name as it was given or `-h`, and `Page N`. The name is
  centred in what is left, with the odd space on the right; at least one space
  stands on each side. Standard input has the current time and an empty name.
- **A form feed** ends its page. One that follows a full page ends that page
  only, and two in a row give an empty page. One newline directly after a form
  feed is dropped. With `-t` the form feed is written where it stands; `-T`
  drops it.
- **`-F` and `-f`** end a page with a form feed in place of the blank lines.
- **`-n`** counts every line, five places wide and then a tab. A longer number
  keeps its last digits. The count goes on over pages that `+FIRST` skips.
- **`+FIRST`** past the end writes `pr: starting page number 9 exceeds page
  count 1` and exits 0. A malformed range such as `+3:2` is taken as a file
  name. With `-t`, pages of `-l` lines are still counted.
- **`-o`** also indents the first line of a page and blank text lines, as the
  files above show.
- **Files:** an empty one writes nothing. One that cannot be read gives a
  message, or none with `-r`; the rest are written and the exit is 1. Options
  may follow a file, even with `POSIXLY_CORRECT` set, and that variable changes
  the form of the date.

If a fixed input is false on the landed base, stop and report the mismatch.

## Accepted divergences

- The standing list (`evt_3bjbtwcp2k4n4`), each with its row.
- **Refused by name, exit 1, nothing written:** several columns (`-2`, `-a`,
  `-m`), `-c`, `-D`, `-e`, `-i`, `-J`, `-s`, `-S`, `-v`, `-w`, `-W` and long
  options.
- **Time zone:** as in `examples/date/date.ken.md`. A `TZ` other than UTC is an
  error when a header would be written, never a wrong time. `-t` does not read
  it.

## Acceptance

- **AC-1.** Every command of the two scripts gives GNU's octets, stderr and exit
  in the interpreter, or is a divergence named above with its own row. The
  expected octets are recorded constants, and the test sets each file's time.
- **AC-2.** Memory: the resident size for a file of 1 MiB and for one of 4 MiB
  differs by less than 8 MiB in the interpreter with `-t -n`. If that needs more
  than a minute, use smaller files and give the numbers.
- **AC-3.** Mutations, each red in a named row: put the odd space of the header
  on the left; start the count at the first page written; treat a form feed
  after a full page as an empty page; fill the last page one line short.
- **AC-4.** The native clause: the first refusal of `ken native-build`, or that
  it builds, or after how long it was stopped. If it builds, the rows of AC-1
  run natively too. CI is green.

## Stop

- Two of GNU's answers cannot come from one rule. Report the pair; do not add a
  special case for a row.

Checks: 3 fired: no other node or example names `pr`. 4 fired: `date` renders a
time, `stat` reads a modification time, `fold` and `nl` read lines from a
stream. 8 fired: an odd and an even length of title are both in the scripts, so
a header centred by the wrong rule fails.
