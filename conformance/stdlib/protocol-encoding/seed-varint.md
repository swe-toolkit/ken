# Self-delimiting unsigned varints — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/73-protocol-encoding.md` §§1.1–1.4.
Frame: SPEC-ENCODING-VARINT-FRAMING AC-2.
Architect AC-0: `evt_7gzj0z4q19hg8`.

These are authored expectations, not executed by the conformance validator.
The fixture uses the structural `Octet` representation and public
`VarintResult` constructors. The trailing octet is part of the input but
must remain in the returned suffix after the first final octet.

The values are built independently from their octet encodings:
127 = 64 + 32 + 16 + 8 + 4 + 2 + 1; 128 = 64 + 64; and
300 = 256 + 32 + 8 + 4. `x00` is the final zero digit and `x7F` the
final 127 digit. `x80` has the continuation flag set and low digit zero;
followed by final `x01`, it represents 128. `xAC` has low digit 44 and
the continuation flag set; followed by `x02`, it represents
44 + 128 × 2 = 300.

## Accepted clients and controls

The accepted prefix includes open applications of both public round-trip
laws, all four encoded vectors, four decodes with the same trailing octet,
the true nullary outcomes, and the closed `decode_encode 300` application.

### stdlib/protocol-encoding/varint-vectors

- spec: §1.2 and §1.4.
- promise class: normative compatibility vector.
- given: 0, 127, 128, and 300, encoded as the listed octets; each
  decoder input appends the same `x01` suffix.
- expect: each public encoder returns its exact vector, and each decoder
  returns the corresponding value with the unchanged suffix.
- measured: `encode` and `decode` on the four structural inputs.
- claimed: the specified canonical spellings and suffix preservation
  for these values.
- gap: these finite vectors do not prove general canonicality or the
  `incomplete_prefix` law.
- why: the vectors cover zero, the largest one-octet value, the first
  two-octet value, and a nontrivial two-octet value.

### stdlib/protocol-encoding/varint-round-trip-laws

- spec: §1.3 laws 1 and 2.
- promise class: durable invariant.
- given: open applications of `decode_encode` and `encode_decode`, plus
  a closed `decode_encode` application at 300 with a nonempty suffix.
- expect: the public theorems apply at their stated types.
- measured: checked clients of both exported laws.
- claimed: value-and-suffix round trip and recovery of the canonical
  consumed spelling.
- gap: clients do not independently verify either theorem body.
- why: open applications retain the general binders; the closed one
  connects the public law to the concrete 300 vector.

### stdlib/protocol-encoding/varint-nullary-outcomes

- spec: §1.2, §1.3 and §1.4.
- promise class: durable invariant.
- given: `[x80, x00]` and `[x80]`.
- expect: the first is `VarintMalformed`; the second is
  `VarintIncomplete`.
- measured: public `decode` on a redundant high zero and an unfinished
  continuation.
- claimed: malformed and incomplete remain distinct result constructors.
- gap: these two inputs do not exhaust all malformed or incomplete
  inputs.
- why: the inputs differ by arrival of the final zero octet. `[x80]` is
  also a concrete strict prefix of the encoding `[x80, x01]` for 128.

### stdlib/protocol-encoding/varint-empty-input-is-incomplete

- spec: §1.2.
- promise class: durable invariant.
- given: `decode []`.
- expect: `VarintIncomplete`.
- measured: public `decode` on the empty input.
- claimed: exhaustion before a final octet is incomplete, including when
  no octet has arrived.
- gap: the finite input does not establish behavior for every exhausted
  continuation chain.
- why: it pins the empty-input case independently of the `[x80]` case,
  which reaches empty input only through a continuation.

### stdlib/protocol-encoding/varint-final-octet-preserves-malformed-suffix

- spec: §1.2.
- promise class: durable invariant.
- given: `decode [x00, x80, x00]`.
- expect: `VarintValue Zero [x80, x00]`.
- measured: public `decode` with a final first octet and a malformed tail.
- claimed: the tail is returned unchanged without decoding it.
- gap: the one malformed suffix does not establish all possible tails.
- why: decoding or validating the tail instead of returning it would
  change the result or remainder; `[x80, x00]` is itself malformed.

