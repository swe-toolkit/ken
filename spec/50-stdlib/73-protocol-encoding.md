# Protocol encoding: unsigned varints and frames

> The existing uncapped Varint and Frame packages are in the catalog.
> This chapter also specifies their capped operations (§§1.5–1.6 and
> §§2.4–2.5). The capped operations and laws checked in Architect AC-0
> scratch; their catalog delivery and conformance are separate.

## 1. Unsigned varints

`Protocol.Encoding.Varint` is a pure package in the Protocol Section's
Encoding domain. Its catalog home is
`catalog/packages/Protocol/Encoding/Varint.ken.md`. It uses existing Core
proof vocabulary and Data types and operations; it adds no reverse
Protocol dependency. It works on `List Octet`, not a host byte stream.
The intended client is the `kv_service` record log, which will use this
codec for lengths through the separate framing package in §2.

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
client policy, not a rejection rule for `decode`. The separate
`decode_within` caps the decoded value (§1.5), not the input list length.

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

The uncapped contract requires all three public theorems below to have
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

### 1.5 Capped decoding

```ken
pub data VarintBounded : Type where {
  VarintWithin : (result : VarintResult) → VarintBounded;
  VarintOverCap : VarintBounded
}

export VarintWithin, VarintOverCap

pub fn decode_within (cap : Nat) (input : List Octet) : VarintBounded
```

`decode_within` reads one length at the head of `input` using the same
syntax and canonicality as `decode`. The caller supplies an inclusive
cap as a plain `Nat`. This does not change `VarintResult` or an existing
operation or law.

- Exhaustion before a final octet gives `VarintWithin VarintIncomplete`.
- A redundant high zero group gives `VarintWithin VarintMalformed`.
- A canonical length `n` at most `cap` gives
  `VarintWithin (VarintValue n rest)`, with the original remainder
  unchanged. A cap of zero admits only a canonical zero length.
- A canonical length greater than `cap` gives `VarintOverCap`, with no
  value or remainder. It is not malformed. Neither an unfinished nor
  a noncanonical length can give this refusal, even if the digits read
  so far would exceed the cap.

These cases describe agreement with `decode`, not a recipe to call it.
Validate the prefix in compact binary form and compare with `cap`
**before** constructing the unary result. Convert the declared length
only on the admitted branch. A bounded comparison can advance through
at most `cap` successors of the caller's `Nat` while decrementing the
binary value, with aggregate decrement work bounded by the number of
steps plus the bit length. Reading the prefix takes work proportional
to the octets inspected; the bit length is bounded by that prefix. The
admitted conversion builds at most `cap` successor cells in the result.
Thus the structural work depends on the input and cap, not on the unary
size of a rejected length. This is an algorithmic argument, not a checked
complexity theorem or a machine-time, stack or allocation guarantee. The
cost of obtaining the input list and building the cap is outside the read.

The completion laws below constrain results, not evaluation cost. The
conformance discriminator is an interpreter evaluation: the capped
call must report `VarintOverCap` within the stated budget, while an
uncapped control that decodes the same input and compares the resulting
`Nat` with the same cap produces no result by that deadline. Timeout or
resource exhaustion of the control counts as no result; an unrelated
error does not. A kernel equality that inspects only a constructor head
can skip forcing the `Nat` and does not measure this property.

### 1.6 Completion laws for capped decoding

The cap addition requires these three public laws with checked catalog
bodies and no change to the exact `trusted_base()` identity set.
`leq_nat` is the existing order test from `Core.Classes.LawfulClasses`,
also re-exported by `Data.Numeric.Nat.Order`. In the law premises,
`decode` identifies the length and remainder mathematically; clients
need not run `decode` to call the capped operation.

`decode_within_agrees` lets a record reader apply the uncapped format's
meaning to an admitted length without changing the remainder.

```ken
pub theorem decode_within_agrees
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) True
      → Equal VarintBounded
          (decode_within cap input) (VarintWithin (VarintValue n rest))
```

`decode_within_refuses` lets the reader report an oversized canonical
length without treating it as damage or a torn length.

```ken
pub theorem decode_within_refuses
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintResult (decode input) (VarintValue n rest)
      → Equal Bool (leq_nat n cap) False
      → Equal VarintBounded (decode_within cap input) VarintOverCap
```

