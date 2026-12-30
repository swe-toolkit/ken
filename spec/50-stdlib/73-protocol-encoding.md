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
Protocol dependency. The codec works on `List Octet`, not a host byte
stream.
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

pub fn octet_value (octet : Octet) : Int
pub fn from_host (bytes : List UInt8) : List Octet
pub fn to_host (octets : List Octet) : Option (List UInt8)
pub fn octet_of_code (number : Int) : Octet
pub fn octet_eq (x : Octet) (y : Octet) : Bool
pub fn encode (n : Nat) : List Octet
pub fn decode (input : List Octet) : VarintResult
```

`Octet` has eight structural `Bool` fields. Bit 0 is least significant;
bits 0 through 6 represent a base-128 digit. Bit 7 is the continuation
flag: `True` means another digit follows, `False` marks the final octet.
Hex notation below denotes these bit patterns, not primitive `UInt8`
values. The result constructors are prefixed with `Varint` to avoid
collisions with other decoder and protocol results.

`octet_value` returns the unsigned value of all eight bits as an `Int`.
For `MkOctet b0 b1 b2 b3 b4 b5 b6 b7`, let `d_i` be 1 for `True` and 0
for `False` at bit `i`. The result is
`d_0 + 2*d_1 + 4*d_2 + 8*d_3 + 16*d_4 + 32*d_5 + 64*d_6 + 128*d_7`,
in `0..255`. This operation counts bit 7 with weight 128; it does not
interpret it as a varint continuation or convert to host `UInt8`.

The bridge preserves the conversion behavior of the original `kv_service`
adapter.

`octet_of_code n` returns the octet whose bits encode `n` when
`0 ≤ n ≤ 255`: bit `i` is `True` exactly when `floor(n / 2^i)` is odd.
Outside that range the conversion saturates, not wraps: inputs below 0
return all `False` bits, and inputs above 255 return all `True` bits.
In particular, `octet_of_code 256` returns the octet with code 255, not 0.

`from_host` replaces each `UInt8` value `b` by the octet with code
`uint8_to_int b`, preserving list length and order. `to_host` replaces each
octet `o` by the `UInt8` value of `octet_value o`, preserving length and order,
and wraps the result in `Some`. An empty list converts to an empty list in
both directions (`Some` of an empty list for `to_host`).
Every octet code is in `0..255`, so the checked `intToUInt8` conversion
(§35.5) succeeds for each element and `to_host` never returns `None` on a
`List Octet` value. The `Option` result type is unchanged.

The conversion behavior above is not a checked bridge law; no round-trip
theorem or trusted fact is added. The `remainder` helper is private.

`octet_eq x y` is `True` exactly when all eight corresponding bits agree,
including bit 7. It compares the structural bits, not their numeric values
or a host representation. This is the shared comparison for routing
(chapter 75 §2), HTTP/1.1 framing, RecordLog, and JsonText.

The public `instance Ord Octet` orders octets by unsigned value.
`octets_order` orders lists of octets lexicographically: the first differing
octet decides by unsigned value, and a string precedes its extensions.
`octets_order_agrees` proves its comparisons agree with the list instance.

```ken
pub const octets_order : Ord (List Octet)
pub theorem octets_order_agrees
      (xs : List Octet) (ys : List Octet)
    : Equal Bool
        (ord_leq_at (List Octet) octets_order xs ys)
        (ord_leq_at (List Octet) (Ord_instance_List Octet Ord_instance_Octet) xs ys)
```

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

The uncapped contract requires the public theorems below to have checked
bodies in the catalog without adding to the exact trusted identity set.
`list_append` is the public operation from `Data.Collections.Derived`.
State the public uncapped codec declarations in order: `Octet`, `VarintResult`,
`octet_value`, the three host-byte adapter operations (§1.1), `octet_eq`,
`encode`, `decode`, and these laws, before the private proof and codec
machinery.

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

4. `octet_eq_self` lets Route accept a literal method or prefix compared
   with the same octets, by applying the reflexivity result at each position.
5. `octet_eq_sound` lets Route turn a successful bit comparison into the
   octet equality used in its exact method and target decomposition laws.

```ken
pub theorem octet_eq_self (x : Octet) : Equal Bool (octet_eq x x) True

pub theorem octet_eq_sound (x : Octet)
  : (y : Octet) → Equal Bool (octet_eq x y) True → Equal Octet x y
