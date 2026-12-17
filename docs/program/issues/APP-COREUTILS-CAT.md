---
id: APP-COREUTILS-CAT
title: "The coreutils cat tool does not exist. Build examples/cat over Data.Text.Visible so cat [-AvTEet] FILE... matches GNU cat byte for byte, streaming the render state across chunks and files"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-VISIBLE-BYTES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-DATA-TEXT-VISIBLE-BYTES (spec §85 §3 names examples/cat as its client). L3b. Steward-framed 2026-12-17; released on the VISIBLE landing."
---

# The cat client

## Objective

A new tool, `examples/cat/cat.ken`, with a README in the shape of
`examples/tac/README.md`. `cat [OPTION]... FILE...` writes the files in
argument order, rendered as GNU `LC_ALL=C cat` renders them under `-v`,
`-T`, `-E`, `-A`, `-e`, `-t`, and with no option.

## Settled inputs

- **Base.** The VISIBLE landing on main. Treat anchors as perishable. If
  a fixed input is false on the landed base, stop and report the
  mismatch; do not build around it.
- **The component is §85 as landed.** Options map to one `VisibleMode`
  for the whole output (§85 §3): `-A` sets all three flags, `-e` sets
  `v` and `e`, `-t` sets `v` and `t`, and `-v`, `-T`, `-E` set one each.
  Flags combine, and grouped spellings (`-vE`) are accepted. `-u` is
  accepted and ignored, as GNU does.
- **Streaming, not whole-file.** Read each file with tac's read block
  (`readRange`, 4096-octet buffer), and pass each chunk through
  `visible_step`, carrying the state to the next chunk and across file
  boundaries. Call `visible_finish` once, after the last file. This is
  the composition §85 §3 prescribes; `visible_chunked` is the law that
  makes chunk boundaries irrelevant, and the README names it.
- **Out of scope.** `-n`, `-b`, `-s`, long options, standard input and
  `-` exit 2 with the usage line, and the README lists each as a
  divergence, as cksum and paste do. No catalog change.

## Acceptance

- **AC-1.** Byte-equal to GNU `LC_ALL=C cat` on recorded constants for
  these inputs, each under no option, `-v`, `-T`, `-E`, `-A`, `-e`, `-t`:
  all 256 octets; a text file with HT, CRLF and a bare CR; an empty
  file; a file with no final LF.
- **AC-2.** State crosses boundaries. Under `-E`, files `a\r` then
  `\nb\n` give `a^M$\nb$\n` (the §85 §3 example), and a CR at octet 4096
  followed by LF at 4097 in one file gives `^M$`. Exit codes follow
  head's scheme: usage 2, an unreadable file 1 naming it, a failed write
  3.
- **AC-3.** Mutations, each failing a named row and passing when
  restored: finish once per file instead of once at the end (fails the
  two-file row); start each chunk from `visible_start` (fails the 4096
  row).
- **AC-4.** CI is green.

## Stop conditions

- The tool needs a new catalog component or law.
- A 64 KiB file does not finish or runs out of memory. Record it as a
  GAP with its size and time, as COMM and OD did.
