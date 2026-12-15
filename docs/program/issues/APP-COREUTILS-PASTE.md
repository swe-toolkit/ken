---
id: APP-COREUTILS-PASTE
title: "The coreutils paste tool does not exist. Build examples/paste over Data.Text lines and Derived zip so its output matches paste byte for byte"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-TAC]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. L3b interim client while APP-COREUTILS-JOIN waits on CAT-SORTING-MERGE-JOIN; reuses landed components only. Steward-framed, 2026-12-14."
---

# The paste client

## Objective

A new tool, `examples/paste/paste.ken`, with a README in the shape of
`examples/sort/README.md`. `paste FILE...` prints line i of every file
on output line i, fields separated by TAB, as GNU `paste` does with its
default delimiter and without `-s`.

## Settled inputs

- **Base.** Stack on the TAC exact tip `b7d37f767`, because COMM, TAC
  and this tool all add `scripts/ci-read-sets.tsv` rows.
- **Records.** Records are cut with `lines`, as `examples/tac` cuts
  them. The output drops each record's LF and ends every output line
  with exactly one LF.
- **Pairing.** Use `zip` from `Data.Collections.Derived`, which
  carries `zip_length`, `zip_fst` and `zip_snd`. The README names those
  laws as the tool's proved properties. Padding the shorter record
  list to a common length is the tool's own definition. No new catalog
  law.
- **GNU behavior (measured, coreutils 9.7).**
  - A shorter file contributes empty fields, and every TAB is still
    written: `a\nb\nc\n` with `1\n2\n` prints `a\t1\nb\t2\nc\t\n`, and
    with the files swapped prints `1\ta\n2\tb\n\tc\n`.
  - An unterminated last record gets an LF: `paste` on `x\ny` prints
    `x\ny\n`.
  - Two empty files print nothing and exit 0.
  - An unreadable file prints `paste: NAME: ...` on stderr, writes
    nothing to stdout, and exits 1.
- **No FILE.** GNU reads stdin. This tool exits 2 with usage, as tac
  does. The README records the divergence.

## Acceptance

- **AC-1.** For two and three files of unequal length, a file whose
  last record is unterminated, and two empty files, the output is
  byte-equal to GNU `paste` on the same bytes. Record the constants
  from GNU.
- **AC-2.** Exit codes follow head's scheme: usage 2, an unreadable
  file 1 naming it with nothing on stdout, and a failed write 3.
- **AC-3.** Mutations: drop the padding (output stops at the shortest
  file) and omit the TAB before an empty field. Each must fail a named
  row and pass when restored.
- **AC-4.** CI is green.

## Stop conditions

- The tool needs a new catalog component or law.
- A 64 KiB file does not finish or runs out of memory. Record it as a
  GAP with its size and time, as COMM did.
