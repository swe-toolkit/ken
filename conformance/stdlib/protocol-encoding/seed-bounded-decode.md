# Capped Varint decoding and Frame unframing — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §§1.5–1.6 and 2.4–2.5.
Frame: SPEC-ENCODING-BOUNDED-DECODE AC-2.
Spec child: `de1a2b87326514a9871a4c1daa4ae8285d7c3e78`.
Architect AC-0: `evt_nfwk09g3t5zd`.

These are authored expectations, not executed by the conformance
validator. The structured Markdown corpus has no executable runner.
`xNN` denotes the structural `Octet` bit pattern, not a host `UInt8`;
`++` means list concatenation. `c0`, `c127`, `c128`, and `c129` are
`Nat` values 0, 127, 128, and 129. `p128` is the 128-octet list
`[x80, x81, ..., xFE, xFF]`, with each listed octet appearing once in
ascending order.

The fixed large input is
`big = [x80, x80, x80, x80, x80, x80, x80, x80, x80, x01]`.
Its first nine digits are zero with continuation set; its final digit is
one. It is the canonical ten-octet encoding of `128^9 = 2^63`.

## Capped Varint evaluation

### stdlib/protocol-encoding/bounded-decode-rejected-length-budget (oracle)

- spec: §1.5.
- promise class: transition sentinel.
- given: In a separate interpreter process, evaluate
  `decode_within c128 big`. Force its result by matching the returned
  `VarintBounded` and printing `within` or `over cap`. The process has a
  fixed 10-second wall-clock deadline, including module loading.
- expect: It prints `over cap` and exits normally before the deadline.
  This means the observed result is `VarintOverCap`, with no value or
  remainder. A timeout or resource exhaustion on this capped call fails.
- measured: none by this seed. Architect AC-0 reported this evaluation
  printed `over cap` in 5.9 seconds in its scratch environment.
- claimed: this capped call returns the specified over-cap outcome for
  this input within the fixed harness budget.
- gap: the observation does not identify the internal algorithm or prove
  the work bound. Ten seconds is a fixed harness limit, not a portable
  machine-time, stack, or allocation guarantee. Re-measure this sentinel
  if the interpreter, `Nat` representation, or harness changes; retain
  the value-level cases independently. Its blast radius is this exact
  timed input and the uncapped control below.
- why: `2^63` is greater than the inclusive cap 128, and the capped
  path returns `VarintOverCap` before constructing the admitted value.

### stdlib/protocol-encoding/uncapped-decode-comparison-budget-control (oracle)

- spec: §1.5.
- promise class: transition sentinel.
- given: In a separate interpreter process with the same 10-second
  deadline, evaluate `decode big`, match `VarintValue n rest`, evaluate
  `leq_nat n c128`, and print the label selected by that `Bool`. The
  comparison must be forced to produce an observable label; inspecting
  only the `VarintValue` constructor does not count.
- expect: It produces no result by the deadline. Timeout or resource
  exhaustion is the permitted observation; an unrelated error or any
  printed label by the deadline fails. If the comparison completes, its
  label is `over cap`.
- measured: none by this seed. Architect AC-0 reported the uncapped
  evaluation had produced no result at 37 seconds before native-stack
  exhaustion. That scratch observation grounds this expectation but is
  not execution of this seed.
- claimed: the uncapped decode-and-compare route does not serve as the
  bounded evaluation for this large value.
- gap: this control is specific to the fixed interpreter harness and
  deadline. Retire or re-baseline it if an implementation or harness
  change makes the uncapped twin complete within 10 seconds; that does
  not weaken the capped result cases.
- controls: the preceding case uses the same input and cap and must
  print `over cap` within the same deadline.
- why: a kernel equality that observes only a constructor head can
  avoid forcing the unary value and would not distinguish the routes.
  The explicit `leq_nat` result is the observation that forces the
  uncapped comparison.

The two timed cases vary only the operation under test. The input, cap,
interpreter, output observation, and wall-clock budget are held fixed.
The budget is the 10-second harness limit selected in Architect AC-0,
not a claim about all machines or all future implementations.

## Varint cap boundaries

### stdlib/protocol-encoding/decode-within-at-cap-preserves-remainder

- spec: §1.5.
- promise class: normative compatibility vector.
- given: `decode_within c128 [x80, x01, x2A]`; the first two octets
  encode 128 and `[x2A]` is the suffix.
- expect: `VarintWithin (VarintValue 128 [x2A])`.
- measured: none; no executable conformance runner exists.
- claimed: the inclusive cap admits a value equal to the cap and
  preserves the exact remainder.
- gap: this vector does not establish agreement for every admitted
  value or suffix.
- why: the input is the canonical two-octet encoding of 128 followed by
  an independent octet.

### stdlib/protocol-encoding/decode-within-zero-cap

- spec: §1.5.
- promise class: durable invariant.
- given: `decode_within c0 [x00, x2A]` and the controlled twin
  `decode_within c0 [x01]`.
- expect: the first returns `VarintWithin (VarintValue 0 [x2A])`; the
  second returns `VarintOverCap`.
