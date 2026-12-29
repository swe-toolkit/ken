# HTTP/1.1 message framing — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/75-http1-message-framing.md` §§1.1–1.6.
Frame: SPEC-PROTOCOL-HTTP1-MESSAGE-FRAMING AC-2.
Spec child: `44593aeb991e1709c9e4134eb70d385485ef93da`.

These are oracle expectations derived from the exact Spec child and the
AC-2 frame. They are not executed: the structured Markdown corpus has no
executable runner. No external references were consulted; no source from
the reference shelf was used.

Quoted wire strings denote their literal ASCII octets; `\r\n` denotes
CRLF. A quoted string in a `Field`, `Request`, or `Response` denotes its
ASCII-octet list. Hex entries denote individual octets. Request results
name the public constructors from §1.1.

## Request completion laws and controls

### stdlib/protocol-http1/request-round-trip-preserves-record-and-suffix

- spec: §1.3, §1.5 law 1.
- promise class: durable invariant.
- given: any request `r` with `request_ok r`, any suffix `rest`, and
  body allowance `bb` satisfying
  `Equal Bool (leq_nat (length Octet body) bb) True`, where
  `r = MkRequest m t fs body`. The head allowance is
  `add s (length Octet (render_head r))` for any `s : Nat`.
  The input is the rendered request followed by `rest`.
- expect: `ReadRequest (MkRequest m t fs body) rest`.
- claimed: parsing preserves the request and consumes exactly one
  message, leaving arbitrary following input unchanged.
- gap: this law does not cover malformed input or insufficient budgets.
- why: the contract is a value-and-suffix round trip, not merely a
  successful parse.

### stdlib/protocol-http1/get-empty-field-no-body

- spec: §1.2, §1.3, §1.5 law 1.
- promise class: durable invariant.
- given: `r = MkRequest "GET" "/empty" [MkField "X-Tag" ""] []`.
  The input is `render_request r`, exactly
  `GET /empty HTTP/1.1\r\nX-Tag: \r\n\r\n` (32 head octets).
  Read it with `MkAllowance 32 0`.
- expect: `ReadRequest r []`.
- claimed: an empty field value survives the request round trip; with no
  `Content-Length`, the body is empty. The head is accepted when its last
  octet uses the final head allowance.
- gap: this concrete request does not establish the general round-trip law.
- why: the value is empty after trimming the field line's optional
  whitespace; the rendered space after `:` remains part of the wire form.

### stdlib/protocol-http1/put-five-octets-preserves-pipeline

- spec: §1.2, §1.3, §1.5 law 1.
- promise class: durable invariant.
- given: `r = MkRequest "PUT" "/store" fields body`, with
  `fields = [MkField "content-length" "5", MkField "Content-Length" "05"]`
  and `body = [0x00, 0x0d, 0x0a, 0x80, 0xff]`.
  Its rendered head is
  `PUT /store HTTP/1.1\r\ncontent-length: 5\r\nContent-Length: 05\r\n\r\n`
  (62 octets). Append its five body octets and then
  `GET /next HTTP/1.1\r\n\r\n` (22 octets). Read with
  `MkAllowance 62 5`.
- expect: `ReadRequest r` with the exact second-request wire as `rest`.
  Reading that `rest` with `MkAllowance 22 0` returns
  `ReadRequest (MkRequest "GET" "/next" [] []) []`.
- claimed: ASCII-case-insensitive whole-name matching accepts equal
  repeated decimal lengths, including leading zeroes; field order and
  spelling remain unchanged. The five body octets are opaque, and the
  reader leaves the pipelined request untouched.
- gap: this pair does not exercise every accepted decimal spelling or
  every body length.
- why: the body includes NUL, CRLF, and high octets; parsing it as head
  syntax or consuming bytes from the next request changes the result.

### stdlib/protocol-http1/strict-prefix-is-incomplete

- spec: §1.3, §1.5 law 2.
- promise class: durable invariant.
- given: any request `r = MkRequest m t fs body` with
  `request_ok r`, and `bb` satisfying
  `Equal Bool (leq_nat (length Octet body) bb) True`. A strict split
  has nonempty suffix `Cons Octet o post` and equal sides
  `list_append Octet pre (Cons Octet o post)` and
  `render_request r`. Read `pre` with head allowance
  `length Octet (render_head r)` and body allowance `bb`.
- expect: `ReadIncomplete` for every such strict prefix, whether the
  cut is in the head or body.
- claimed: adequate budgets do not turn a canonical strict prefix into
  a refusal.
- gap: no case here asserts behavior for malformed input or an exhausted
  budget; those are separate cases below.
- why: the nonempty suffix in the split witnesses that `pre` is strict.

## Refusal and incomplete boundaries

### stdlib/protocol-http1/body-truncation-is-incomplete

- spec: §1.3, §1.5 laws 2 and 3.
- promise class: durable invariant.
- given: the complete 62-octet `PUT` head from the accepted pipeline
  case, followed by only `[0x00, 0x0d, 0x0a]`. Use
  `MkAllowance 62 5`.
