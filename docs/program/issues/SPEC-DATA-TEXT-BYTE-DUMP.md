---
id: SPEC-DATA-TEXT-BYTE-DUMP
title: "The coreutils od client needs a byte dump: 16-byte rows of two-digit hex behind a radix address, with repeated rows squeezed to '*'. No spec section provides one. Contract it with chunking, squeeze and address laws"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: favour breadth. Spec lane runway while SPEC-DATA-BINARY-SHA256 waits on operator fork K1/K0; its catalog child supplies L3 after CAT-FILESYSTEM-PATH-NAME. Steward-framed, 2026-12-17."
---

# Byte dump

## Objective

Contract the operation behind `od -t x1` (GNU coreutils 9.7), with its
`-A o|x|n` address radix and `-v`, with a `Completion laws` list. Client:
a future `examples/od`. The contract covers one input as bytes. File
handling, option parsing, other `-t` types, `-j`, `-N` and `-w` are
client work or out of scope.

## Settled inputs (main `f767f4206`)

- **GNU 9.7 behaviour, measured** (`LC_ALL=C`):
  - A row holds up to 16 input bytes. A row line is the row's address,
    then a space and two lowercase hex digits per byte.
  - The address is the offset of the row's first byte. With `-A o`
    (the default) it is octal, 7 digits; with `-A x` it is hex, 6
    digits; both are zero-padded. With `-A n` there is no address and
    no final line; the row line starts with the space.
  - After the last row comes a line holding only the input length as an
    address. Empty input prints only `0000000`.
  - `foo\n` prints `0000000 66 6f 6f 0a` then `0000004`.
  - Without `-v`, a full row equal to the row before it is not printed.
    The first suppressed row of a run prints one `*` line instead, and
    later rows of the run print nothing. 48 zero bytes print the first
    row, `*`, then `0000060`.
  - 32 zero bytes, `A`, 32 zero bytes print rows at `0000000`, `*`,
    `0000040` (`41 00 ..`), `0000060` (all zero, printed because it
    differs from the row before it), `0000100` (`00`), then `0000101`.
    A short last row is always printed.
  - With `-v`, 17 zero bytes print rows at `0000000` and `0000020`,
    then `0000021`.
  - `-A x` on `abcdefghijklmnopqrstu` prints `000000 61 .. 70`,
    `000010 71 72 73 74 75`, then `000015`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (as framed; the Architect may replace them at AC-0)

1. `dump_rows_concat`: concatenating the rows' bytes gives the input.
   Every row but the last holds 16 bytes, and the last holds 1 to 16.
2. `dump_verbose_shape`: the `-v` dump of input `b` is one row line per
   row, at addresses 0, 16, 32 and so on, then the final line at
   `length b`.
3. `squeeze_expand`: replacing each `*` line by copies of the row
   before it, each with its own address, gives the `-v` dump. So
   squeezing loses nothing.
4. `address_roundtrip`: for each radix, reading an address line back
   gives the offset it renders.

## Acceptance

- **AC-0 (Architect).** Rules the home, a new section with a module.
  Also rules whether laws 1 to 4 fix the dump on every input, or a
  further law is needed (for example, that `*` never follows `*`).
- **AC-1.** The section states the operation, its radix and verbose
  parameters, and every law by public type. The CV and the Architect
  review it, with a Decision.
- **AC-2.** A seed with every measured row above. Three refused twins:
  - a squeeze that compares a row with the last printed row, not the
    row before it, drops the `0000060` row in the second example and
    must fail `squeeze_expand`;
  - a squeeze that suppresses a short last row whose bytes are a prefix
    of the row before it prints `*` instead of `0000020 00` for 17 zero
    bytes without `-v`, and must fail `squeeze_expand`;
  - an address that is the row number, not the byte offset, prints
    `0000001` for the second row and must fail `dump_verbose_shape`.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class.

The catalog child goes to Foundation and the client to Ergo, each framed
when its predecessor lands.