```

The two list-level laws use the existing `Core.Logic.Compare.list_eq`
with `Octet` and `octet_eq`, not a new comparator.

6. `octets_eq_self` lets RecordLog match a stored checksum against itself,
   Route match a method against itself, and JsonMembers match a declared
   name against itself. Build the proof by list induction, using
   `octet_eq_self` to rewrite the head comparison in each `Cons` case.
7. `octets_eq_sound` lets Route recover exact method-list equality from
   a successful comparison. The statement is the existing Route lemma:
   each successful head comparison gives equality via `octet_eq_sound`,
   and recursion gives equality of the tails.

```ken
pub theorem octets_eq_self (xs : List Octet) : Equal Bool (list_eq Octet octet_eq xs xs) True

pub theorem octets_eq_sound
      (xs : List Octet)
    : (ys : List Octet)
      → Equal Bool (list_eq Octet octet_eq xs ys) True
      → Equal (List Octet) xs ys
```

For example, the comparison of `[0x01, 0x80]` with itself is `True` and
supports both laws. With the same left list, a right list of `[0x01]`
(shorter), `[0x01, 0x00]` (different high bit) or `[0x80, 0x01]`
(reordered) compares `False`, so none supplies the soundness premise.
The promotion changes no comparison behavior and requires no kernel or
trusted-base change.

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
A client reading host `Bytes` relies on the unproved `UInt8`-to-`Octet`
adapter in §1.1. The reverse adapter `to_host` in §1.1 is likewise unproved.
Frame adds no bridge export, trusted fact, or proof about host bytes.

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

## 3. Reflected IEEE CRC-32

`Protocol.Encoding.Crc32` is a pure catalog package over the same
`List Octet` used for frames. The `kv_service` record log can checksum a
record in chunks and store the finished checksum for comparison during
recovery. This section does not specify which record fields are covered
or how recovery proceeds. A CRC detects accidental corruption; a match
is not proof that two records are equal or that either is authentic.
`Data.Binary.Checksum` remains a separate, unchanged package.

### 3.1 Register and operations

`Crc32` is a record of 32 `Bool` fields. `MkCrc32` takes `bit0` through
`bit31` in that order, with `bit0` least significant. The package exports
this constructor and the following operations; the bit and octet steps
are private. `Octet` and `MkOctet` come from `Protocol.Encoding.Varint`
(§1.1); no host-byte adapter is added.

```ken
pub data Crc32 : Type where {
  MkCrc32 :
    (bit0 : Bool) → (bit1 : Bool) → (bit2 : Bool) → (bit3 : Bool) →
    (bit4 : Bool) → (bit5 : Bool) → (bit6 : Bool) → (bit7 : Bool) →
    (bit8 : Bool) → (bit9 : Bool) → (bit10 : Bool) → (bit11 : Bool) →
    (bit12 : Bool) → (bit13 : Bool) → (bit14 : Bool) → (bit15 : Bool) →
    (bit16 : Bool) → (bit17 : Bool) → (bit18 : Bool) → (bit19 : Bool) →
    (bit20 : Bool) → (bit21 : Bool) → (bit22 : Bool) → (bit23 : Bool) →
    (bit24 : Bool) → (bit25 : Bool) → (bit26 : Bool) → (bit27 : Bool) →
    (bit28 : Bool) → (bit29 : Bool) → (bit30 : Bool) → (bit31 : Bool) →
    Crc32
}

export MkCrc32

