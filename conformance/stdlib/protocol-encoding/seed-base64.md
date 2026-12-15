# Base64 over octets — seed cases

Format: [conformance case format](../../README.md).
Spec: [protocol encoding §5][base64].

[base64]: ../../../spec/50-stdlib/73-protocol-encoding.md#5-base64-over-octets

These closed fixtures target `Protocol.Encoding.Base64`. The inputs and
expected outputs are written as structural ASCII octets independently of
both codec operations. They are not proofs of the Completion laws.

## stdlib/protocol-encoding/base64-canonical-vectors

- spec: §5.2, exact encoding and strict decoding.
- given: ASCII payloads `Man`, `Ma`, `M`, and the empty list, and the
  corresponding text `TWFu`, `TWE=`, `TQ==`, and the empty list.
- expect: `base64_encode` returns the exact listed text; `base64_decode`
  on that literal text returns `Some` of the exact payload. Empty text
  gives `Some` of the empty list, not `None`.
- why: these rows cover a full group, both legal final padding forms,
  and no group. Decoding fixed text rather than the encoder's output
  prevents two agreeing but incorrect operations from passing by round trip.

## stdlib/protocol-encoding/base64-refuses-nonzero-fill

- spec: §5.2 and §5.3, strict refusal and `base64_encode_decode`.
- given: `TWF=` instead of `TWE=`. The third sextet changes from
  `000100` to `000101`; the high four bits stay fixed and one of the
  two required zero fill bits becomes one.
- expect: `base64_decode` returns `None`. The assertion for this refusal
  must check; this is rejection of input data, not of the Ken client.
- why: a decoder that masks instead of checking those bits would return
  `Some Ma` and still pass all the canonical vectors. Re-encoding `Ma`
  gives `TWE=`, not `TWF=`, so that decoder violates `base64_encode_decode`.
  Round trips on canonical outputs and encoder length do not expose it.

Check the shared block as one input. Each observation compares the full
output to its fixture, including the `Some`/`None` distinction.

```ken
import Protocol.Encoding.Base64 (base64_encode, base64_decode)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq)

import Core.Logic.Compare (list_eq)

const x4d : Octet = MkOctet True False True True False False True False

const x61 : Octet = MkOctet True False False False False True True False

const x6e : Octet = MkOctet False True True True False True True False

const x54 : Octet = MkOctet False False True False True False True False

const x57 : Octet = MkOctet True True True False True False True False

const x46 : Octet = MkOctet False True True False False False True False

const x75 : Octet = MkOctet True False True False True True True False

const x45 : Octet = MkOctet True False True False False False True False

const x51 : Octet = MkOctet True False False False True False True False

const x3d : Octet = MkOctet True False True True True True False False

const empty : List Octet = Nil Octet

const m : List Octet = Cons Octet x4d empty

const ma : List Octet = Cons Octet x4d (Cons Octet x61 empty)

const man : List Octet = Cons Octet x4d (Cons Octet x61 (Cons Octet x6e empty))

const twfu : List Octet =
  Cons Octet x54 (Cons Octet x57 (Cons Octet x46 (Cons Octet x75 empty)))

const twe_pad : List Octet =
  Cons Octet x54 (Cons Octet x57 (Cons Octet x45 (Cons Octet x3d empty)))

const tq_pad_pad : List Octet =
  Cons Octet x54 (Cons Octet x51 (Cons Octet x3d (Cons Octet x3d empty)))

const twf_pad : List Octet =
  Cons Octet x54 (Cons Octet x57 (Cons Octet x46 (Cons Octet x3d empty)))

fn decoded_is (answer : Option (List Octet)) (expected : List Octet) : Bool =
  match answer {
    None ↦ False;
    Some xs ↦ list_eq Octet octet_eq xs expected
  }

fn refused (answer : Option (List Octet)) : Bool =
  match answer {
    None ↦ True;
    Some xs ↦ False
  }

theorem encode_man : Equal Bool (list_eq Octet octet_eq (base64_encode man) twfu) True = Proved

theorem encode_ma : Equal Bool (list_eq Octet octet_eq (base64_encode ma) twe_pad) True = Proved

theorem encode_m : Equal Bool (list_eq Octet octet_eq (base64_encode m) tq_pad_pad) True =
  Proved

theorem encode_empty : Equal Bool (list_eq Octet octet_eq (base64_encode empty) empty) True =
  Proved

theorem decode_man : Equal Bool (decoded_is (base64_decode twfu) man) True = Proved

theorem decode_ma : Equal Bool (decoded_is (base64_decode twe_pad) ma) True = Proved

theorem decode_m : Equal Bool (decoded_is (base64_decode tq_pad_pad) m) True = Proved

theorem decode_empty : Equal Bool (decoded_is (base64_decode empty) empty) True = Proved

theorem reject_nonzero_fill : Equal Bool (refused (base64_decode twf_pad)) True = Proved
```
