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
- `-A` is `-vET`: `\x89\x8a\r\n` prints `M-^IM-^J^M$`.
- The rendering is not injective. The two input bytes `^A` render the
  same as the byte 0x01. No decode law exists, and none is wanted.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (as framed; the Architect may replace them at AC-0)

1. `visible_concat`: the rendering of `a ++ b` is the rendering of `a`
   followed by the rendering of `b`.
2. `visible_output_printable`: every output byte is in 0x20 to 0x7e,
   or is LF, or is tab when `-T` is off.
3. `visible_identity`: on input whose bytes are all in 0x20 to 0x7e or
   LF, and with `-E` off, the rendering is the input.
4. `visible_high`: for `b < 0x80`, the rendering of `[b + 0x80]` is
   `M-` followed by the `-T` rendering of `[b]` with `-E` off.

## Acceptance

- **AC-0 (Architect).** Rules the home, a section and module beside
  `Data.Text.Translate`, and whether laws 1 to 4 fix the rendering on
  every byte or a further law is needed (for example, the caret form
  for controls).
- **AC-1.** The section states the operation, its `-T` and `-E`
  parameters, and every law by public type. The CV and the Architect
  review it, with a Decision.
- **AC-2.** A seed with every measured row above. Two refused twins:
  - a high-byte rule that keeps tab literal in the `M-` position prints
    `M-` then a tab for 0x89 and must fail `visible_high`;
  - a caret rule that subtracts 0x40 instead of adding it renders 0x01
    as `^` then byte 0xc1, and must fail `visible_output_printable`.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class.

The catalog child goes to Foundation and the client to Ergo, each framed
when its predecessor lands.