pub const crc32_init : Crc32
pub fn crc32_update (register : Crc32) (input : List Octet) : Crc32
pub fn crc32_final (register : Crc32) : Crc32
pub fn crc32 (input : List Octet) : Crc32
pub fn crc32_octets (value : Crc32) : List Octet
pub fn crc32_value (value : Crc32) : Int
```

`crc32_init` sets all bits to `True` (`0xFFFFFFFF`). `crc32_update`
consumes octets in list order, with no change on empty input. For each
`MkOctet b0 … b7`, feed bits from `b0` through `b7`, least significant
first. For each input bit, compute the XOR of that bit with the old
register's bit 0. Shift the old register right once, filling bit 31 with
`False`. If the XOR was `True`, toggle the shifted register's bits at
positions 5, 8, 9, 15, 19, 20, 21, 23, 24, 26, 27, 29, 30 and 31.
These are precisely the set bits of the reflected polynomial mask
`0xEDB88320`. The bit step is fixed Boolean rewiring, with no integer
bitwise operation or arithmetic. Every input octet contributes all eight
bits; its high bit has no special role in CRC-32.

`crc32_final` complements all 32 bits (final XOR `0xFFFFFFFF`). The
one-shot `crc32 input` is `crc32_final (crc32_update crc32_init input)`.
A caller processing chunks passes the **unfinalized** register from each
update to the next; it finalizes once after the last chunk. The type
`Crc32` is shared by the running register and the finished checksum.

`crc32_octets value` returns exactly four octets, in little-endian order.
The first octet packs `r0` through `r7`, the second `r8` through `r15`,
the third `r16` through `r23` and the fourth `r24` through `r31`, with
the lowest-numbered bit in each group at `MkOctet` position 0.
`crc32_value value` returns the exact nonnegative `Int` represented by
those bits: bit `i` contributes `2^i` if set and zero otherwise. It does
not interpret bit 31 as a sign. Neither conversion finalizes its input;
to store a finished checksum, use `crc32_octets` on the finalized value.
For the standard check value `0xCBF43926`, the numeric reading is
`3421780262` and the stored octets are `26 39 F4 CB` in hexadecimal.

### 3.2 Completion laws

The package must supply checked proof bodies for both public laws below.
`list_append` is the existing operation from `Data.Collections.Derived`.
`crc32_update_append` lets a log reader subdivide any chunk without
changing the running register, even after earlier chunks were processed.
`crc32_append` relates a stored one-shot checksum to a computation that
continues across two chunks, with no complement between them.

```ken
pub theorem crc32_update_append
      (register : Crc32) (xs : List Octet) (ys : List Octet)
    : Equal Crc32
        (crc32_update register (list_append Octet xs ys))
        (crc32_update (crc32_update register xs) ys)

pub theorem crc32_append
      (xs : List Octet) (ys : List Octet)
    : Equal Crc32
        (crc32 (list_append Octet xs ys))
        (crc32_final (crc32_update (crc32_update crc32_init xs) ys))
```

### 3.3 Evidence and trust boundary

AC-0 checked both laws in the Architect's development at `fae84f783`
on base `b46fb87b9`. The scratch interpreter probes computed
`0xCBF43926` for the nine ASCII octets of `123456789` and zero for the
empty list. The comparison against `3421780263` instead of `3421780262`
reported failure. Kernel checking of the nine-octet equality by `Refl`
was stopped after more than 20 minutes without a verdict.

Conformance uses interpreter evaluation, not a kernel proof of the
closed check value. It must distinguish the standard and empty results,
a pair of inputs differing by one bit with distinct checksums, and a
computation in two chunks that matches the one-shot result. The generic
laws do not by themselves pin the concrete polynomial, initialization,
finalization or stored form. The scratch probes are not execution of the
conformance seed or acceptance of the catalog package.

No trusted fact, primitive, kernel rule or surface change is added.
The Architect measured equal `trusted_base()` sets of 114 `GlobalId`
identities before and after loading the exact D0 development with its
providers already loaded. An injected-axiom control added one identity.
The catalog child must measure its own before/after identity sets, not
just compare counts or rely on the D0 result.

## 4. Checksummed record log

`Protocol.Encoding.RecordLog`, in
`catalog/packages/Protocol/Encoding/RecordLog.ken.md`, is the pure octet
codec for `kv_service` persistence. It uses Varint's `Octet`, Frame's
wire format (§2), and the reflected IEEE CRC-32 of §3. It does not
specify file I/O, how to make writes durable, or host-byte conversion.

### 4.1 Public types, operations and layout

```ken
pub data Recovery : Type where {
  Recovered : (records : List (List Octet)) → (valid : Nat) → Recovery
}

export Recovered