- expect: `ReadIncomplete`, not `ReadRefused`.
- false twin: a claim that this same input is `ReadRefused` is rejected;
  no refusal reason or diagnostic text is promised.
- controls: the accepted pipeline case supplies the same head, allowance,
  and all five body octets. The strict-prefix case covers the general
  incomplete rule.
- why: the declared five-octet body fits the body allowance; only three
  octets have arrived, so the body is short rather than over budget.

### stdlib/protocol-http1/head-budget-exhaustion-refuses

- spec: §1.3, §1.5 law 3.
- promise class: durable invariant.
- given: `GET / HTTP/1.1\r\n` (16 octets), with no following input.
  Read with `MkAllowance 16 0` and then `MkAllowance 17 0`; only the
  head allowance changes. The blank CRLF is still needed.
- expect: allowance 16 gives `ReadRefused RefusedHeadTooLarge`; allowance
  17 gives `ReadIncomplete`.
- false twin: claiming `ReadIncomplete` at allowance 16 is rejected.
- why: with zero head allowance remaining, the reader refuses before
  checking that input is exhausted. With one octet left, exhaustion is
  incomplete while the head remains possible.

### stdlib/protocol-http1/body-over-allowance-refuses-before-input

- spec: §1.3, §1.5 law 3, §1.6.
- promise class: durable invariant.
- given: the complete 62-octet accepted `PUT` head, with no body bytes.
  Read once with body allowance 4 and once with body allowance 5; keep
  the input and head allowance 62 unchanged.
- expect: body allowance 4 gives `ReadRefused RefusedBodyTooLarge`;
  body allowance 5 gives `ReadIncomplete`.
- why: the five-octet declared length is compared to the body allowance
  before body availability is inspected.

### stdlib/protocol-http1/oversize-length-refuses-before-deadline

- spec: §1.3 and §1.6.
- promise class: durable invariant.
- given: `GET / HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n\r\n`
  with `MkAllowance 64 1024` and no body bytes. The head is 56 octets;
  the field line is 38 octets.
- future observation: after setup, run the `read_request` evaluation in
  an isolated child with a fixed 30-second deadline. The deadline is a
  harness limit, not a Spec timing guarantee. Timeout, signal death, or
  memory exhaustion is failure, not a returned result.
- expect: normal return before the deadline with
  `ReadRefused RefusedBodyTooLarge`.
- claimed: the reader handles this valid oversized declaration without
  unbounded decimal construction; the Spec caps its accumulator at
  `Suc 1024`.
- gap: this finite oracle does not observe every intermediate `Nat` or
  establish the cap for all heads and body allowances; no runner has
  executed it.
- why: an uncapped Peano fold would attempt to construct 10^20 - 1
  successors, which cannot complete within the deadline. An eventual
  body-too-large result is insufficient.

### stdlib/protocol-http1/nondigit-after-saturation-is-malformed

- spec: §1.2–§1.3 and §1.6.
- promise class: durable invariant.
- given: the same request and allowances as the oversize case, with one
  trailing `x` added to the decimal field value before CRLF.
- expect: `ReadRefused RefusedMalformed`, not
  `ReadRefused RefusedBodyTooLarge`.
- controls: the valid all-nine declaration returns
  `ReadRefused RefusedBodyTooLarge` before the deadline.
- why: saturation does not end syntax validation; every remaining value
  octet must still be checked as a decimal digit.

### stdlib/protocol-http1/equal-oversize-duplicate-refuses-by-allowance

- spec: §1.2–§1.3 and §1.6.
- promise class: durable invariant.
- given: the ASCII octets
  `GET / HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n`
  followed by `content-length: 99999999999999999999\r\n\r\n`, with
  `MkAllowance 128 1024` and no body bytes.
- expect: `ReadRefused RefusedBodyTooLarge`, not
  `ReadRefused RefusedMalformed`.
- control: the otherwise identical unequal-oversize case changes only
  the final digit of the second declaration from `9` to `8` and returns
  `ReadRefused RefusedMalformed`.
- why: the declarations agree after normalization, so the reader reaches
  the body-allowance check even though their common value exceeds `1024`.

### stdlib/protocol-http1/oversize-duplicate-remains-malformed

- spec: §1.2–§1.3 and §1.6.
- promise class: durable invariant.
- given: the ASCII octets
  `GET / HTTP/1.1\r\nContent-Length: 99999999999999999999\r\n`
  followed by `content-length: 99999999999999999998\r\n\r\n`, with
  `MkAllowance 128 1024` and no body bytes.
- expect: `ReadRefused RefusedMalformed`, not
  `ReadRefused RefusedBodyTooLarge`.
- controls: the otherwise identical equal-oversize case changes only
  the final digit of the second declaration from `8` to `9` and returns
  `ReadRefused RefusedBodyTooLarge`. The accepted PUT has equal repeated
  lengths; the valid oversized single declaration above is refused as
  body-too-large.