### stdlib/protocol-encoding/varint-malformed-tail-propagates

- spec: §1.2.
- promise class: durable invariant.
- given: `decode [x80, x80, x00]`.
- expect: `VarintMalformed`.
- measured: public `decode` when a continuation head has a malformed tail.
- claimed: malformed outcomes propagate unchanged through enclosing
  continuations.
- gap: the finite nesting does not exercise every continuation depth.
- why: the inner `[x80, x00]` is malformed; the outer continuation must
  propagate that result rather than replace it.

```ken
import Protocol.Encoding.Varint
  (Octet, MkOctet, VarintResult, VarintValue, VarintIncomplete,
   VarintMalformed, encode, decode, decode_encode, encode_decode)
import Data.Collections.Derived (list_append)
import Data.Numeric.Nat.Arithmetic (add)

theorem decode_encode_open (n : Nat) (rest : List Octet)
    : Equal VarintResult
        (decode (list_append Octet (encode n) rest))
        (VarintValue n rest) =
  decode_encode n rest

theorem encode_decode_open (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  encode_decode input n rest

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64
const n256 : Nat = add n128 n128
const n127 : Nat = add n64 (add n32 (add n16 (add n8 (add n4 (add n2 n1)))))
const n300 : Nat = add n256 (add n32 (add n8 n4))

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x02 : Octet = MkOctet False True False False False False False False
const x7f : Octet = MkOctet True True True True True True True False
const x80 : Octet = MkOctet False False False False False False False True
const xac : Octet = MkOctet False False True True False True False True
const trail : List Octet = Cons Octet x01 (Nil Octet)

theorem encode_zero
    : Equal (List Octet) (encode Zero) (Cons Octet x00 (Nil Octet)) = Refl

theorem encode_127
    : Equal (List Octet) (encode n127) (Cons Octet x7f (Nil Octet)) = Refl

theorem encode_128
    : Equal (List Octet) (encode n128) (Cons Octet x80 (Cons Octet x01 (Nil Octet))) = Refl

theorem encode_300
    : Equal (List Octet) (encode n300) (Cons Octet xac (Cons Octet x02 (Nil Octet))) = Refl

theorem decode_zero_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x00 trail))
        (VarintValue Zero trail) = Refl

theorem decode_127_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x7f trail))
        (VarintValue n127 trail) = Refl

theorem decode_128_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x80 (Cons Octet x01 trail)))
        (VarintValue n128 trail) = Refl

theorem decode_300_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet xac (Cons Octet x02 trail)))
        (VarintValue n300 trail) = Refl

theorem decode_nonminimal_as_malformed
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        VarintMalformed = Proved

theorem decode_continuation_prefix_as_incomplete
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintIncomplete = Proved

theorem decode_encode_300
    : Equal VarintResult
        (decode (list_append Octet (encode n300) trail))
        (VarintValue n300 trail) =
  decode_encode n300 trail
```

`encode` is checked against the four exact vectors in §1.4. Each decoder
control supplies the corresponding vector followed by `trail`; in
particular, the four result values are independently stated rather than
obtained by using `encode` as the expected output. The true nullary
controls `decode_nonminimal_as_malformed` and
`decode_continuation_prefix_as_incomplete` use the measured `Proved`
terminal. `Proved` is not the terminal for the non-nullary false value
claim. The closed round-trip application exercises the public law with
value 300 and a nonempty suffix.

### Non-minimal spelling claimed as zero

- spec: §1.2 and §1.4.
- promise class: normative compatibility vector.
- given: the accepted client and its true `VarintMalformed` result for
  `[x80, x00]`.
- expect: the accepted prefix passes; the final false non-nullary claim
  is refused at its `Refl`. Do not pin diagnostics.