pub fn encode_record (payload : List Octet) : List Octet
pub fn encode_log (records : List (List Octet)) : List Octet
pub fn append_record (log : List Octet) (payload : List Octet) : List Octet
pub fn recover (log : List Octet) : Recovery
```

Here `++` denotes `list_append Octet` from `Data.Collections.Derived`.
For a payload `p`, `encode_record p` is
`frame (crc32_octets (crc32 p) ++ p)`. The frame body starts with exactly
four little-endian checksum octets, followed by `p` unchanged. Frame
alone writes and reads the length prefix: the declared length counts the
checksum and payload together. The CRC covers just `p`, not the length
prefix or the stored checksum. An empty payload is allowed; its frame
still has a four-octet body.

`encode_log records` concatenates the encoded records in list order,
with no header, separator or terminator. The empty record list encodes
to the empty octet list. `append_record log p` is `log ++ encode_record p`;
it neither validates nor truncates `log`.

### 4.2 Prefix recovery

Start at the first octet with no accepted records. Apply `unframe` to
the unread suffix. Stop on `FrameIncomplete` or `FrameMalformed`. For
`FrameValue body rest`, stop if `body` has fewer than four octets.
Otherwise split off the first four octets and compare them, in order
and bit for bit, with `crc32_octets (crc32 p)` for the remaining body
`p`. Stop on a mismatch; on a match accept `p` and resume at `rest`.

`recover` returns `Recovered records valid` in input order. `valid` is
the octet length of the accepted prefix, including the length prefixes
and checksums of accepted records. It is the offset just past the last
accepted record, or zero if none was accepted. A rejected record
contributes neither payload nor octets to that result. Recovery never
scans past the first rejected record to look for another one. A writer
resuming a log truncates it to `valid` before appending; the codec
itself performs no truncation or write.

A corrupted length can make a frame malformed or incomplete, or it
can move the apparent end of the body. A misplaced boundary can yield a
body too short for a checksum. Otherwise the checksum will likely fail
under accidental corruption, but failure is not guaranteed. A match is
not evidence of authenticity. This contract uses `unframe`, not
`unframe_within`; it supplies no declared-length budget (§2.3–§2.4).

### 4.3 Completion laws

Both public laws require checked proof bodies at zero trust. Here
`length` is the octet-list length from `Data.Collections.List`.
`recover_encode_log` lets `kv_service` replay a complete encoded log
and recover its exact end. `recover_torn_tail` lets it keep that same
end when only a strict prefix of its next record was written. The
nonempty missing suffix `Cons Octet o post` makes the prefix strict;
`pre` may be empty. The second law is not a claim about arbitrary damage.

```ken
pub theorem recover_encode_log
      (records : List (List Octet))
    : Equal Recovery
        (recover (encode_log records))
        (Recovered records (length Octet (encode_log records)))

pub theorem recover_torn_tail
      (records : List (List Octet)) (payload : List Octet)
      (pre : List Octet) (o : Octet) (post : List Octet)
    : Equal (List Octet)
        (list_append Octet pre (Cons Octet o post)) (encode_record payload)
      → Equal Recovery
        (recover (list_append Octet (encode_log records) pre))
        (Recovered records (length Octet (encode_log records)))
```

### 4.4 Conformance and trust boundary

Interpreter conformance checks both the returned records and the offset:

- A complete three-record log recovers all three in order at the full
  log length. Check the stored layout against independently expected
  octets, not just the agreement of encoder and reader.
- At every strict cut of the third encoded record, including before its
  first octet, recover just the first two at the same end offset.
- Flip one payload bit in the second record of the intact log, changing
  no other octet. Recover only the first record at its end offset, even
  though a complete third record remains. A reader that ignores the
  checksum would instead accept the changed second record and continue.
- Recovering the empty log returns no records and offset zero.

The flipped-bit row is a concrete expectation, not a general detection
law. The CRC streaming laws in §3.2 do not establish detection, and the
laws in §4.3 do not distinguish a reader that skips checksum validation.
Architect AC-0 (`evt_5qn2hfz4tfbmr`) checked both recovery laws in scratch
on `d11f18aa9` using landed providers (`ken check`, rc 0). Replacing the
checksum comparison with a self-comparison caused a failure only in a
private lemma. These are scratch results, not executed conformance or
catalog acceptance.

RecordLog changes no existing export or law and adds no trusted fact,
primitive, kernel rule or surface form. Its catalog delivery must check
both laws and preserve the exact trusted identity set across load.

## 5. Base64 over octets

`Protocol.Encoding.Base64` is the pure codec for the standard Base64
alphabet (RFC 4648 §4). Both the payload and the encoded text are
`List Octet`, using the `Octet` of §1.1. The text consists of ASCII code
values, not `Char` or `String`. Splitting and joining bit groups uses the
structural Boolean fields of `Octet`; it requires neither integer division
nor a byte primitive.

### 5.1 Public operations

```ken
pub fn base64_encode (bytes : List Octet) : List Octet
pub fn base64_decode (text : List Octet) : Option (List Octet)
pub fn base64_quanta (n : Nat) : Nat
```

`base64_quanta` is the ceiling of the payload length divided by three,
computed structurally. It returns `Zero` on `Zero` and `Suc Zero` on
both `Suc Zero` and `Suc (Suc Zero)`. On `Suc (Suc (Suc m))` it returns
`Suc (base64_quanta m)`. Each quantum yields four output octets, including
any padding.

### 5.2 Encoding and strict decoding

In the following alphabet, a symbol's zero-based position is its six-bit
value. Each symbol denotes its ASCII octet. The padding octet `=` is
`0x3D` and is not in the alphabet.

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/
```