`decode_within_fits` lets Frame rely on the cap for every returned
length without re-decoding the input.

```ken
pub theorem decode_within_fits
      (cap : Nat) (input : List Octet) (n : Nat) (rest : List Octet)
    : Equal VarintBounded
        (decode_within cap input) (VarintWithin (VarintValue n rest))
      → Equal Bool (leq_nat n cap) True
```

## 2. Length-prefixed frames and the host-byte boundary

`Protocol.Encoding.Frame` is a separate package at
`catalog/packages/Protocol/Encoding/Frame.ken.md`. The `kv_service` record
log uses it to split one record from following input and distinguish a
torn tail from a malformed length. Frame uses Varint's structural
`Octet`, operations and laws without changing that package's exports.

### 2.1 Public types and operations

```ken
pub data FrameResult : Type where {
  FrameValue : (payload : List Octet) → (rest : List Octet) → FrameResult;
  FrameIncomplete : FrameResult;
  FrameMalformed : FrameResult
}

export FrameValue, FrameIncomplete, FrameMalformed

pub fn frame (payload : List Octet) : List Octet
pub fn unframe (input : List Octet) : FrameResult
```

`frame payload` is `list_append Octet (encode (length Octet payload))
payload`: the canonical Varint length followed by the payload unchanged.
The length counts octets, not characters or records. The empty payload
still has a length prefix: the one-octet encoding of zero.

`unframe` decodes one length at the head. Its entire outcome mapping is:

- `VarintIncomplete` becomes `FrameIncomplete`, including empty input.
- `VarintMalformed` becomes `FrameMalformed`. The reader does not try to
  resynchronize or reinterpret the input as a payload.
- `VarintValue n mid` requests exactly the first `n` octets of `mid`. If
  fewer are present, return `FrameIncomplete`. Otherwise return
  `FrameValue payload rest` with exactly those octets in `payload` and
  every later octet unchanged in `rest`. For `n = 0`, `payload` is empty
  and `rest` is all of `mid`. Neither the payload nor the remainder is
  interpreted. Only a malformed length can produce `FrameMalformed`.

### 2.2 Completion laws

All three laws require checked public bodies in Frame without changing
its providers' exact trusted identity set. `length` and `list_append`
are the existing operations from `Data.Collections.List` and
`Data.Collections.Derived`, respectively. The numbering continues §1;
these are Frame laws, not additional Varint laws.

4. `unframe_frame` lets a log reader recover the record just written
   without consuming any of the next record.

```ken
pub theorem unframe_frame
      (payload : List Octet) (rest : List Octet)
    : Equal FrameResult
        (unframe (list_append Octet (frame payload) rest))
        (FrameValue payload rest)
```

5. `frame_canonical` identifies the exact consumed spelling on a
   successful read, so a log reader can reconstruct its input from the
   returned record and suffix.

```ken
pub theorem frame_canonical
      (input : List Octet) (payload : List Octet) (rest : List Octet)
    : Equal FrameResult (unframe input) (FrameValue payload rest)
      → Equal (List Octet) input (list_append Octet (frame payload) rest)
```

6. `frame_incomplete_prefix` lets the reader wait on a torn record
   rather than report a malformed length. The nonempty suffix witnesses
   strictness. The cut may be before the first length octet, within the
   length, at its end when the payload is nonempty, or inside the payload.
   This is not a law about extending arbitrary malformed input.

```ken
pub theorem frame_incomplete_prefix
      (payload : List Octet) (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet) (list_append Octet pre (Cons Octet o post)) (frame payload)
      → Equal FrameResult (unframe pre) FrameIncomplete
```

For law 4, reassociate with the public `list_append::assoc`, use
`decode_encode`, and induct on the payload to show that taking that
many octets recovers it without taking any of the suffix. For law 5, a
successful split of `mid` gives `mid = payload ++ rest` and
`n = length Octet payload`;
`encode_decode` then recovers the original input. For law 6, a strict cut
before the length ends uses Varint's `incomplete_prefix`. A cut at or
beyond the end of the length uses `decode_encode` to expose a strict
payload prefix, which is shorter than the declared length. An empty
payload has no strict cut at the end of its length.

### 2.3 Evidence and limits

