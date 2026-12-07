# Length-prefixed frames — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §§2.1–2.3.
Frame: SPEC-ENCODING-LENGTH-FRAMING AC-2.
Spec child: `c28d27531aa467b86d554c1fd0030cb4cea28a4a`.
Spec base: `fb895a0c794e19c7aabc393c0585a7f8f343e304`.

These are authored oracle expectations, not executed: the structured
Markdown corpus has no executable runner. No external references were
consulted; no source from the reference shelf was used. `xNN` denotes one
structural `Octet` bit pattern, not a host `UInt8`. Concatenation below
means list concatenation.

## Accepted vectors

### stdlib/protocol-encoding/frame-empty-round-trip-preserves-rest

- spec: §2.1 and §2.2 law 4.
- promise class: normative compatibility vector.
- given: payload `[]` and suffix `[x01]`. The expected writer output is
  `[x00]`; the decoder input is `[x00,x01]`.
- expect: `frame [] = [x00]`; `unframe [x00,x01]` returns
  `FrameValue [] [x01]`.
- measured: none; no executable conformance runner exists.
- claimed: the empty payload still has its zero length prefix, and the
  following octet remains in the suffix.
- gap: this vector does not establish behavior for nonempty payloads.
- why: length zero consumes no payload octets after its prefix.

### stdlib/protocol-encoding/frame-one-octet-round-trip-preserves-rest

- spec: §2.1 and §2.2 law 4.
- promise class: normative compatibility vector.
- given: payload `[xFF]` and suffix `[x01]`. The expected writer output
  is `[x01,xFF]`; the decoder input is `[x01,xFF,x01]`.
- expect: `frame [xFF] = [x01,xFF]`; `unframe [x01,xFF,x01]`
  returns `FrameValue [xFF] [x01]`.
- measured: none; no executable conformance runner exists.
- claimed: one payload octet is preserved even when its continuation
  bit is set; the trailing octet remains unchanged.
- gap: this vector does not establish behavior for every one-octet value.
- why: only the length is decoded; payload and remainder are opaque.

### stdlib/protocol-encoding/frame-128-octets-round-trip-preserves-rest

- spec: §2.1 and §2.2 law 4.
- promise class: normative compatibility vector.
- given: `p128` is the 128-octet list `x80` through `xFF` in ascending
  order, inclusive, each value appearing once. The suffix is `[x01]`.
  The expected writer wire is `[x80,x01]` followed by `p128`; the decoder
  input is that wire followed by `[x01]`.
- expect: `frame p128` has the stated wire; `unframe` of the decoder
  input returns `FrameValue p128 [x01]`.
- measured: none; no executable conformance runner exists.
- claimed: the canonical two-octet length for 128 is consumed, all 128
  payload octets are returned unchanged, and the suffix is preserved.
- gap: this single payload does not establish behavior for all lengths or
  payload contents.
- why: the payload begins with `x80` and consists of continuation-bit
  octets; none is part of the length or interpreted as another frame.

## Incomplete and malformed boundaries

### stdlib/protocol-encoding/frame-empty-input-is-incomplete

- spec: §2.1.
- promise class: durable invariant.
- given: `unframe []`.
- expect: `FrameIncomplete`.
- measured: none; no executable conformance runner exists.
- false twin: a claim that this same input returns `FrameMalformed` is
  rejected.
- why: Varint returns `VarintIncomplete` on empty input, and Frame maps
  that result to `FrameIncomplete`.

### stdlib/protocol-encoding/frame-two-octet-length-cut-is-incomplete

- spec: §2.1 and §2.2 law 6.
- promise class: durable invariant.
- given: `frame p128` begins with the two-octet length `[x80,x01]`.
  Give `unframe` only the strict prefix `[x80]`, cutting within that
  length.
- expect: `FrameIncomplete`.
- measured: none; no executable conformance runner exists.
- controls: the 128-octet accepted vector uses the complete two-octet
  length.
- why: the first length octet marks a continuation, so Varint reports
  incomplete and Frame propagates that result. The omitted `[x01]`
  witnesses the strict cut required by law 6.

### stdlib/protocol-encoding/frame-payload-cut-is-incomplete

- spec: §2.1 and §2.2 law 6.
- promise class: durable invariant.
- given: `frame p128` begins `[x80,x01,x80]`: its complete two-octet
  length and first payload octet. Give `unframe` only that prefix.
- expect: `FrameIncomplete`.
- measured: none; no executable conformance runner exists.
- false twin: a claim that this same input returns `FrameMalformed` is
  rejected.
- controls: the accepted 128-octet vector supplies all payload octets
  and preserves a trailing `[x01]`.
- why: the valid length declares 128 payload octets, but only one has
  arrived. A short payload is incomplete, not a malformed length.

### stdlib/protocol-encoding/frame-non-minimal-length-is-malformed

- spec: §1.2 and §2.1.
- promise class: durable invariant.
- given: `unframe [x80,x00]`, the non-minimal varint spelling of zero.
- expect: `FrameMalformed`.
- measured: none; no executable conformance runner exists.
- false twin: a claim that this input is the successful frame
  `FrameValue [] []` is rejected.
- why: Varint marks the redundant high zero group malformed, and Frame
  propagates that result rather than accepting another spelling or
  reinterpreting the input as payload.

## Coverage boundary

This seed covers three concrete law-4 frame/read-back vectors, empty
input, a strict cut within a two-octet length, a payload cut, and one
non-minimal length.
It does not establish law 5's general canonicality implication, law 6 for
every strict prefix, all malformed length spellings, or the host `Bytes`
to structural `Octet` adapter. No catalog acceptance, official
conformance execution, or CI result is claimed.