`base64_encode` takes consecutive groups of three payload octets in list
order. Read each octet from `bit7` to `bit0`. Split the resulting 24 bits,
in order, into four groups of six, and write the corresponding alphabet
octet for each group. A final short group follows the same bit order:

- For one octet, form two sextets, appending four zero bits to the second,
  then write `==` after the two alphabet octets.
- For two octets, form three sextets, appending two zero bits to the third,
  then write `=` after the three alphabet octets.

There is no separator, line break, or terminator. Empty input gives empty
text, with no padding.

`base64_decode` consumes the entire text in groups of four octets. A
group of four alphabet octets yields all three payload octets. Only the
final group may contain padding, and only in either of these forms:

- Two alphabet octets followed by `==`, with the low four bits of the
  second sextet zero. Recover one payload octet.
- Three alphabet octets followed by `=`, with the low two bits of the
  third sextet zero. Recover two payload octets.

In all cases, recover octets from the alphabet sextets in the same bit
order as encoding, discarding only the required zero fill in a padded
last group. For valid text return `Some` of the recovered list in order
(including `Some` of the empty list for empty text). Return `None` for
any other text: this includes incomplete groups, non-alphabet octets
other than padding in the positions above, nonzero fill bits, and any
text after a padded group. There is no partial payload in a refusal.

Line wrapping, `-w`, `-i`, newline stripping, and error reporting belong
to the client. If the client accepts concatenated padded groups, it
splits the text after each padded group and decodes the segments separately.
Missing padding in a final segment of length two or three modulo four is
also a client concern: append the missing `=` octets before calling
strict decode. Padding cannot fix nonzero fill bits. Whether a command
prints partial output on invalid input is outside this package contract.

### 5.3 Completion laws

The three laws require checked proof bodies at zero trust. `length` is
from `Data.Collections.List`; `mul` is from
`Data.Numeric.Nat.Arithmetic`.

- `base64_decode_encode` lets a client recover every original payload from
  its encoded text.
- `base64_encode_length` gives the unwrapped output length, including
  padding, for a client that budgets or wraps the text.
- `base64_encode_decode` lets a client rely on a successful strict decode
  as acceptance of a canonical spelling. Re-encoding reproduces the
  entire accepted text, not just an accepted prefix.

```ken
pub theorem base64_decode_encode (xs : List Octet)
  : Equal (Option (List Octet)) (base64_decode (base64_encode xs)) (Some (List Octet) xs)

pub theorem base64_encode_length (xs : List Octet)
  : Equal Nat (length Octet (base64_encode xs))
      (mul (Suc (Suc (Suc (Suc Zero)))) (base64_quanta (length Octet xs)))

pub theorem base64_encode_decode (text : List Octet) (xs : List Octet)
  (h : Equal (Option (List Octet)) (base64_decode text) (Some (List Octet) xs))
  : Equal (List Octet) (base64_encode xs) text
```

These are the package's Completion laws; client normalization is not a
premise of any law. Catalog delivery must preserve the exact trusted
identity set and add no primitive, kernel rule, class, or surface form.

## 6. Base32 over octets

`Protocol.Encoding.Base32` is the pure codec for the standard Base32
alphabet (RFC 4648 §6). It uses the `Octet` of §1.1 for both payload and
ASCII text; it does not use `Char`, `String`, or a shared Base64 codec.

### 6.1 Public operations

```ken
pub fn base32_encode (bytes : List Octet) : List Octet
pub fn base32_decode (text : List Octet) : Option (List Octet)
pub fn base32_quanta (n : Nat) : Nat
```

`base32_quanta n` is the ceiling of `n` divided by five. It returns
`Zero` at `Zero`, `Suc Zero` at lengths one through four, and
`Suc (base32_quanta m)` when `n` is five successors over `m`. In
particular five octets give one quantum. Every quantum writes eight
ASCII octets, including its padding.

### 6.2 Encoding and strict decoding

