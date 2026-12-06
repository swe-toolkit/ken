# Protocol encoding: unsigned varints

> **Status: DRAFT v0 (SPEC-ENCODING-VARINT-FRAMING §1).** The catalog
> package checks all three completion laws, including `incomplete_prefix`.
> The exact trusted `GlobalId` set was unchanged across the Varint load
> (§1.4). Length-prefixed framing is a separate follow-on.

## 1. Unsigned varints

`Protocol.Encoding.Varint` is a pure package in the Protocol Section's
Encoding domain. Its catalog home is
`catalog/packages/Protocol/Encoding/Varint.ken.md`. It uses existing Core
proof vocabulary and Data types and operations; it adds no reverse
Protocol dependency. It works on `List Octet`, not a host byte stream.
The intended client is the `kv_service` record log, which will use this
codec for lengths through the next length-prefixed framing package.

### 1.1 Public types and operations

```ken
pub data Octet : Type where {
  MkOctet : (bit0 : Bool)
    → (bit1 : Bool)
    → (bit2 : Bool)
    → (bit3 : Bool)
    → (bit4 : Bool)
    → (bit5 : Bool)
    → (bit6 : Bool)
    → (bit7 : Bool)
    → Octet
}

export MkOctet

pub data VarintResult : Type where {
  VarintValue : (value : Nat) → (rest : List Octet) → VarintResult;
  VarintIncomplete : VarintResult;
  VarintMalformed : VarintResult
}

export VarintValue, VarintIncomplete, VarintMalformed

pub fn encode (n : Nat) : List Octet
pub fn decode (input : List Octet) : VarintResult
```

`Octet` has eight structural `Bool` fields. Bit 0 is least significant;
bits 0 through 6 represent a base-128 digit. Bit 7 is the continuation
flag: `True` means another digit follows, `False` marks the final octet.
Hex notation below denotes these bit patterns, not primitive `UInt8`
values. The result constructors are prefixed with `Varint` to avoid
collisions with other decoder and protocol results.

### 1.2 Encoding and decoding

`encode` writes the digits of a natural number least-significant first.
It emits a nonempty list, sets the continuation flag on every octet
except the last, and omits redundant high zero digits. Zero is one
final octet with all bits `False`. There is no maximum octet count:
`Nat` is unbounded. A fixed-width value range or input-length budget is
client policy, not a Varint rejection rule.

`decode` reads one varint at the head of its input. The cases below give
its result for every finite input. Let `d` denote the first octet's
low-seven-bit digit and `tail` the list after that octet.

- On empty input, return `VarintIncomplete`.
- If the first octet is final, return `VarintValue d tail`. Do not
  interpret `tail`: it is returned unchanged, even if it would not
  itself decode as a varint.
- If the first octet continues, consider `decode tail`. An incomplete
  or malformed result propagates unchanged. If it gives
  `VarintValue h rest` with `h = 0`, return `VarintMalformed`: the
  high digit group has a redundant zero. Otherwise return
  `VarintValue (d + 128 × h) rest`.

Thus exhaustion before a final octet is incomplete, including the empty
input. The only malformed case is a redundant high zero detected by the
continuation rule; once detected it propagates through any enclosing
continuations. Neither outcome is a value with a remainder. The numeric
equations describe the format; they do not require a division primitive
or an arithmetic proof about `UInt8`.

### 1.3 Completion laws

The package is complete only when all three public theorems below have
checked bodies in the catalog without adding to the exact trusted
identity set. `list_append` is the public operation from
`Data.Collections.Derived`. State the public declarations in order:
`Octet`, `VarintResult`, `encode`, `decode` and these laws, before the
private proof and codec machinery.

1. `decode_encode` gives a reader the value just written and the
   unchanged suffix, so reading a record length does not consume its
   payload or the next record.

```ken
pub theorem decode_encode
      (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode (list_append Octet (encode n) rest)) (VarintValue n rest)
```

2. `encode_decode` gives a reader the exact consumed spelling: when
   decoding succeeds, the input is the canonical encoding of the
   reported value followed by the reported suffix. This rules out a
   second accepted encoding of the length, not a different suffix.

```ken
pub theorem encode_decode
      (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal (List Octet) input (list_append Octet (encode n) rest)
```

3. `incomplete_prefix` lets a streaming record reader wait for more
   input when only a strict prefix of the canonical length has arrived.
   A nonempty `Cons Octet o post` suffix witnesses strictness, including
   when `pre` is empty. Taking the whole encoding is not in the premise.

