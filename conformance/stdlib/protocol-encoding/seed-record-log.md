# Checksummed record log — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §4.
Frame: `SPEC-PROTOCOL-RECORD-LOG` AC-2.
Spec child: `3b867dd26dab103cb88786473a70a97314a98041`.
Spec parent/base: `d11f18aa9bdbb25de307a76e336ea2306b4af2d5`.

These are authored interpreter-evaluation expectations, not executed
cases. The structured corpus has no executable runner. Each `RunGood`
expression denotes a separate interpreter evaluation, not a kernel `Refl`
theorem; failure, refusal, or timeout is not a successful result. No seed
execution, catalog acceptance, package test, CI result, publication, or
landing is claimed.

Within an `Octet` vector, `0xNN` denotes that structural octet; standalone
CRC values are unsigned integers. No host `UInt8` adapter is in scope.

## Shared record vectors

Let `p1 = []`, `p2 = [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
0x38, 0x39]`, and `p3 = [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37,
0x38, 0xB9]`. `p2` is ASCII `123456789`. `p3` changes only bit 7
of its last octet (`0x39` to `0xB9`). The §3 CRC-32 values are
`0xCBF43926` for `p2` and `0x264CBA06` for `p3`; their stored
little-endian octets are `[0x26, 0x39, 0xF4, 0xCB]` and
`[0x06, 0xBA, 0x4C, 0x26]`, respectively. The empty payload's CRC is
zero.

Using §4's record layout and §2's frame, define these expected wires:

- `r1 = [0x04, 0x00, 0x00, 0x00, 0x00]`.
- `r2 = [0x0D, 0x26, 0x39, 0xF4, 0xCB] ++ p2`.
- `r3 = [0x0D, 0x06, 0xBA, 0x4C, 0x26] ++ p3`.
- `wire = r1 ++ r2 ++ r3`.
- `first_two = r1 ++ r2`.

The `0x04` and `0x0D` prefixes are the framed body lengths: four
checksum octets for `p1`, and four checksum octets plus nine payload
octets for `p2` or `p3`. Thus `length first_two = 19` and
`length wire = 33`.

## Three-record round trip and exact layout

### stdlib/protocol-encoding/record-log-three-record-round-trip

- spec: §§4.1, 4.2 and 4.4.
- promise class: normative compatibility vector.
- given: separate `RunGood` evaluations of `encode_record p1`,
  `encode_record p2`, `encode_record p3`, `encode_log [p1, p2, p3]`,
  `append_record (encode_log [p1, p2]) p3`, and
  `recover (encode_log [p1, p2, p3])`.
- expect: the three `encode_record` results are `r1`, `r2` and `r3`;
  both log-writing expressions return `wire`; recovery returns
  `Recovered [p1, p2, p3] 33`.
- measured: none; these are authored expected results, not executed.
- claimed: the three records retain order and payload; each stored
  checksum precedes its payload; `valid` includes all 33 octets.
- gap: this vector does not establish the encoding of every payload or
  every possible record count.
- why: exact independently fixed bytes check the writer and avoid relying
  only on agreement between the writer and recovery reader.

## Every strict cut of the last record

### stdlib/protocol-encoding/record-log-torn-tail-cuts

- spec: §§4.2–4.4, including `recover_torn_tail`.
- promise class: durable invariant.
- given: for each `cut` below, a separate `RunGood` evaluation of
  `recover (first_two ++ prefix)`, where `prefix` is the stated strict
  prefix of `r3` and `cut` is its octet count.