A symbol's position in this alphabet, starting at zero, is its
five-bit value. The padding octet `=` (`0x3D`) is not in the alphabet.

```text
ABCDEFGHIJKLMNOPQRSTUVWXYZ234567
```

Take consecutive groups of five payload octets. Read each octet from
`bit7` to `bit0`, and cut the combined bits into consecutive quintets,
most significant bit first. For payload octets `a` through `e`, the
wiring is:

| Quintet | Bits, most significant to least significant |
|---|---|
| 1 | `a7 a6 a5 a4 a3` |
| 2 | `a2 a1 a0 b7 b6` |
| 3 | `b5 b4 b3 b2 b1` |
| 4 | `b0 c7 c6 c5 c4` |
| 5 | `c3 c2 c1 c0 d7` |
| 6 | `d6 d5 d4 d3 d2` |
| 7 | `d1 d0 e7 e6 e5` |
| 8 | `e4 e3 e2 e1 e0` |

Write one alphabet octet per quintet. In a short final group, use zero
bits for the missing neighbours, write only the quintets reached by
payload bits, then append `=` to complete the group. The admissible
shapes are:

| Payload octets in group | Alphabet octets | Padding | Required zero fill |
|---|---|---|---|
| 5 | 8 | None | None |
| 1 | 2 | `======` | Low two bits of quintet 2 |
| 2 | 4 | `====` | Low four bits of quintet 4 |
| 3 | 5 | `===` | Low bit of quintet 5 |
| 4 | 7 | `=` | Low three bits of quintet 7 |

Empty input writes empty text. The encoder inserts no separators or
line breaks.

The decoder consumes the entire text in groups of eight. Within a group
it classifies each octet as an alphabet value, padding, or bad. The
first two positions must be values. After that, a first pad is legal
only at position 3, 5, 6, or 8. After the first pad every remaining
position must be pad and there must be no further text. The matching
short-group fill check must pass. A group of eight values yields five
octets and permits another group. Recover each payload octet in the
same bit order as encoding, discarding only the specified zero fill.

Return `Some` of the entire recovered payload, in order, including
`Some` of the empty list for empty text. Return `None` for incomplete
groups, bad symbols (including lowercase and whitespace), other pad
placements, nonzero fill, or trailing text after padding. Refusal does
not return a partial payload.

Wrapping at 76 columns by default, `-w`, `-i`, newline stripping, and
error reporting belong to the client. If the client accepts a final
segment with missing padding or concatenated padded segments, it must
supply the padding or split the segments before calling strict decode.
Adding padding cannot fix nonzero fill bits.

### 6.3 Completion laws

`length` is from `Data.Collections.List` and `mul` from
`Data.Numeric.Nat.Arithmetic`.

```ken
pub theorem base32_decode_encode (xs : List Octet)
  : Equal (Option (List Octet)) (base32_decode (base32_encode xs)) (Some (List Octet) xs)

pub theorem base32_encode_length (xs : List Octet)
  : Equal Nat (length Octet (base32_encode xs))
      (mul (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))) (base32_quanta (length Octet xs)))

pub theorem base32_encode_decode (text : List Octet) (xs : List Octet)
  (h : Equal (Option (List Octet)) (base32_decode text) (Some (List Octet) xs))
  : Equal (List Octet) (base32_encode xs) text
```

These laws give payload recovery, the unwrapped length including
padding, and canonical spelling of every accepted text. The last law
concerns the entire text, not just a valid prefix. The package must
check the laws without adding trusted facts, primitives, kernel rules,
classes, or surface forms.

### 6.4 Examples

The empty payload and `f`, `fo`, `foo`, `foob`, `fooba`, `foobar`
encode to empty text and `MY======`, `MZXQ====`, `MZXW6===`,
`MZXW6YQ=`, `MZXW6YTB`, `MZXW6YTBOI======`, respectively. All seven
spellings decode to their respective payloads.

`MZXW6YR=` and `MZXW====` have legal padding shapes but nonzero fill.
A decoder that masks off those bits returns `foob` and `fo`,
respectively; strict decode returns `None` for both. `MZXW6Y==` is also
refused: its first pad is at position 7, which no encoder output uses.

## 7. SHA-256 over octets

`Protocol.Encoding.Sha256` computes the FIPS 180-4 SHA-256 digest of a
byte-aligned message. The input is a `List Octet` using the structural
`Octet` of §1.1. The output is the 32 digest octets in order, not a
hexadecimal spelling. Hex rendering, filename syntax, stdin selection,
`--check`, and diagnostics belong to the `sha256sum` client. Host bytes
can use the `from_host` adapter in §1.1.