```ken
pub theorem incomplete_prefix
      (n : Nat) (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (encode n)
      → Equal VarintResult (decode pre) VarintIncomplete
```

AC-0 predicted the proof of `incomplete_prefix`; Foundation checked it in
`Protocol.Encoding.Varint`. `octets_final_last` proves `final_last` for
`encode n`: no octet follows its first final octet. The split equality
transports that property to `pre` followed by the nonempty suffix. In the
proof of `prefix_incomplete`, a final octet inside `pre` is impossible, and
continuation octets propagate the incomplete result from empty input. The
Varint load left the exact trusted `GlobalId` set unchanged. This is a
claim about prefixes of `encode n`, not a guarantee about extending
arbitrary malformed inputs.

### 1.4 Examples and proof evidence

For each row, `decode` on the listed octets followed by `[0x01]` must
return `VarintValue` of the illustrated number and that same suffix.

| Value | `encode` result |
| --- | --- |
| 0 | `[0x00]` |
| 127 | `[0x7F]` |
| 128 | `[0x80, 0x01]` |
| 300 | `[0xAC, 0x02]` |

For 300, the first digit is 44 and the next is 2, giving
`44 + 128 × 2 = 300`. `[0x80, 0x00]` is malformed, not a second spelling
of zero; `[0x80]` is incomplete, not malformed. These two inputs differ
only by the arrival of the final zero octet. The one-octet canonical
zero spelling `[0x00]` is accepted.

Architect AC-0 (`evt_7gzj0z4q19hg8`) used a private canonical binary
carrier with a distinguished zero and positive forms that cannot
represent leading zero bits. Structural inverses relate this carrier to
`Nat`. The round trip follows by induction over octet chunking and
conversion back to `Nat`; for canonicality, induction on the input
reconstructs the spelling on a successful read. The decoded equality
then transports that result to the public value-and-suffix case. The
scratch package adds no `Axiom`, primitive, surface rule or Derived lemma.
The exact trusted `GlobalId` set remained unchanged (114 → 114) across
the load and after the client prefix on `93570cfe8`.

The four encoding rows and the 0 and 300 remainder probes checked in
D0. The true closed list and value cases used `Refl`; the true nullary
malformed and incomplete cases used `Proved`. In particular, `Proved`
accepted `VarintIncomplete` on `[0x80]` and refused `VarintMalformed` on
the same input. The non-minimal value claim and wrong 128 encoding also
refused; an incidental terminal limitation or diagnostic does not
establish refusal. D0 did not isolate each false case on its own fresh
accepted prefix and did not execute the authored seed or establish
assembled acceptance or CI.

Foundation QA's `cat_protocol_encoding_varint` run at child `eddca1852`
(`evt_680wbhzxvzs7x`) passed 4/4. The three Foundation paths are identical
in the assembled candidate. The test checks that all three laws are owned
by the package, Transparent and public, and that the exact trusted
`GlobalId` set is unchanged across the Varint load. Each refused twin runs
on its own fresh accepted prefix. The non-minimal value claim refuses
under `Refl`; the accepted `decode_zero_with_trailing_octet` control uses
`Refl` on a non-nullary `VarintValue` goal. This is package-test evidence,
not official conformance execution.

## 2. Deferred byte bridge and length-prefixed framing

The primitive interfaces `bytes_to_list` and `list_to_bytes` expose
`List UInt8`, not `List Octet` (see the
[primitive registry](../10-kernel/18a-primitive-registry.md)). Their
existing inverse facts say nothing about individual bits. No new trusted
`UInt8` or `Bytes` fact, bridge export, or bridge Completion law belongs
here. An adapter between `Octet` and `UInt8`, and hence `Bytes`, is
unproved glue deferred to the first actual byte-stream client. A
request to give it a law that requires a new trusted fact goes to the
operator, not into this package's proof inventory.

The next length-prefixed framing work package carries the `kv_service`
record-log witness forward. Its writer prefixes a payload with the
canonical encoding of its octet length; its reader decodes that length,
then separates the payload from any following input. The follow-on
must settle the framing operations' public signatures and its own
Completion laws. The carried obligations are:

4. `unframe_frame`: read the payload just framed and leave the suffix.
5. `frame_canonical`: a successful read identifies the exact canonical
   frame followed by the reported suffix.
6. `frame_incomplete_prefix`: a strict prefix of a canonical frame is
   incomplete, whether the split cuts the length or the payload.

These are not Varint exports or proved laws of this package. The framing
work does not inherit any claim of a proved bridge to host bytes.
