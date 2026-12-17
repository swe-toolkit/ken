---
id: SPEC-DATA-TEXT-VISIBLE-BYTES
title: "The coreutils cat client needs the -v/-T/-E visible rendering of bytes (^X, M-, $). No spec section provides one. Contract it with per-byte, printable-output and range laws"
status: ready
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. L3 runway after CAT-DATA-TEXT-BYTE-DUMP; no cat tool and no visible-byte component exist on main 11e9dc10e. Steward-framed, 2026-12-17."
---

# Visible bytes

## Objective

Contract the byte rendering behind `cat -v`, `-T` and `-E` (GNU
coreutils 9.7), with a `Completion laws` list. Client: a future
`examples/cat`. The contract covers one input as bytes. File handling,
option parsing, `-n`, `-b` and `-s` are client work.

## Settled inputs (main `11e9dc10e`, measured, `LC_ALL=C`)

- Bytes 0x20 to 0x7e render as themselves. LF renders as itself.
- Without `-T`, tab renders as itself. With `-T`, tab renders as `^I`.
- With `-E`, LF renders as `$` then LF. `a\tb\n` under `-E` prints
  `a\tb$`.
- Any other byte below 0x20 renders as `^` then the byte plus 0x40:
  0x00 is `^@`, 0x01 `^A`, 0x1b `^[`, 0x1f `^_`, CR `^M`. 0x7f is
  `^?`.
- A byte at 0x80 or above renders as `M-` then the rendering of the
  byte minus 0x80, where tab and LF are always `^I` and `^J` in that
  position: 0x80 is `M-^@`, 0x89 `M-^I` (with or without `-T`), 0x8a
  `M-^J`, 0x9f `M-^_`, 0xa0 `M- `, 0xc3 0xa9 `M-CM-)`, 0xfe `M-~`, 0xff
  `M-^?`.
- `-A` is `-vET`: `\x89\x8a\r\n` prints `M-^IM-^J^M$`. `-e` is `-vE`
  and `-t` is `-vT`.
- `-v` is a mode, not a constant. Without `-v`, controls and high bytes
  pass through raw under `-E`, `-T` and `-ET`.
- With `-E` and without `-v`, a CR immediately before an LF renders as
  `^M`; a lone CR stays raw. The state is per output stream and crosses
  file boundaries:
  - `a\rb\n` prints `a\rb$\n`;
  - `a\r\r\n` prints `a\r^M$\n`;
  - `a\r` at EOF prints `a\r`;
  - `\r\n\r\n` prints `^M$\n^M$\n`;
  - two files `a\r` then `\nb\n` print `a^M$\nb$\n`.
- On `a\tb\x01\x7f\x89\x8a\xff\r\n`, `-E` alone prints
  `a\tb\x01\x7f\x89\x8a\xff^M$\n`, `-T` alone prints
  `a^Ib\x01\x7f\x89\x8a\xff\r\n`, and `-ET` prints
  `a^Ib\x01\x7f\x89\x8a\xff^M$\n`.
- The rendering is not injective. The two input bytes `^A` render the
  same as the byte 0x01. No decode law exists, and none is wanted.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Contract and Completion laws (AC-0 ruled)

The Architect's AC-0 ruling `evt_61d0pmyqgfb5x` (thread
`thr_6vgre44wkz633`) is binding. It fixes the home: chapter
`spec/50-stdlib/85-visible-bytes.md`, module `Data.Text.Visible`, catalog
file `catalog/packages/Data/Text/Visible.ken.md`, in the shape of chapter
78. It fixes the public names: `VisibleMode` (`-v`, `-T`, `-E`),
`caret_byte`, `visible_byte`, the `VisibleState` / `VisibleStep` stream
fold (`visible_start`, `visible_step`, `visible_finish`), `visible_list`
and `visible_bytes`.

Its 13 laws replace the four framed ones. Byte laws: `caret_printable`,
`caret_control`, `caret_delete`, `caret_high`, `visible_tab`,
`visible_newline`, `visible_other`. Stream laws: `visible_pointwise`,
`visible_crlf`, `visible_unpaired`, `visible_empty`, `visible_chunked`,
`visible_output_printable`. Framed law 4 was false at 0x8a.

## Acceptance

- **AC-0 (Architect).** Done: `evt_61d0pmyqgfb5x`.
- **AC-1.** The section states the contract and the 13 laws by public
  type. The CV and the Architect review it, with a Decision.
- **AC-2.** A seed with every measured row above. Three refused twins:
  - a high-byte rule that keeps tab literal in the `M-` position prints
    `M-` then a tab for 0x89 and must fail `caret_high` (or
    `caret_control`, if it makes `caret_byte 0x09` literal);
  - a caret rule that subtracts 0x40 instead of adding it renders 0x01
    as `^` then byte 0xc1, and must fail `caret_control` and
    `visible_output_printable`;
  - `-E` without `-v` that ignores the CR rule renders `\r\n` as
    `\r$\n` and must fail `visible_crlf`.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class.

The catalog child goes to Foundation (size M: 13 laws, induction for the
stream laws; it makes Derived's `concat_map_append` public rather than
adding a copy) and the client to Ergo, each framed when its predecessor
lands.