- measured: none; no executable conformance runner exists.
- claimed: a zero cap admits a canonical zero and refuses a positive
  canonical value.
- gap: these inputs do not exhaust all zero-cap spellings.
- why: only the final digit changes from zero to one; the suffix control
  also distinguishes the value from the unconsumed input.

### stdlib/protocol-encoding/decode-within-validates-before-over-cap

- spec: §1.5.
- promise class: durable invariant.
- given: with cap `c0`, evaluate `decode_within c0` on `[]`, `[x80,
  x00]`, `[xFF]`, and `[xFF, x80, x00]`.
- expect: respectively `VarintWithin VarintIncomplete`,
  `VarintWithin VarintMalformed`, `VarintWithin VarintIncomplete`, and
  `VarintWithin VarintMalformed`.
- measured: none; no executable conformance runner exists.
- claimed: incomplete or noncanonical input is not converted to
  `VarintOverCap`, even when a consumed digit already exceeds the cap.
- gap: these are concrete controls, not an exhaustive proof for every
  unfinished or malformed prefix.
- why: `[xFF]` has a low digit greater than zero but no final octet;
  `[xFF, x80, x00]` has a redundant final zero after an over-cap
  partial value. The correct outcomes remain incomplete and malformed.

## Capped Frame boundaries

### stdlib/protocol-encoding/unframe-within-128-octet-payload

- spec: §§2.1 and 2.4.
- promise class: normative compatibility vector.
- given: `wire = [x80, x01] ++ p128 ++ [x42]`. The two-octet prefix
  declares a payload length of 128. Evaluate the same wire with caps
  `c127`, `c128`, and `c129`.
- expect: at `c127`, `FrameOverCap`; at `c128` and `c129`,
  `FrameWithin (FrameValue p128 [x42])`.
- measured: none by this seed. Architect AC-0 reported the `c128`
  evaluation with the 128-octet payload accepted.
- claimed: the cap is inclusive and applies to declared payload length,
  not total input length; admitted splitting preserves payload and
  suffix octets exactly.
- gap: this vector does not establish every possible payload split or
  remainder.
- why: the 128 payload octets include continuation-bit patterns and the
  total wire is longer than the cap. The cap alone changes across the
  three observations.

### stdlib/protocol-encoding/unframe-over-cap-precedes-short-payload

- spec: §2.4.
- promise class: durable invariant.
- given: the same input `[x80, x01]`, which declares 128 octets and has
  no payload. Evaluate it with caps `c128` and `c127`.
- expect: `c128` returns `FrameWithin FrameIncomplete`; `c127` returns
  `FrameOverCap`.
- measured: none; no executable conformance runner exists.
- claimed: an over-cap declaration takes precedence over an absent
  payload; an admitted declaration still reports a short payload as
  incomplete.
- gap: this pair does not test every short-payload length.
- why: input is held fixed while only the cap crosses the declared
  length. The `FrameOverCap` observation cannot be explained by a
  successful or complete payload split.

### stdlib/protocol-encoding/unframe-within-zero-cap-preserves-suffix

- spec: §§2.1 and 2.4.
- promise class: durable invariant.
- given: `unframe_within c0 [x00, x2A]`.
- expect: `FrameWithin (FrameValue [] [x2A])`.
- measured: none; no executable conformance runner exists.
- claimed: an admitted zero-length payload consumes no payload octets
  and leaves the suffix unchanged.
- gap: this vector does not establish behavior for all zero-length
  remainders.
- why: the prefix encodes zero and the following octet is outside the
  payload.

### stdlib/protocol-encoding/unframe-within-preserves-length-errors

- spec: §§1.5 and 2.4.
- promise class: durable invariant.
- given: with cap `c128`, evaluate `unframe_within` on `[]` and
  `[x80, x00]`.
- expect: respectively `FrameWithin FrameIncomplete` and
  `FrameWithin FrameMalformed`.
- measured: none; no executable conformance runner exists.
- claimed: bounded unframing preserves the Varint incomplete and
  malformed outcomes through the `FrameWithin` wrapper.
- gap: these examples do not exhaust all incomplete or malformed
  lengths.
- why: the two inputs are the existing empty and non-minimal Varint
  boundaries; neither is an over-cap canonical length.

## Coverage and evidence boundary

The cases cover the ten-octet `2^63` cap discriminator and its forced
uncapped evaluation control, inclusive and zero Varint caps, preservation
of admitted remainders, incomplete and malformed Varint outcomes,
128-octet Frame payloads at and below the cap, over-cap precedence over
a missing payload, and the zero-length Frame case. They do not prove
the general completion laws, the algorithmic work bound, or a portable
time or allocation guarantee. The timed cases are transition sentinels
for the stated harness and must be revisited if that implementation or
environment changes.

Architect AC-0 separately reported package-check and interpreter
observations in `evt_nfwk09g3t5zd`. Those are not execution of this seed.
No tests, `ken check`, seed execution, catalog acceptance, assembled
candidate, CI, publication, or landing is claimed by this child. Only
first-party Spec and AC-0 behavior informed these expectations; no
external implementation or reference was consulted.
