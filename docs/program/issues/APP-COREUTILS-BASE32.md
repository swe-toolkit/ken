---
id: APP-COREUTILS-BASE32
title: "The coreutils base32 tool does not exist. Build examples/base32 over the proved strict codec so its output matches base32 byte for byte, encoding and decoding"
status: merged
owner: ergo
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-BINARY-BASE32, APP-COREUTILS-BASE64]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Client of SPEC-DATA-BINARY-BASE32 (landed 29193e47c). Steward-framed, 2026-12-16."
---

# The base32 client

## Objective

A new tool, `examples/base32/base32.ken`, with a README.
`base32 [-d] [-w COLS] FILE` encodes FILE, or decodes it with `-d`,
through `base32_encode` and `base32_decode` from
`Protocol.Encoding.Base32`.

## Settled inputs

- **Release.** Release when APP-COREUTILS-BASE64 lands. Its tool is the
  model for wrapping, LF removal, arguments, exits and the test harness.
  Copy what is the same and change only the codec calls and the name. If
  the wrapping or LF removal is identical, report it as a reuse finding in
  the handoff. Do not factor it into a shared component in this WP.
- **Proved properties.** The README names the laws behind the output:
  - `base32_decode_encode`: decoding the encoding returns the input;
  - `base32_encode_decode`: any accepted text is the encoding of what it
    decodes to, so the decoder is strict;
  - `base32_encode_length`: the encoding has 8 symbols per started
    5-octet group.
  No new catalog law.
- **GNU behavior (measured, coreutils 9.7, `LC_ALL=C`).**
  - `f`, `fo`, `foo`, `foob`, `fooba` and `foobar` encode to `MY======`,
    `MZXQ====`, `MZXW6===`, `MZXW6YQ=`, `MZXW6YTB` and
    `MZXW6YTBOI======`. An empty file prints nothing. Non-empty output
    ends with LF.
  - Encoding wraps at 76 columns by default, across group boundaries: 100
    zero octets print lines of 76, 76 and 8. `-w 0` does not wrap. `-w 8`
    on `foobar` prints two lines of 8. `-w 2` on `foob` prints `MZ/XW/6Y/Q=`
    (`/` stands for LF).
  - All 256 octet values in order encode to lines of 76 x 5 then 36, and
    decode back.
  - Decoding ignores LF anywhere: `MZXW6YQ=` with a trailing LF, and
    `MZXW` + LF + `6YQ=`, decode to `foob`.
  - Invalid input (`MZXW6YR=` with nonzero fill bits, `mzxw6yq=`,
    `MZXW 6YQ=`, `MZ=W6YQ=`, `MZXW61Q=`) prints `base32: invalid input`
    and exits 1.
  - A missing file prints `base32: NAME: No such file or directory` and
    exits 1.
- **Divergences.** The README records each:
  - GNU writes the octets decoded before the first invalid input
    (`MZXW6YR=` prints `foob`, `MZXW 6YQ=` prints `fo`). The strict decoder
    accepts or refuses the whole input, so the tool prints nothing.
  - GNU accepts an unpadded final group (`MZXW6YQ` prints `foob`, exit 0)
    and padding in mid-stream (`MZXW6YQ=MZXW6YQ=`, with or without an LF
    between, prints `foobfoob`). The strict decoder accepts only what the
    encoder writes, so the tool prints `base32: invalid input` and exits 1.
  - `-i`, any other option, and `-` as a file exit 2 with usage, as in the
    base64 tool. GNU exits 1 for usage.
- **Seed.** SPEC-DATA-BINARY-BASE32 AC-2 (the RFC seed) is the Spec
  ring's and is not in this WP.

## Acceptance

- **AC-1.** The output is byte-equal to GNU `base32` on the same bytes for
  each encoding and wrapping vector above, encoded and decoded, including
  the empty file and the 256 octet values with default wrapping and with
  `-w 0`. Record the constants from GNU.
- **AC-2.** Exit codes follow the base64 tool: 2 for usage, 1 for an
  unreadable file (named) or invalid input, and 3 for a failed write.
  Each invalid input and each GNU-accepted divergence listed above exits 1
  and prints nothing to standard output.
- **AC-3.** Mutations, each red on a named row and green on restore:
  - wrap at 72;
  - drop the final LF;
  - pass decode input without removing LF.
- **AC-4.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row.
  CI is green.

## Stop conditions

- The tool needs a new catalog component or law, or a change to
  `Protocol.Encoding.Base32`.
- A 64 KiB file does not finish or runs out of memory, encoding or
  decoding. Record it as a GAP with its size and time.

Checks: 4 fired: `base32_encode` and `base32_decode` are public over
`List Octet` at `Base32.ken.md:42` and `:114`, and the three laws are
public theorems at `:197`, `:462` and `:499` on main `8638697c0`. 8 fired:
wrap at 72 changes the 100-octet and 256-octet rows; dropping the final
LF changes every non-empty encoding row; keeping LF refuses the `MZXW` +
LF row.
Nonzero fill (`MZXW6YR=`) is refused by both GNU and the strict decoder,
so it is a pinned row, not a divergence.