Architect AC-0 (`evt_1t8gm89zxrtn6`) checked law 4 in scratch on
`754b5482aa185e53b773304f3548319103616d16` (`ken check`, rc 0). The
scoped `arch_frame_d0` harness found the law package-owned, Transparent
and outside the trusted base. The scratch package added no `Axiom`.
The exact trusted `GlobalId` set stayed at the same 114 identities
across the Frame load and the client rows.
Laws 5 and 6 were not checked as open theorems in AC-0.

Closed scratch rows used payload lengths zero, one and 128, leaving one
trailing octet untouched in each case. A cut in the two-octet length
and cuts in the payload gave `FrameIncomplete`; a non-minimal length
spelling gave `FrameMalformed`. Wrong remainder, malformed-on-cut and
accept-the-non-minimal claims were refused in the scratch harness.
These are not catalog acceptance, official conformance or CI results.

Laws 4–6 are about values, not resource use. The uncapped `unframe`
uses `decode`, which constructs a unary `Nat` for the declared length.
An input-length limit alone does not cap that allocation at the
caller's payload budget. Use `unframe_within` (§2.4) to apply a budget
before building the length or splitting the payload.

The laws apply only to `List Octet`. `bytes_to_list` and `list_to_bytes`
expose `List UInt8`, not `List Octet` (see the
[primitive registry](../10-kernel/18a-primitive-registry.md)). Their
inverse facts do not relate individual bits across the two octet types.
A client reading host `Bytes` relies on an unproved `UInt8`-to-`Octet`
adapter. The reverse adapter is likewise unproved client glue. Frame
adds no bridge export, trusted fact, or proof about host bytes.

### 2.4 Capped unframing

```ken
pub data FrameBounded : Type where {
  FrameWithin : (result : FrameResult) → FrameBounded;
  FrameOverCap : FrameBounded
}

export FrameWithin, FrameOverCap

pub fn unframe_within (cap : Nat) (input : List Octet) : FrameBounded
```

`unframe_within` applies the caller's inclusive cap to the **declared
payload length**, not the length prefix, total input length or
available payload. Read the length using `decode_within` (§1.5):

- `VarintWithin VarintIncomplete` gives `FrameWithin FrameIncomplete`.
- `VarintWithin VarintMalformed` gives `FrameWithin FrameMalformed`.
- `VarintOverCap` gives `FrameOverCap` without inspecting the payload.
  This result takes precedence even if the payload is absent or short.
- `VarintWithin (VarintValue n mid)` uses exactly the split in §2.1.
  Wrap `FrameIncomplete` if fewer than `n` octets remain; otherwise
  wrap the `FrameValue` with exactly `n` payload octets and the unchanged
  remainder. An admitted zero length consumes no payload octets.

Only the admitted-length branch attempts a payload split. The split
visits no more than the admitted length's worth of payload octets and
stops on input exhaustion. The cap neither limits the scan to find
and validate the length prefix nor bounds upstream I/O, buffering or
host-byte conversion. Frame and Varint share one length format, and
`frame`, `unframe`, `FrameResult` and laws 4–6 do not change.

### 2.5 Completion laws for capped unframing

These public laws require checked bodies in Frame and the same unchanged
trusted identity set as §1.6. The `VarintValue n mid` premise describes
the length prefix independently of whether the payload is all present.

`unframe_within_agrees` lets the `kv_service` log reader retain its
ordinary frame split and torn-payload result for any admitted length.

```ken
pub theorem unframe_within_agrees
      (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) True
      → Equal FrameBounded (unframe_within cap input) (FrameWithin (unframe input))
```

`unframe_within_refuses` lets the reader report a cap violation instead
of requesting more bytes to complete the record.

```ken
pub theorem unframe_within_refuses
      (cap : Nat) (input : List Octet) (n : Nat) (mid : List Octet)
    : Equal VarintResult (decode input) (VarintValue n mid)
      → Equal Bool (leq_nat n cap) False
      → Equal FrameBounded (unframe_within cap input) FrameOverCap
```

Architect AC-0 (`evt_nfwk09g3t5zd`) checked these two laws and the three
in §1.6 in scratch on `a80f587e9`. Both package checks succeeded and the
existing package tests compared exact trusted `GlobalId` sets across
load with no change. The capped-read timing comparison was a separate
interpreter observation, not a proved complexity bound. No distinct
Frame payload-length theorem is required by this addition. The AC-0
results are not catalog delivery of the new exports, official
conformance or CI.