- controls: accepted non-nullary value rows, including
  `decode_zero_with_trailing_octet`, use `Refl`. The same-input
  `VarintMalformed` result accepted by `Proved` is a separate
  constructor control, not the false claim's terminal control.
- why: `[x80, x00]` is the non-minimal spelling of zero, so it is
  malformed, not `VarintValue Zero []`.

Append only the false declaration below to a fresh, complete copy of the
accepted client above:

```ken
import Protocol.Encoding.Varint
  (Octet, MkOctet, VarintResult, VarintValue, VarintIncomplete,
   VarintMalformed, encode, decode, decode_encode, encode_decode)
import Data.Collections.Derived (list_append)
import Data.Numeric.Nat.Arithmetic (add)

theorem decode_encode_open (n : Nat) (rest : List Octet)
    : Equal VarintResult
        (decode (list_append Octet (encode n) rest))
        (VarintValue n rest) =
  decode_encode n rest

theorem encode_decode_open (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  encode_decode input n rest

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64
const n256 : Nat = add n128 n128
const n127 : Nat = add n64 (add n32 (add n16 (add n8 (add n4 (add n2 n1)))))
const n300 : Nat = add n256 (add n32 (add n8 n4))

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x02 : Octet = MkOctet False True False False False False False False
const x7f : Octet = MkOctet True True True True True True True False
const x80 : Octet = MkOctet False False False False False False False True
const xac : Octet = MkOctet False False True True False True False True
const trail : List Octet = Cons Octet x01 (Nil Octet)

theorem encode_zero
    : Equal (List Octet) (encode Zero) (Cons Octet x00 (Nil Octet)) = Refl

theorem encode_127
    : Equal (List Octet) (encode n127) (Cons Octet x7f (Nil Octet)) = Refl

theorem encode_128
    : Equal (List Octet) (encode n128) (Cons Octet x80 (Cons Octet x01 (Nil Octet))) = Refl

theorem encode_300
    : Equal (List Octet) (encode n300) (Cons Octet xac (Cons Octet x02 (Nil Octet))) = Refl

theorem decode_zero_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x00 trail))
        (VarintValue Zero trail) = Refl

theorem decode_127_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x7f trail))
        (VarintValue n127 trail) = Refl

theorem decode_128_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x80 (Cons Octet x01 trail)))
        (VarintValue n128 trail) = Refl

theorem decode_300_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet xac (Cons Octet x02 trail)))
        (VarintValue n300 trail) = Refl

theorem decode_nonminimal_as_malformed
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        VarintMalformed = Proved

theorem decode_continuation_prefix_as_incomplete
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintIncomplete = Proved

theorem decode_encode_300
    : Equal VarintResult
        (decode (list_append Octet (encode n300) trail))
        (VarintValue n300 trail) =
  decode_encode n300 trail

theorem refuse_nonminimal_as_zero
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        (VarintValue Zero (Nil Octet)) = Refl
```

### Incomplete input claimed as malformed

- spec: §1.2 and §1.4.
- promise class: durable invariant.
- given: the accepted client and its true `VarintIncomplete` result for
  `[x80]`.
- expect: the accepted prefix passes; the final false claim is refused
  in its own declaration. Do not pin a diagnostic class or text.
- controls: the true nullary result for the same input is accepted by
  `Proved`; this false claim uses the same terminal.
- why: `[x80]` ends with a continuation flag and no following octet, so
  decoding is incomplete rather than malformed.

Append only the false declaration below to a fresh, complete copy of the
accepted client above:

