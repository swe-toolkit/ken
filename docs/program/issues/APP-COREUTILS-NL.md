---
id: APP-COREUTILS-NL
title: "The coreutils nl tool does not exist. Build examples/nl over Data.Text lines and render_decimal so its output matches nl byte for byte"
status: active
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-PASTE]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. L3b interim client while APP-COREUTILS-JOIN waits on CAT-SORTING-MERGE-JOIN; reuses landed components only. Steward-framed, 2026-12-15."
---

# The nl client

## Objective

A new tool, `examples/nl/nl.ken`, with a README in the shape of
`examples/sort/README.md`. `nl FILE...` numbers the non-empty lines of
its files as one stream, as GNU `nl` does with its default options.

## Settled inputs

- **Base.** Stack on the PASTE exact tip `2d9fa2369` (routed), because
  PASTE and this tool both add `scripts/ci-read-sets.d/<test-stem>.tsv` rows.
- **Records.** Records are cut with `lines`, as `examples/tac` cuts
  them. Every output line ends with exactly one LF.
- **Number text.** Use `render_decimal` from
  `Capability.Parsing.Numeric`, as `examples/wc` does. The README names
  `format_digits_roundtrip` as the proved property behind it. Padding,
  the counter and the blank-line rule are the tool's own definitions.
  No new catalog law.
- **GNU behavior (measured, coreutils 9.7).**
  - A non-empty line prints its number right-aligned in 6 columns, a
    TAB, then the line: `a\n\nb\n` prints `     1\ta\n       \n     2\tb\n`.
  - An empty line is not numbered and prints 7 spaces and an LF, and
    does not advance the counter.
  - Numbering continues across files: `nl F G` numbers G from where F
    stopped.
  - An unterminated last record gets an LF: `x\ny` prints
    `     1\tx\n     2\ty\n`.
  - A number wider than 6 digits is not truncated: line 1000000 prints
    `1000000\t...`.
  - An empty file prints nothing and exits 0.
  - An unreadable file prints `nl: NAME: ...` on stderr, the remaining
    files are still numbered and printed, and the exit status is 1.
- **Divergences.** With no FILE, GNU reads stdin; this tool exits 2
  with usage, as tac does. GNU treats lines of exactly `\:`, `\:\:` or
  `\:\:\:` as section delimiters; this tool numbers them as text. The
  README records both.

## Acceptance

- **AC-1.** For a file with an empty line between numbered lines, two
  files numbered as one stream, a file whose last record is
  unterminated, an empty file, and a file of only empty lines, the
  output is byte-equal to GNU `nl` on the same bytes. Record the
  constants from GNU.
- **AC-2.** Exit codes follow head's scheme: usage 2, an unreadable
  file 1 naming it with the other files still printed, and a failed
  write 3.
- **AC-3.** Mutations: number empty lines, and restart the counter at
  each file. Each must fail a named row and pass when restored.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv`
  row, and CI is green.

## Stop conditions

- The tool needs a new catalog component or law.
- A 64 KiB file does not finish or runs out of memory. Record it as a
  GAP with its size and time, as COMM did.

Checks: 4 fired: render_decimal is imported by examples/wc on main
1dce533b6; format_digits_roundtrip is at Numeric.ken.md:590. 8 fired:
each AC-3 mutation changes bytes the AC-1 rows pin (blank-line row and
two-file row).