### 7.1 Word32

`Protocol.Encoding.Word32` is a separate package. It exports `Word32`
and its constructor `MkWord32` with 32 `Bool` arguments, `bit0` through
`bit31`, least significant first as in `MkOctet`. AND, XOR and NOT act
field by field. A rotation by `k` takes output bit `i` from input bit
`(i + k) mod 32`. A right shift by `k` takes it from bit `i + k` if that
index is below 32, and from `False` otherwise. The package exports the
fixed amounts used below as separate functions, not a variable-count
shift. These operations are fixed field expressions, not recursion on
the bits or conversion through an opaque number.

Addition carries from bit 0 toward bit 31 and discards the final carry.
Its intended value is the sum modulo 2^32. The big-endian conversions
regroup bits into four octets ordered from most to least significant;
within each octet, `bit0` remains the least significant bit. The four
returned octets are a nested product in that order.

```ken
pub data Word32 : Type where {
  MkWord32 :
    (bit0 : Bool)
    → (bit1 : Bool)
    → (bit2 : Bool)
    → (bit3 : Bool)
    → (bit4 : Bool)
    → (bit5 : Bool)
    → (bit6 : Bool)
    → (bit7 : Bool)
    → (bit8 : Bool)
    → (bit9 : Bool)
    → (bit10 : Bool)
    → (bit11 : Bool)
    → (bit12 : Bool)
    → (bit13 : Bool)
    → (bit14 : Bool)
    → (bit15 : Bool)
    → (bit16 : Bool)
    → (bit17 : Bool)
    → (bit18 : Bool)
    → (bit19 : Bool)
    → (bit20 : Bool)
    → (bit21 : Bool)
    → (bit22 : Bool)
    → (bit23 : Bool)
    → (bit24 : Bool)
    → (bit25 : Bool)
    → (bit26 : Bool)
    → (bit27 : Bool)
    → (bit28 : Bool)
    → (bit29 : Bool)
    → (bit30 : Bool)
    → (bit31 : Bool)
    → Word32
}

export MkWord32

pub fn word32_and (left : Word32) (right : Word32) : Word32
pub fn word32_xor (left : Word32) (right : Word32) : Word32
pub fn word32_not (left : Word32) : Word32
pub fn word32_add (left : Word32) (right : Word32) : Word32

pub fn word32_rotr_2 (left : Word32) : Word32
pub fn word32_rotr_6 (left : Word32) : Word32
pub fn word32_rotr_7 (left : Word32) : Word32
pub fn word32_rotr_11 (left : Word32) : Word32
pub fn word32_rotr_13 (left : Word32) : Word32
pub fn word32_rotr_17 (left : Word32) : Word32
pub fn word32_rotr_18 (left : Word32) : Word32
pub fn word32_rotr_19 (left : Word32) : Word32
pub fn word32_rotr_22 (left : Word32) : Word32
pub fn word32_rotr_25 (left : Word32) : Word32
pub fn word32_shr_3 (left : Word32) : Word32
pub fn word32_shr_10 (left : Word32) : Word32

pub fn word32_of_octets_be
      (first : Octet) (second : Octet) (third : Octet) (fourth : Octet)
    : Word32
pub fn word32_octets_be (value : Word32)
    : (high : Octet) × (upper : Octet) × (lower : Octet) × Octet
```

### 7.2 Digest and padding

```ken
pub fn sha256 (xs : List Octet) : List Octet
pub fn sha256_pad (xs : List Octet) : List Octet
pub fn sha256_pad_zeros (xs : List Octet) : Nat
pub fn sha256_length_field (xs : List Octet) : List Octet
pub fn sha256_zero_octets (n : Nat) : List Octet
```

For `n` input octets, `sha256_pad` appends an octet `0x80`, then exactly
`sha256_pad_zeros xs` zero octets, then `sha256_length_field xs`. The
zero count is the unique number in `[0, 64)` that makes the total
length `n + 9 + sha256_pad_zeros xs` divisible by 64. This is the least
multiple of 64 at or above `n + 9`. The public helper
`sha256_zero_octets n` is exactly `n` copies of `0x00`.

The length field is eight octets in big-endian order, encoding the low
64 bits of `8 * n`. FIPS 180-4 requires the original bit length to be
less than 2^64 (here `n < 2^61`). The package is total: above that
standard domain it still uses the low 64 bits and applies the same
block computation, without claiming a FIPS digest for those inputs.

