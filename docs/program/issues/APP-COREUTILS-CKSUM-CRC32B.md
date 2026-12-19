---
id: APP-COREUTILS-CKSUM-CRC32B
title: "The coreutils cksum tool does not exist. Build examples/cksum over the proved chunked CRC-32 so `cksum -a crc32b` output matches GNU byte for byte"
status: ready
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-PROTOCOL-ENCODING-CRC32]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Ergo client of the landed Protocol.Encoding.Crc32 (L3b), filling the ring while CAT-DATA-BINARY-BASE64 is queued. Steward-framed, 2026-12-15."
---

# The cksum client

## Objective

A new tool, `examples/cksum/cksum.ken`, with a README in the shape of
`examples/wc/README.md`. `cksum -a crc32b FILE...` prints, for each FILE
in order, `CRC SIZE FILE`: the decimal CRC-32 of the file's bytes, its
size in bytes, and its name, separated by single spaces. The CRC comes
from `crc32_update` over each chunk the tool reads, then `crc32_final`
once, all from `Protocol.Encoding.Crc32`.

## Settled inputs

- **Release.** Ready now. `Protocol.Encoding.Crc32` is on main. This WP
  yields to APP-COREUTILS-BASE64 only if both are ready and one build slot
  is free.
- **Model.** `examples/wc/wc.ken` is the model for reading each FILE in
  chunks with `System.IO.readRange` from the grant root and for printing a
  decimal count; `crates/ken-cli/tests/cat_coreutils_wc.rs` is the model
  for the harness. There is no standard input; at least one FILE is
  required.
- **Proved properties.** The README names the laws behind the output:
  - `crc32_update_append`: continuing the register across a chunk boundary
    equals updating over the joined bytes, so the read size never changes
    the result;
  - `crc32_append`: the one-shot `crc32` equals the chunked update finished
    once.
  Argument parsing and output formatting are the tool's own definitions.
  No new catalog law.
- **GNU behavior (measured, coreutils 9.7).**
  - `abc` prints `891568578 3 a.txt`; `123456789` prints
    `3421780262 9 c.txt` (the standard check value `CBF43926`); an empty
    file prints `0 0 e.txt`; the 256 octets 0..255 in order print
    `688229491 256 all.bin`.
  - Several files print one line each, in order. A missing file prints
    `cksum: NAME: No such file or directory` to standard error, the later
    files are still summed, and the exit is 1.
  - `--tag` and `--untagged` do not change crc32b output.
- **Divergences.** The README records each:
  - Only `-a crc32b` is supported. Plain `cksum` (the POSIX CRC) and every
    other algorithm or option exit 2 with usage. GNU exits 1 for an
    unknown option; the tool keeps head's scheme.
  - No standard input, and `-` is not a file name.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `cksum -a crc32b` on the same
  files for each of these: `abc`, `123456789`, an empty file, the 256
  octets in order, a 64 KiB file read in more than one chunk, and all of
  them in one invocation. Record the constants from GNU.
- **AC-2.** Exit codes: 0 when every file was summed, 1 when a file could
  not be opened or read (named on standard error, later files still
  summed), 2 for usage, 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - apply `crc32_final` after every chunk instead of once;
  - print the CRC in hexadecimal;
  - stop at the first unreadable file.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Protocol.Encoding.Crc32`.
- A 64 KiB file does not finish or runs out of memory. Record it as a GAP
  with its size and time, as COMM did, and keep that row at the largest
  size that finishes.

Checks: 4 fired: `crc32_update`, `crc32_final`, `crc32_init` and
`crc32_value` are public in `catalog/packages/Protocol/Encoding/Crc32.ken.md`
on main (:124-301), and both laws are stated there (:324, :339); wc reads
FILE... in chunks through `readRange`. 8 fired: the first AC-3 mutation
changes the CRC only when a file spans two chunks, so the 64 KiB row is
what reddens it; GNU prints a decimal CRC, so the hexadecimal mutation
changes every nonempty row.