- why: both declarations exceed the allowance, but their normalized
  digit sequences differ. Equal capped values do not make them agree.

### stdlib/protocol-http1/content-length-case-folding-detects-conflict

- spec: §1.2 and §1.3.
- promise class: durable invariant.
- given: the accepted `PUT` head, changing only the second field value
  from `05` to `4`, with no body input and `MkAllowance 62 5`.
- expect: `ReadRefused RefusedMalformed`.
- controls: the accepted `PUT` with `5` and `05` is the same-name,
  different-case equal-number control.
- why: the two whole field names match after ASCII case folding, and
  their numeric declarations disagree. Treating either spelling as an
  unrelated extension field would miss the conflict.

### stdlib/protocol-http1/transfer-encoding-even-empty-is-malformed

- spec: §1.2 and §1.3.
- promise class: durable invariant.
- given: `GET / HTTP/1.1\r\nContent-Length: 0\r\nTransfer-Encoding: \r\n\r\n`
  with `MkAllowance 64 0`.
- expect: `ReadRefused RefusedMalformed`.
- why: any case-insensitive `transfer-encoding` name is invalid here,
  even with an empty value or an otherwise usable length declaration.

### stdlib/protocol-http1/non-tchar-field-name-is-malformed

- spec: §1.2 and §1.3.
- promise class: durable invariant.
- given: the accepted `GET` with its field name changed from `X-Tag` to
  `X(Tag`; keep the rest of the line and request unchanged and use
  `MkAllowance 32 0`.
- expect: `ReadRefused RefusedMalformed`.
- controls: `X-Tag` in the accepted `GET` is the one-character boundary
  control.
- why: `(` is not in the specified `tchar` alphabet; the name is not a
  token.

## Response length

### stdlib/protocol-http1/response-length-comes-from-rendered-wire

- spec: §1.4 and §1.5 law 4.
- promise class: normative compatibility vector.
- given: `r = MkResponse 200 "OK" fields "abcdefghijkl"`, with
  `fields = [MkField "content-length" "3", MkField "X-Trace" "keep"]`
  and evidence of `response_ok r`.
- expect: `render_response r` is exactly
  `HTTP/1.1 200 OK\r\nX-Trace: keep\r\nContent-Length: 12\r\n\r\nabcdefghijkl`.
  `declared_response_length` of those serialized octets is
  `LengthIs 12`.
- false twin: claiming the serialized response has `LengthIs 3` is
  rejected. Do not inspect the source `Response` record as the observer.
- claimed: the supplied length is removed and replaced by one canonical
  decimal length for the actual twelve body octets; the wire observer
  reads the rendered head.
- gap: this vector does not cover every status, field order, or malformed
  serialized response.

### stdlib/protocol-http1/json-status-reply-uses-shared-field

- spec: §1.1 and §1.4.
- promise class: normative compatibility vector.
- given: a client of `Protocol.Http1.Message` calls
  `status_reply StatusOk json_fields json_fields_ok "{}"`.
- status: RED-UNTIL(json_fields/json_fields_ok + status_reply); the exports are
  not on `main`, so this input cannot reach the producer there. Remove the
  status when the exports land.
- expect: the exact bytes are
  `HTTP/1.1 200 \r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}`.
- claimed: the public field and proof pass through `status_reply` and produce
  the specified JSON content type on the wire.
- why: this pins the named field/proof pair through the shared reply helper,
  including the rendered bytes rather than only its type-level availability.

### stdlib/protocol-http1/observer-rejects-unsupported-204

- spec: §1.4.
- promise class: durable invariant.
- given: `HTTP/1.1 204 No Content\r\n\r\n`.
- expect: `declared_response_length` returns `LengthBad`.
- why: 204 is excluded from the observer's supported status set.

### stdlib/protocol-http1/observer-accepts-empty-reason

- spec: §1.4.
- promise class: durable invariant.
- given: `HTTP/1.1 200 \r\n\r\n`, with an empty reason after the
  required status-line SP and no fields.
- expect: `declared_response_length` returns `LengthNone`.
- controls: the 204 case has the same complete-head shape but an
  unsupported status.
- why: a supported status with an empty reason is a complete head without
  a length declaration.

### stdlib/protocol-http1/observer-rejects-high-octet-reason

- spec: §1.4.
- promise class: durable invariant.
- given: `HTTP/1.1 200 ` followed by `[0x80]` and `\r\n\r\n`.
- expect: `declared_response_length` returns `LengthBad`.
- controls: the empty-reason case accepts the same status with no
  high-octet reason content.
- why: the observer's reason alphabet excludes high octets.

## Coverage boundary

This seed covers AC-2's required message examples and selected declarations
and boundaries from §§1.1–1.6, including the shared JSON status-reply
field/proof, saturated request lengths, and observer status and reason
boundaries. It does not claim complete coverage of every field-value rule,
malformed `Content-Length` spelling, request-line refusal, all response
statuses, or every `declared_response_length` refusal branch. Those remain
oracle coverage gaps. No seed or catalog test execution is claimed.