Process each 64-octet padded block in order. The first sixteen schedule
words `W[0]` to `W[15]` are consecutive big-endian words from the block.
Extend the schedule through `W[63]` by
`W[t] = s1(W[t-2]) + W[t-7] + s0(W[t-15]) + W[t-16]`. The four bit
functions are:

| Function | XOR of the following three words |
|---|---|
| `s0(x)` | `ROTR 7 x`, `ROTR 18 x`, `SHR 3 x` |
| `s1(x)` | `ROTR 17 x`, `ROTR 19 x`, `SHR 10 x` |
| `S0(x)` | `ROTR 2 x`, `ROTR 13 x`, `ROTR 22 x` |
| `S1(x)` | `ROTR 6 x`, `ROTR 11 x`, `ROTR 25 x` |

Use the first 32 fractional bits of the square roots of the first
eight primes, in increasing prime order, as the initial state words.
For round `t`, `K[t]` is the first 32 fractional bits of the cube root
of prime number `t + 1` in that same order, starting with 2.

Start a block's working words `a` to `h` at the incoming state.
Here `Ch(x,y,z) = (x AND y) XOR ((NOT x) AND z)` and
`Maj(x,y,z) = (x AND y) XOR (x AND z) XOR (y AND z)`.
Each round, for `t` from 0 through 63, computes
`T1 = h + S1(e) + Ch(e,f,g) + K[t] + W[t]` and
`T2 = S0(a) + Maj(a,b,c)`. The next working words are
`(T1 + T2, a, b, c, d + T1, e, f, g)`, using the old round's words.
All additions here are modulo 2^32. Add the eight final working words
to the eight incoming state words respectively. After the last block,
write the state words in order, each most significant octet first.

### 7.3 Completion laws

Use `IsTrue` from `Core.Classes.LawfulClasses`,
`length` from `Data.Collections.List`, `list_append` from
`Data.Collections.Derived`, `add` and `mul` from
`Data.Numeric.Nat.Arithmetic`, and `lt_nat` from
`Data.Numeric.Nat.Order`. `And` is the proposition-sorted conjunction
from `Core.Logic.Conjunction`. The numerals below are structural `Nat`
expressions, and the existential hides its quotient witness.

```ken
pub theorem sha256_length (xs : List Octet)
  : Equal Nat (length Octet (sha256 xs)) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))))))))))))))))))))))))))

pub theorem sha256_pad_shape (xs : List Octet)
  : And
    (Equal (List Octet) (sha256_pad xs)
       (list_append Octet xs (Cons Octet (MkOctet False False False False False False False True)
         (list_append Octet (sha256_zero_octets (sha256_pad_zeros xs)) (sha256_length_field xs)))))
    (Equal Nat (length Octet (sha256_length_field xs)) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))

pub theorem sha256_pad_zeros_bound (xs : List Octet)
  : IsTrue (lt_nat (sha256_pad_zeros xs) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))

pub theorem sha256_pad_aligned (xs : List Octet)
  : ‖ (q : Nat) × Equal Nat (add (add (length Octet xs) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))) (sha256_pad_zeros xs)) (mul (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))))) q) ‖
```

`sha256_length` fixes the 32-octet output size for clients. The padding
shape law fixes the complete layout and eight-octet field width. The
bound and alignment laws together fix the least block count without
requiring Nat division. These laws do **not** prove the numeric value
of the length field, modular addition's numeric semantics, or
compression correctness. Those are algorithm requirements of §7.1 and
§7.2, not additional checked laws. None of the six finite observations
below proves those general properties. This package and Word32 add no
primitive, kernel rule, class or trusted fact.

### 7.4 Digest observations

The table writes the result octets as lowercase hexadecimal, as
measured with GNU coreutils 9.7. The FIPS examples include `abc` and the
56-octet `abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq`.

| Input octets | Digest |
|---|---|
| Empty | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `abc` | `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` |
| The 56-octet FIPS example above | `248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1` |
| 55 copies of `a` | `9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318` |
| 56 copies of `a` | `b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a` |
| 64 copies of `a` | `ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb` |

For 55 input octets, the padded message is one block and needs no
zero octets. For 56, it is two blocks and uses 63 zero octets. A padder
that budgets `n + 1` rather than `n + 9` before rounding up still
chooses one block at 55 but incorrectly chooses one at 56.