| Cut | Strict prefix of `r3` |
|---:|---|
| 0 | `[]` |
| 1 | `[0x0D]` |
| 2 | `[0x0D,0x06]` |
| 3 | `[0x0D,0x06,0xBA]` |
| 4 | `[0x0D,0x06,0xBA,0x4C]` |
| 5 | `[0x0D,0x06,0xBA,0x4C,0x26]` |
| 6 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31]` |
| 7 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32]` |
| 8 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33]` |
| 9 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33,0x34]` |
| 10 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33,0x34,0x35]` |
| 11 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33,0x34,0x35,0x36]` |
| 12 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33,0x34,0x35,0x36,0x37]` |
| 13 | `[0x0D,0x06,0xBA,0x4C,0x26,0x31,0x32,0x33,0x34,0x35,0x36,0x37,0x38]` |

- expect: every evaluation returns `Recovered [p1, p2] 19`.
- measured: none; all 14 rows are authored expectations, not executed.
- claimed: recovery keeps the first two records and reports the same
  valid offset at every strict cut of the third record.
- gap: this finite vector does not replace the generic torn-tail law.
- why: the table enumerates every prefix length from zero through 13
  of the 14-octet `r3`; cut zero is the record-start empty prefix.

## One changed payload bit in record two

### stdlib/protocol-encoding/record-log-bit-flip-stops-at-second-record

- spec: §§3.1, 3.3, 4.2 and 4.4.
- promise class: normative compatibility vector.
- given: `r2_bad = [0x0D, 0x26, 0x39, 0xF4, 0xCB] ++
  [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0xB9]`.
  This changes only the last payload octet of `r2`; its frame length
  and stored checksum remain unchanged. The changed payload's checksum
  is `0x264CBA06`, distinct from stored `0xCBF43926`. Evaluate
  `recover (r1 ++ r2_bad ++ r3)` with `RunGood`.
- expect: `Recovered [p1] 5`; record two is rejected and the intact
  third record is not scanned or returned.
- false twin: a self-comparing checksum reader would instead accept the
  changed second record and the complete third, returning
  `Recovered [p1, p3, p3] 33`.
- measured: none; this is a concrete authored expectation, not executed.
- claimed: this one-bit change in record two ends recovery at the end
  of record one.
- gap: this pair is not a universal checksum-detection theorem.
- why: only one payload bit changes, while the checksum and a complete
  valid third record remain fixed; the self-comparison result differs.

## Empty log

### stdlib/protocol-encoding/record-log-empty-input

- spec: §§4.1, 4.2 and 4.4.
- promise class: durable invariant.
- given: separate `RunGood` evaluations of `encode_log []` and
  `recover []`.
- expect: `[]` and `Recovered [] 0`, respectively.
- measured: none; these are authored expectations, not executed.
- claimed: the empty record list encodes to an empty log, which recovers
  no records at valid offset zero.
- gap: this case does not cover an incomplete first record.
- why: no record octets have been accepted.

## Append preserves the supplied prefix

### stdlib/protocol-encoding/record-log-append-does-not-validate

- spec: §4.1.
- promise class: durable invariant.
- given: `append_record [0x80] p1` with `RunGood`; `[0x80]` is an
  incomplete length prefix, and `p1` is empty.
- expect: `[0x80] ++ r1`, or
  `[0x80, 0x04, 0x00, 0x00, 0x00, 0x00]`.
- measured: none; this is an authored expectation, not executed.
- claimed: `append_record` appends the encoded payload without validating
  or truncating the supplied log bytes.
- gap: one incomplete-prefix example does not classify every input log.
- why: validation or truncation would change the exact output. A writer
  must still truncate to `recover`'s `valid` offset before appending, as
  §4.2 specifies.

## Recovery stops at malformed and short bodies

### stdlib/protocol-encoding/record-log-malformed-frame-stops

- spec: §§1.2, 2.1 and 4.2.
- promise class: durable invariant.
- given: `recover ([0x80, 0x00] ++ r1)` with `RunGood`;
  `[0x80, 0x00]` is a non-minimal length prefix and `r1` is a
  complete following record.
- expect: `Recovered [] 0`; recovery does not scan past the malformed
  first frame to accept `r1`.
- measured: none; this is an authored expectation, not executed.
- claimed: a malformed frame stops recovery at the start of the log.
- gap: this case does not cover every malformed length spelling.
- why: the following complete record distinguishes stop-at-first-error
  from searching for a later frame.

### stdlib/protocol-encoding/record-log-short-checksum-body-stops

- spec: §4.2.
- promise class: durable invariant.
- given: `recover ([0x03, 0x00, 0x00, 0x00] ++ r1)` with `RunGood`;
  the first frame has a three-octet body, followed by complete `r1`.
- expect: `Recovered [] 0`; the short body is rejected and `r1` is not
  scanned as a replacement for missing checksum octets.
- measured: none; this is an authored expectation, not executed.
- claimed: a body shorter than four checksum octets stops recovery.
- gap: this case does not cover every short body or later-record shape.
- why: the frame boundary is explicit, so the first body is short even
  though a complete record follows in the unread suffix.

## Coverage and evidence boundary

The seed pins the exact three-record layout and round trip, all 14
strict prefixes of the final record, one concrete changed-payload-bit
rejection in record two, empty-log encoding and recovery, append without
validation, and stops on a malformed frame or short checksum body.
Expected CRC values were recomputed from §3.1's reflected recurrence;
stored octets and record lengths follow §§2 and 4. The seed does not
execute the generic proof laws, establish general checksum detection,
classify every malformed record, test host I/O, measure `trusted_base()`,
or claim an executable runner, package tests, CI, publication, or landing.

Clean-room record: first-party Spec §4, the Architect AC-0 ruling, and
first-party CRC-32 vectors plus the §3.1 recurrence. No external
reference contact.
