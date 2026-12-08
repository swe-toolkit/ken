# Reflected IEEE CRC-32 — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §3.
Frame: `SPEC-DATA-BINARY-CRC32` AC-2.
Spec child: `9b2d309b78d50d020a011c86e18876e890aa0416`.

These are authored interpreter-evaluation expectations, not executed
cases. The corpus has no executable runner. Octet vectors use literals
such as `0x31`; standalone `0x...` values denote unsigned integers.
Each `RunGood` row means evaluate the named expression in the interpreter
and observe its result through `crc32_value` or `crc32_octets`; it is not
a kernel `Refl` goal. A failure, refusal, or timeout is not a successful
result.

The standard and one-bit-change CRC values were derived independently
from the stated reflected recurrence, using both a word-based recurrence
and the specified Boolean-register step. No Ken CRC implementation or
external reference implementation was consulted.

## Empty input and standard check value

### stdlib/protocol-encoding/crc32-empty-input

- spec: §3.1 and §3.3.
- promise class: normative compatibility vector.
- given: separate RunGood evaluations of `crc32_value (crc32 [])` and
  `crc32_octets (crc32 [])`.
- expect: the returned integer is `0` and the returned octets are
  `[0x00, 0x00, 0x00, 0x00]`, denoting `0x00000000` in both views.
- measured: the one-shot public operation, numeric conversion, and
  four-octet storage conversion on empty input.
- claimed: initialization and final complement produce the empty-input
  check value; stored octets are little-endian.
- gap: this case does not establish the separate initial register value.
- why: complementing the all-ones initial register without input gives
  zero; four stored bytes make the output form observable.

### stdlib/protocol-encoding/crc32-ascii-standard-check

- spec: §3.1 and §3.3.
- promise class: normative compatibility vector.
- given: the nine ASCII octets of `"123456789"`,
  `[0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39]`;
  separate RunGood evaluations of `crc32_value (crc32 input)` and
  `crc32_octets (crc32 input)`.
- expect: the returned integer is `3421780262` (`0xCBF43926`);
  returned octets are `[0x26, 0x39, 0xF4, 0xCB]`, its specified
  little-endian storage.
- measured: the public one-shot operation and both public result views.
- claimed: the reflected IEEE CRC-32 check value and storage order match
  the standard vector stated in §3.1.
- gap: one standard vector does not establish the bit step for all input.
- why: the expected number and octets are fixed independently of the
  `Crc32` result, so shared conversion errors cannot redefine the vector.

## A single input-bit change

### stdlib/protocol-encoding/crc32-detects-one-bit-change

- spec: §3.1 and §3.3.
- promise class: normative compatibility vector.
- given: inputs
  `a = [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39]` and
  `b = [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0xB9]`;
  separate RunGood evaluations of `crc32_value (crc32 a)` and
  `crc32_value (crc32 b)`.
- expect: the returned integers are `0xCBF43926` and `0x264CBA06`;
  the CRCs differ.
- controls: `a` is the standard vector above. Both lists have nine
  octets and differ only in bit 7 of the final octet (`0x39 → 0xB9`).
- measured: the public one-shot result on a same-length one-bit pair.
- claimed: changing one input bit changes this pair's checksum; the
  high bit of an octet is included in the reflected bit feed.
- gap: this pair is one witness, not a universal collision-freedom claim.
- why: a CRC that ignores this octet bit or returns a constant fails the
  pair; the known-answer control also fixes the unmodified result.

## Two-chunk computation

### stdlib/protocol-encoding/crc32-two-chunk-agrees-with-one-shot

- spec: §3.1–3.2.
- promise class: durable invariant.
- given: `xs = [0x31, 0x32, 0x33, 0x34]` and
  `ys = [0x35, 0x36, 0x37, 0x38, 0x39]`; `input = xs ++ ys`.
  Let `one = crc32 input` and
  `chunked = crc32_final (crc32_update (crc32_update crc32_init xs) ys)`.
  Separate RunGood evaluations observe `crc32_value one`,
  `crc32_octets one`, `crc32_value chunked`, and
  `crc32_octets chunked`.
- expect: both returned integers are `3421780262` (`0xCBF43926`);
  both octet results are `[0x26, 0x39, 0xF4, 0xCB]`.
- false twins: finalizing between chunks produces `0xF22931C4`; restarting
  from `crc32_init` for `ys` produces `0x131DA070`. Both differ from the
  specified result and are not the streaming continuation.
- measured: public interpreter evaluation of the one-shot and resumed
  register paths across a nonempty split.
- claimed: chunking after `xs` and finalizing once agrees with the
  one-shot checksum, including the stored form.
- gap: this split does not establish the general `crc32_update_append`
  law for every register and pair of lists.
- why: the one-shot result is an independent known-answer control; the
  chunked expression uses the public unfinalized update interface and a
  different path across the split.

## Coverage and evidence boundary

The seed covers the empty check, the standard `123456789` check and
little-endian storage, a same-length one-bit-change pair, and one
nonempty two-chunk versus one-shot computation. These are RunGood
interpreter expectations, not theorem clients. The seed does not prove
`crc32_update_append`, measure `trusted_base()`, or claim catalog
acceptance, a seed run, package tests, CI, publication, or landing.
`Data.Binary.Checksum` and its `tree_mirror` behavior remain outside this
CRC-32 seed and unchanged.

Clean-room record: first-party Spec, Architect AC-0 results, and
first-principles CRC recurrence only. No external reference contact.
