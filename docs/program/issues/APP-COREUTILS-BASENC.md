---
id: APP-COREUTILS-BASENC
title: "The basenc client: encode and decode base64, base64url, base32, base32hex, base16, base2 in both bit orders and z85, as GNU basenc 9.7 does"
status: merged
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-SYSTEM-IO-FOLD-STDIN, APP-COREUTILS-TRUNCATE]
blocks: []
github: null
origin: "Cycle 11, text slot (operator 2026-12-18). Steward-framed 2026-12-25; GNU 9.7 measured the same day."
---

# The basenc client

## Objective

A new tool, `examples/basenc/basenc.ken.md`, literate as `examples/printenv` is.
With `LC_ALL=C`, `basenc --ENCODING [-d] [-i] [-w COLS] [--] [FILE]` writes what
GNU `basenc` 9.7 writes and exits as it does. Without FILE, or for `-`, it reads
standard input.

## Fixed inputs

- **GNU's answers.** 114 commands with output and exit are in
  `/workspaces/ken/tmp/stw-basenc.JMNV/out.txt`; `run.sh` beside it makes them.
  Among them, for a file `b` with the octets `FF FE FD FC`:

| Command | Result |
|---|---|
| `--base64url b`, `--base16 b`, `--z85 b` | `__79_A==`, `FFFEFDFC`, `%nI#{` |
| `--z85` on 3 octets | `invalid input (length must be multiple of 4 characters)`, exit 1 |
| `--base16 -d` on `6162zz` | writes `ab`, then `invalid input`, exit 1 |
| `--base16 -d` on `fffe` | lower case is read |
| `--base32hex -d` on `c5h66===` | lower case is refused |
| `--base64url -d` on `__79_A` | a last group without `=` is read |
| `--base64url -d` on `__79_A==YWJj` | a new group may follow `=` |
| `--base16 --base2msbf b` | the last encoding named counts |
| `--base64u b`; `--base2 b` | a clear short form is taken; an unclear one is refused, with the list |
| no encoding | `missing encoding type`, exit 1 |

- **`base64` and `base32` stay as they are.** Their strict catalog decoders refuse
  a whole input, so they cannot give GNU's partial output. This tool therefore
  decodes group by group and gives the octets before the first bad symbol.
- `-w` takes what `base64.ken.md` states that GNU takes: blanks before, a sign,
  and 0 for a number above 2^63 - 1.

If a fixed input is false on the landed base, stop and report the mismatch.

## Design

- **One description of an encoding,** not eight programs: its symbols, how many
  octets and symbols make a group, and whether `=` fills the last one. One encoder
  and one decoder read it. `z85` has its own arithmetic and may have its own pair.
- The decoder is a function without effects that takes the octets so far and the
  next chunk, so the tool does not hold the whole input.

## Accepted divergences, each with its own row

- `--help` and `--version` are refused as unknown options are.
- The standing list of divergences (`evt_3bjbtwcp2k4n4`) applies.

## Acceptance

- **AC-1.** Rows against GNU in the interpreter for each command in that file:
  stdout, stderr and exit.
- **AC-2.** For each encoding, the encoder and the decoder give back every one of the
  256 octets, in each position of a group. The row compares the text with GNU's too.
- **AC-3.** One input is cut into chunks at each place inside a group, and the output
  is the same. Decoding must not depend on how the input was read.
- **AC-4.** Mutations, each red in a named row: exchange the two bit orders; drop the
  octets before a bad symbol; reset the group at the end of a chunk. CI is green.

## Stop

- An invalid input ends with exit 0, in any case that GNU refuses.

Checks: 4 fired: `Octet`, `from_host` and `octet_value` are in
`Protocol.Encoding.Varint`, and three landed tools use them. 3 fired: no node or
example names `basenc`. 8 fired: a decoder that refuses the whole input also exits 1,
so AC-1 compares stdout for the invalid inputs.
