# Base32 over octets — seed cases

Format: [conformance case format](../../README.md).
Spec: [protocol encoding §6][base32].

[base32]: ../../../spec/50-stdlib/73-protocol-encoding.md#6-base32-over-octets

These closed fixtures target `Protocol.Encoding.Base32`. Input and
expected text lists are constructed from structural ASCII `Octet` values,
independently of both codec operations. They are authored expectations,
not proofs of the Completion laws or reports of execution.

## stdlib/protocol-encoding/base32-rfc4648-vectors

- spec: §6.2 and §6.4.
- promise class: normative compatibility vector.
- given: The seven payloads and corresponding Base32 spellings below.
- expect: `base32_encode` returns each exact text list, and
  `base32_decode` of each fixed text returns `Some` of its exact payload.
  Empty text decodes to `Some` of the empty list.
- why: Fixed text and payload fixtures prevent two mutually consistent
  but incorrect codec operations from passing by round trip.

| Payload | Base32 text |
| --- | --- |
| empty | empty |
| `f` | `MY======` |
| `fo` | `MZXQ====` |
| `foo` | `MZXW6===` |
| `foob` | `MZXW6YQ=` |
| `fooba` | `MZXW6YTB` |
| `foobar` | `MZXW6YTBOI======` |

## stdlib/protocol-encoding/base32-refuses-nonzero-q7-fill

- spec: §6.2 and §6.4; Architect AC-0 ruling `evt_5t1259smcm7k`.
- promise class: normative compatibility vector.
- given: The valid control `MZXW6YQ=` and twin `MZXW6YR=`.
- expect: The control decodes to `foob`; the twin decodes to `None`.
- why: The last symbol changes from Q (`10000`) to R (`10001`), setting
  a bit in q7's required zero fill. A decoder that masks fill bits would
  incorrectly return `Some foob`.

## stdlib/protocol-encoding/base32-refuses-nonzero-q4-fill

- spec: §6.2 and §6.4; Architect AC-0 ruling `evt_5t1259smcm7k`.
- promise class: normative compatibility vector.
- given: The valid control `MZXQ====` and twin `MZXW====`.
- expect: The control decodes to `fo`; the twin decodes to `None`.
- why: In q4, Q (`10000`) has four zero fill bits, while W (`10110`)
  changes those bits. A decoder that masks fill bits would return
  `Some fo` for the twin.

## stdlib/protocol-encoding/base32-refuses-pad-at-position-seven

- spec: §6.2; Architect AC-0 ruling `evt_5t1259smcm7k`.
- promise class: normative compatibility vector.
- given: The valid control `MZXW6YQ=` and twin `MZXW6Y==`.
- expect: The control decodes to `foob`; the twin decodes to `None`.
- why: The twin's first pad is at position 7, outside the permitted
  positions 3, 5, 6, and 8. The other two refusal cases do not exercise
  this shape-tree boundary.

