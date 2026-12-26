---
id: APP-COREUTILS-OD
title: "The coreutils od tool does not exist. Build examples/od over the proved byte dump so `od -t x1 [-A o|x|n] [-v] FILE` matches GNU byte for byte"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [CAT-DATA-TEXT-BYTE-DUMP]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-DATA-TEXT-BYTE-DUMP (Foundation r2 955755e42, routed). Steward-framed, 2026-12-17."
---

# The od client

## Objective

A new tool, `examples/od/od.ken`, with a README in the shape of
`examples/tac/README.md`. `od -t x1 [-A o|x|n] [-v] FILE` prints
`byte_dump address verbose` of FILE's bytes, from `Data.Text.ByteDump`
(spec §84).

## Settled inputs

- **Release.** Release when CAT-DATA-TEXT-BYTE-DUMP lands on main.
- **Model.** `examples/tac/tac.ken` reads a whole file through
  `readRange` and a 4096-octet buffer, then computes once. Copy that
  read. The dump is one `byte_dump` call on the whole input: §84 states
  no law for dumping in chunks, so a chunked loop would be unproved
  output. The harness model is `crates/ken-cli/tests/cat_coreutils_tac.rs`.
  There is no standard input; FILE is required.
- **Options.** `-A o` is `Some DumpOctal` and the default, `-A x` is
  `Some DumpHexadecimal`, and `-A n` is `None`. `-v` sets `verbose`.
  `-t x1` is required, so the tool's argv is a GNU argv. GNU also
  accepts the joined spellings `-Ax` and `-tx1`.
- **Proved properties.** The README names the laws behind the output:
  `dump_rows_concat`, `dump_verbose_shape`, `squeeze_expand`,
  `squeeze_canonical` and `address_roundtrip`. Option parsing and the
  file read are the tool's own. No new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`; `|` ends a
  line).**
  - `foo` LF: `0000000 66 6f 6f 0a|0000004|`. With `-A n`:
    ` 66 6f 6f 0a|`.
  - An empty file: `0000000|`. With `-A n`, nothing.
  - 17 zero bytes, with or without `-v`:
    `0000000 00×16|0000020 00|0000021|`.
  - 48 zero bytes: `0000000 00×16|*|0000060|`. With `-v`, three rows.
  - `abcdefghijklmnopqrstu` with `-A x`:
    `000000 61 ... 70|000010 71 72 73 74 75|000015|`.
  - 16 zero bytes, 16 `A`, 32 zero bytes, `xy`:
    `0000000 00×16|0000020 41×16|0000040 00×16|*|0000100 78 79|0000102|`.
    Only an adjacent equal row is squeezed.
  - A missing file: `od: NAME: No such file or directory`, exit 1.
- **Divergences.** The README records each:
  - GNU defaults to `-t o2` and accepts other `-t` formats, `-j`, `-N`,
    `-w`, standard input and several files. The tool exits 2 with usage
    for any of them.
  - GNU exits 1 for a bad radix (`-A q`). The tool exits 2, keeping the
    tac scheme.
  - Memory grows with the file, as for tac. The README records a
    measured figure.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `od` on the same argv and
  bytes for every GNU row above in all three `-A` modes, with and
  without `-v`, plus a file of all 256 octet values in order. Record the
  constants from GNU.
- **AC-2.** Exit codes follow the tac scheme: 2 for usage, 1 for an
  unreadable file (named), and 3 for a failed write.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - ignore `-v`: the 48-zero `-v` row is red;
  - pass `Some DumpOctal` for `-A n`: the `-A n` empty-file row is red.

  Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row. CI is
  green on the exact candidate.

## Stop conditions

- A GNU row above is not derivable from §84 on the landed catalog:
  report it to the Architect.
- The tool needs a catalog change.

Checks: 4 fired: §84 on main declares `byte_dump (address : Option
DumpRadix) (verbose : Bool) (input : Bytes) : Bytes` and the five laws
named above, and `examples/tac` reads a whole file through `readRange`.
8 fired: the ignore-`-v` mutant passes every row without a repeated
full row, including the 17-zero `-v` row, so AC-3 names the 48-zero row.
