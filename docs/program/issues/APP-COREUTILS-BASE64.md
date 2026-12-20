---
id: APP-COREUTILS-BASE64
title: "The coreutils base64 tool does not exist. Build examples/base64 over the proved strict codec so its output matches base64 byte for byte, encoding and decoding"
status: ready
owner: ergo
size: M
tier: T2
gate: architect
depends_on: [CAT-DATA-BINARY-BASE64]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of CAT-DATA-BINARY-BASE64 (L3b). Steward-framed, 2026-12-15."
---

# The base64 client

## Objective

A new tool, `examples/base64/base64.ken.md`, a literate file that is the tool's
only document; there is no separate README (Steward `evt_22jcyhzyvt09g`,
operator 2026-12-18 literate direction). `base64 [-d] [-w COLS] FILE` encodes FILE, or
decodes it with `-d`, through `base64_encode` and `base64_decode` from
`Protocol.Encoding.Base64`.

## Settled inputs

- **Release.** Release when CAT-DATA-BINARY-BASE64 `016de8d29` (routed) lands.
  SPEC-DATA-BINARY-BASE64 AC-2 `62f2194a7` lands ahead of it in the queue.
- **Model.** `examples/tr/tr.ken` is the model for reading FILE with
  `System.IO.readRange` from the filesystem grant root, and its test
  `crates/ken-cli/tests/cat_coreutils_tr.rs` for the harness. There is no
  standard input; FILE is required.
- **Proved properties.** The literate file names the laws behind the output:
  - `base64_decode_encode`: decoding the encoding returns the input;
  - `base64_encode_decode`: any accepted text is the encoding of what it decodes
    to, so the decoder is strict;
  - `base64_encode_length`: the encoding has 4 symbols per started 3-octet
    quantum. Line wrapping, LF removal before decoding and argument parsing are
    the tool's own definitions. No new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).**
  - Encoding wraps at 76 columns by default and ends non-empty output with LF.
    `-w 0` does not wrap. `-w 2` on `Man` prints `TW/Fu` (`/` stands for LF). An
    empty file prints nothing.
  - `Man` encodes to `TWFu`, `Ma` to `TWE=`.
  - Decoding ignores LF anywhere: `TWFu`, `TWFu` + LF and `TWFu` + LF + LF +
    `TWFu` decode to `Man` and `ManMan`.
  - Invalid input (`TW=u`, `TWF`, `TW Fu`, and `TWF=` with nonzero fill bits)
    prints `base64: invalid input` and exits 1.
  - A missing file prints `base64: NAME: No such file or directory` and exits 1.
- **Divergences.** The literate file records each:
  - GNU writes the octets decoded before the first invalid symbol (`TWF=` prints
    `Ma`, `TW=u` prints `M`). The strict decoder accepts or refuses the whole
    input, so the tool prints nothing for invalid input.
  - GNU decodes padding in mid-stream (`TWE=TWFu` prints `MaMan`). The strict
    decoder refuses it, so the tool prints `base64: invalid input` and exits 1.
  - `-i`, any other option, and `-` as a file exit 2 with usage. GNU exits 1 for
    usage; the tool keeps head's scheme.
- **Seed follow-ups from the catalog WP.** In
  `crates/ken-elaborator/tests/cat_protocol_encoding_base64.rs`, read the seed's
  shared block from `conformance/stdlib/protocol-encoding/seed-base64.md` by its
  heading instead of restating it, and add the seed's
  `scripts/ci-read-sets.d/<test-stem>.tsv` row for that test.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `base64` on the same bytes for
  each of these:
  - `Man`, `Ma`, `M` and an empty file, encoded and decoded;
  - all 256 octet values in order, encoded with default wrapping and with
    `-w 0`, then decoded, which uses every one of the 64 symbols;
  - `-w 2` and `-w 76` on a 57-octet input, where 76 is exactly one line;
  - decoding with LF between and after quanta.
  Record the constants from GNU.
- **AC-2.** Exit codes follow head's scheme: 2 for usage, 1 for an
  unreadable file (named) or invalid input, and 3 for a failed write.
  Each invalid input listed above exits 1 and prints nothing to standard
  output.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - wrap at 72;
  - drop the final LF;
  - pass decode input without removing LF.
- **AC-4.** The catalog test reads the seed by heading, and the seed and
  every new test file have their `scripts/ci-read-sets.d/<test-stem>.tsv` rows. CI is
  green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Protocol.Encoding.Base64`.
- A 64 KiB file does not finish or runs out of memory, encoding or
  decoding. Record it as a GAP with its size and time, as COMM did.

Checks: 4 fired: `base64_encode` and `base64_decode` are public over
`List Octet` and the three laws are stated in
`cat_protocol_encoding_base64.rs` at `016de8d29`; tr reads FILE through
`readRange`. 8 fired: each AC-3 mutation changes bytes or an exit that an
AC-1 or AC-2 row pins; nonzero fill (`TWF=`) is refused by both GNU and
the strict decoder, so it is a pinned row, not a divergence.