```ken
import Protocol.Encoding.Base32 (base32_encode, base32_decode)

import Protocol.Encoding.Varint (Octet, MkOctet, octet_eq)

import Core.Logic.Compare (list_eq)

const x66 : Octet = MkOctet False True True False False True True False
const x6f : Octet = MkOctet True True True True False True True False
const x62 : Octet = MkOctet False True False False False True True False
const x61 : Octet = MkOctet True False False False False True True False
const x72 : Octet = MkOctet False True False False True True True False

const x4d : Octet = MkOctet True False True True False False True False
const x59 : Octet = MkOctet True False False True True False True False
const x5a : Octet = MkOctet False True False True True False True False
const x58 : Octet = MkOctet False False False True True False True False
const x57 : Octet = MkOctet True True True False True False True False
const x36 : Octet = MkOctet False True True False True True False False
const x51 : Octet = MkOctet True False False False True False True False
const x3d : Octet = MkOctet True False True True True True False False
const x54 : Octet = MkOctet False False True False True False True False
const x42 : Octet = MkOctet False True False False False False True False
const x4f : Octet = MkOctet True True True True False False True False
const x49 : Octet = MkOctet True False False True False False True False
const x52 : Octet = MkOctet False True False False True False True False

const empty : List Octet = Nil Octet

const pads_1 : List Octet = Cons Octet x3d empty
const pads_3 : List Octet = Cons Octet x3d (Cons Octet x3d (Cons Octet x3d empty))
const pads_4 : List Octet = Cons Octet x3d (Cons Octet x3d (Cons Octet x3d (Cons Octet x3d empty)))
const pads_6 : List Octet =
  Cons Octet x3d
    (Cons Octet x3d
      (Cons Octet x3d
        (Cons Octet x3d
          (Cons Octet x3d
            (Cons Octet x3d empty)))))

const payload_f : List Octet = Cons Octet x66 empty
const payload_fo : List Octet =
  Cons Octet x66 (Cons Octet x6f empty)
const payload_foo : List Octet =
  Cons Octet x66 (Cons Octet x6f (Cons Octet x6f empty))
const payload_foob : List Octet =
  Cons Octet x66
    (Cons Octet x6f
      (Cons Octet x6f (Cons Octet x62 empty)))
const payload_fooba : List Octet =
  Cons Octet x66
    (Cons Octet x6f
      (Cons Octet x6f
        (Cons Octet x62 (Cons Octet x61 empty))))
const payload_foobar : List Octet =
  Cons Octet x66
    (Cons Octet x6f
      (Cons Octet x6f
        (Cons Octet x62
          (Cons Octet x61 (Cons Octet x72 empty)))))

const text_f : List Octet = Cons Octet x4d (Cons Octet x59 pads_6)
const text_fo : List Octet =
  Cons Octet x4d
    (Cons Octet x5a (Cons Octet x58 (Cons Octet x51 pads_4)))
const text_foo : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58 (Cons Octet x57 (Cons Octet x36 pads_3))))
const text_foob : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58
        (Cons Octet x57
          (Cons Octet x36
            (Cons Octet x59 (Cons Octet x51 pads_1))))))
const text_fooba : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58
        (Cons Octet x57
          (Cons Octet x36
            (Cons Octet x59
              (Cons Octet x54 (Cons Octet x42 empty)))))))
const text_foobar : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58
        (Cons Octet x57
          (Cons Octet x36
            (Cons Octet x59
              (Cons Octet x54
                (Cons Octet x42
                  (Cons Octet x4f (Cons Octet x49 pads_6)))))))))

const text_nonzero_q7 : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58
        (Cons Octet x57
          (Cons Octet x36
            (Cons Octet x59 (Cons Octet x52 pads_1))))))
const text_nonzero_q4 : List Octet =
  Cons Octet x4d (Cons Octet x5a (Cons Octet x58 (Cons Octet x57 pads_4)))
const text_pad_at_7 : List Octet =
  Cons Octet x4d
    (Cons Octet x5a
      (Cons Octet x58
        (Cons Octet x57
          (Cons Octet x36
            (Cons Octet x59 (Cons Octet x3d pads_1))))))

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

theorem encode_empty
    : Equal Bool (list_eq Octet octet_eq (base32_encode empty) empty) True = Proved

theorem encode_f
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_f) text_f) True = Proved

theorem encode_fo
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_fo) text_fo) True = Proved

theorem encode_foo
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_foo) text_foo) True = Proved

theorem encode_foob
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_foob) text_foob) True = Proved

theorem encode_fooba
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_fooba) text_fooba) True = Proved

theorem encode_foobar
    : Equal Bool (list_eq Octet octet_eq (base32_encode payload_foobar) text_foobar) True = Proved

theorem decode_empty
    : Equal Bool (decoded_is (base32_decode empty) empty) True = Proved

theorem decode_f
    : Equal Bool (decoded_is (base32_decode text_f) payload_f) True = Proved

theorem decode_fo
    : Equal Bool (decoded_is (base32_decode text_fo) payload_fo) True = Proved

theorem decode_foo
    : Equal Bool (decoded_is (base32_decode text_foo) payload_foo) True = Proved

theorem decode_foob
    : Equal Bool (decoded_is (base32_decode text_foob) payload_foob) True = Proved

theorem decode_fooba
    : Equal Bool (decoded_is (base32_decode text_fooba) payload_fooba) True = Proved

theorem decode_foobar
    : Equal Bool (decoded_is (base32_decode text_foobar) payload_foobar) True = Proved

theorem refuse_nonzero_q7_fill
    : Equal Bool (refused (base32_decode text_nonzero_q7)) True = Proved

theorem refuse_nonzero_q4_fill
    : Equal Bool (refused (base32_decode text_nonzero_q4)) True = Proved

theorem refuse_first_pad_at_7
    : Equal Bool (refused (base32_decode text_pad_at_7)) True = Proved
```

The seven vector rows evaluate both public operations independently:
fixed ASCII text is decoded against literal payload lists, while the
encoder is compared with separately constructed text lists. The refusal
pairs compare each invalid spelling with its valid control above. An
implementation that rejects all text fails the positive decode vectors;
one that accepts every shape or masks fill fails its specific `None` row.

## Provenance and execution boundary

Expected vectors are grounded in §73.6, the first-party AC-2 frame, and
the Architect's settled strictness ruling. The cited RFC 4648 material
is a standard-vector reference, not implementation source. No GNU run,
external source, `local/refs`, or Yon contact was made for this seed.
The octet fixtures are authored expectations, not a seed execution,
Ken evaluation, official conformance run, CI, publication, or landing.