```ken
import Protocol.Encoding.Varint
  (Octet, MkOctet, VarintResult, VarintValue, VarintIncomplete,
   VarintMalformed, encode, decode, decode_encode, encode_decode)
import Data.Collections.Derived (list_append)
import Data.Numeric.Nat.Arithmetic (add)

theorem decode_encode_open (n : Nat) (rest : List Octet)
    : Equal VarintResult
        (decode (list_append Octet (encode n) rest))
        (VarintValue n rest) =
  decode_encode n rest

theorem encode_decode_open (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest) =
  encode_decode input n rest

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64
const n256 : Nat = add n128 n128
const n127 : Nat = add n64 (add n32 (add n16 (add n8 (add n4 (add n2 n1)))))
const n300 : Nat = add n256 (add n32 (add n8 n4))

const x00 : Octet = MkOctet False False False False False False False False
const x01 : Octet = MkOctet True False False False False False False False
const x02 : Octet = MkOctet False True False False False False False False
const x7f : Octet = MkOctet True True True True True True True False
const x80 : Octet = MkOctet False False False False False False False True
const xac : Octet = MkOctet False False True True False True False True
const trail : List Octet = Cons Octet x01 (Nil Octet)

theorem encode_zero
    : Equal (List Octet) (encode Zero) (Cons Octet x00 (Nil Octet)) = Refl

theorem encode_127
    : Equal (List Octet) (encode n127) (Cons Octet x7f (Nil Octet)) = Refl

theorem encode_128
    : Equal (List Octet) (encode n128) (Cons Octet x80 (Cons Octet x01 (Nil Octet))) = Refl

theorem encode_300
    : Equal (List Octet) (encode n300) (Cons Octet xac (Cons Octet x02 (Nil Octet))) = Refl

theorem decode_zero_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x00 trail))
        (VarintValue Zero trail) = Refl

theorem decode_127_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x7f trail))
        (VarintValue n127 trail) = Refl

theorem decode_128_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet x80 (Cons Octet x01 trail)))
        (VarintValue n128 trail) = Refl

theorem decode_300_with_trailing_octet
    : Equal VarintResult (decode (Cons Octet xac (Cons Octet x02 trail)))
        (VarintValue n300 trail) = Refl

theorem decode_nonminimal_as_malformed
    : Equal VarintResult
        (decode (Cons Octet x80 (Cons Octet x00 (Nil Octet))))
        VarintMalformed = Proved

theorem decode_continuation_prefix_as_incomplete
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintIncomplete = Proved

theorem decode_encode_300
    : Equal VarintResult
        (decode (list_append Octet (encode n300) trail))
        (VarintValue n300 trail) =
  decode_encode n300 trail

theorem refuse_incomplete_as_malformed
    : Equal VarintResult (decode (Cons Octet x80 (Nil Octet)))
        VarintMalformed = Proved
```

## Scope and evidence boundary

Both refusals are separated from each other: each code block repeats the
full accepted prefix and adds only its own false declaration. The
non-minimal false value claim uses `Refl`; accepted non-nullary value rows,
including `decode_zero_with_trailing_octet`, are its Refl controls. The
same-input `VarintMalformed`/`Proved` row is a separate constructor
control. The incomplete-as-malformed claim uses `Proved` and is paired
with the same-input `VarintIncomplete`/`Proved` control. The seed requires
refusal, not a particular diagnostic class, message, or span.

The accepted byte vectors and result values are expectations grounded in
§1.2 and §1.4. AC-0 measured the four encodings, the trailing-suffix
decodes for 0 and 300, the two nullary outcomes, and the closed
`decode_encode 300` application. The 127- and 128-with-suffix decoder
rows are authored from the §1.2 rule that a final octet returns its
uninterpreted tail. AC-0 measured both false claims but did not isolate
them on separate accepted prefixes; this seed specifies those separate
refusals, without turning the observed diagnostics into promises.

The universal `incomplete_prefix` proof is not tested here. The `[x80]`
row above is one behavior example for a strict prefix of the encoding of
128, not evidence for the universal law. Foundation's
`cat_protocol_encoding_varint` package test checked the law at child
`eddca1852` (4/4, trusted identity set unchanged). No executable
conformance runner is available to execute this seed. The
`Octet`/`UInt8`/`Bytes` bridge remains lawless and outside this seed.
Provenance is first-party Spec, the AC-2 frame, and Architect AC-0; no
external reference, `local/refs`, Yon, or copyleft material was consulted.
No tests, `ken check`, seed execution, assembled AC-T, official
conformance, CI, publication, or landing is claimed by this child.
