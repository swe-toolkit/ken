# JSON serialization: tokens and text

> **Section 1:** The token codec `Data.Serialization.JsonCodec` is in the
> catalog with integral payloads. This section specifies its extension
> to binary64 payloads (`SPEC-JSON-FLOAT-NUMBERS`, increment B). The
> original codec's D0 evidence is described in §1.4.
>
> **Section 2 (SPEC-SERIALIZATION-JSON-TEXT-CODEC):** Contract for a
> separate integral-only text codec over octet leaves. AC-0 checked a
> reduced development, not the general completion laws or the catalog
> package. See §2.5 for the evidence and trust boundary.

## 1. JSON token codec

### 1.1 Carrier and package boundary

The catalog Section is `Data.Serialization`. Its module
`Data.Serialization.JsonCodec`, at
`catalog/packages/Data/Serialization/JsonCodec.ken.md`, operates on the
canonical `Data.Serialization.Json.Json` value carrier. It does not
redeclare that carrier or introduce a smaller variant. All six of its
constructors are in scope:

| `Json` constructor | Stored payload |
|---|---|
| `JsonNull` | none |
| `JsonBool` | `Bool` |
| `JsonNumber` | `JsonNumeric` |
| `JsonString` | `String` |
| `JsonArray` | `List Json` |
| `JsonObject` | `List (Pair String Json)` |

`Data.Serialization.Json` exports one tagged number payload type,
shared by `JsonNumber` and `TokNumber`:

```ken
pub data JsonNumeric : Type where {
  JsonInt : Int → JsonNumeric;
  JsonFloat : Float → JsonNumeric
}
export JsonInt, JsonFloat
```

`JsonNumber (JsonInt n)` keeps the full exact `Int`, including integers
that binary64 cannot represent exactly. `JsonNumber (JsonFloat f)` holds
binary64 as supplied. There is no conversion or normalization between the
two cases, even for an integral-valued float. An old use of `JsonNumber n`
with `n : Int` becomes `JsonNumber (JsonInt n)`; the same applies to
`TokNumber`. Both branches use the existing primitive types.

An object is an ordered list of key/value pairs, not a map. Its keys,
strings and complete `JsonNumeric` payloads are **opaque** to the token
codec. The codec neither branches on the number tag nor reads the
`Int` or `Float` inside it. The `Json` constructors are still exported
from their owning package. The codec reuses the canonical `List`,
`Pair`, `Result` and `String` identities.

A raw `Float` payload is not a proof of finiteness. The token codec
preserves any supplied payload; it does not turn a NaN or infinity
into a JSON text value. The text conversion primitives
([18a §5.7.1][binary64-text]) refuse non-finite results on parsing and
non-finite inputs on rendering. Neither is called by this token codec.

[binary64-text]: ../10-kernel/18a-primitive-registry.md#571-string-and-binary64-text-conversions

### 1.2 Tokens, typed errors and decoding

The public token alphabet and public error type are ordinary Ken
inductives. A package client must be able to construct tokens and
inspect typed errors, so the constructors require **explicit exports**
in addition to the types (`../30-surface/33 §4.1`):

```ken
pub data JsonToken : Type where {
  TokNull : JsonToken;
  TokBool : Bool → JsonToken;
  TokNumber : JsonNumeric → JsonToken;
  TokString : String → JsonToken;
  TokArrayOpen : JsonToken;
  TokArrayClose : JsonToken;
  TokObjectOpen : JsonToken;
  TokObjectClose : JsonToken;
  TokKey : String → JsonToken
}
export TokNull, TokBool, TokNumber, TokString, TokArrayOpen,
  TokArrayClose, TokObjectOpen, TokObjectClose, TokKey

pub data JsonError : Type where {
  UnexpectedEnd : JsonError;
  UnexpectedToken : JsonToken → JsonError;
  MissingKey : JsonError;
  TrailingToken : JsonToken → JsonError
}
export UnexpectedEnd, UnexpectedToken, MissingKey, TrailingToken

pub fn json_encode (value : Json) : List JsonToken
pub fn json_decode (tokens : List JsonToken) : Result JsonError Json
```

`json_encode` is a nested structural fold over `Json` and its child
lists. A null, Boolean, number or string value encodes as its one
corresponding token. In particular, `JsonNumber n` encodes as
`TokNumber n`, and the decoder reconstructs `JsonNumber n` from that
token. It copies the entire payload unchanged. For `f : Float` with
value `2.5`, encoding `JsonNumber (JsonFloat f)` yields the singleton
`TokNumber (JsonFloat f)` and decoding returns the original value.
Truncating that payload to `2` violates the round trip.

An array encodes as `TokArrayOpen`, the encodings of its elements
**in list order**, then `TokArrayClose`. An object encodes as
`TokObjectOpen`, then for each member in list
order a `TokKey key` immediately followed by the value's encoding,
then `TokObjectClose`. A key is a `TokKey`, not a `TokString` value.
`TokArrayOpen`, `TokArrayClose`, `TokObjectOpen` and `TokObjectClose`
make comma and colon tokens unnecessary: structure determines where
separators would occur. Whitespace, separators, quoting and escaping
do not belong to this token alphabet. Section 2 specifies a separate
octet-level text codec; it does not translate through these tokens.

`json_decode` reads the token list **structurally**, maintaining a
private stack of array, object, and object-key-pending frames. An
array frame collects completed values; an object frame collects
completed key/value pairs; a key-pending frame holds the key until
its value completes. Collection appends to the accumulator rather
than prepending, so the decoder preserves **element order, member
order and duplicate object keys**. It does not silently discard,
merge or reject a repeated key. No map or string-equality operation
is part of the token codec.

A `TokKey` is accepted only where an object expects a member key;
before a root completes, a key token anywhere else returns
`Err (UnexpectedToken (TokKey key))`. An object value completed
without a preceding key returns `Err MissingKey`. The corresponding
close token completes an array or object frame; a close token with
no matching frame, the wrong kind of frame, or an object key still
awaiting its value returns `Err (UnexpectedToken token)`.
If the input ends before a complete root value **and no earlier error
has been reported**, decoding returns `Err UnexpectedEnd`; empty input
and an unfinished array are examples. Once a root value completes,
any unconsumed next token produces `Err (TrailingToken token)` rather
than accepting a prefix and ignoring the suffix. Error positions are
**not** part of `JsonError`.
The internal frame and step carriers are private implementation
machinery, not additional public interface types or trust entries.

### 1.3 Completion laws

`Data.Serialization.JsonCodec` must export **checked proof bodies**, not
postulates or proposed goals, for exactly these four laws. The
empty-input theorem is closed; the other three quantify over their
stated values or suffixes. `Equal` compares the displayed
`Result JsonError Json` values. The round trip holds for every value
of the full six-constructor carrier, including both number branches.
It returns the input value, not just one that compares equal under
some numeric test. No law premise inspects a number payload or
requires finiteness. The proofs use neither a float equality test nor
a conversion between `Int` and `Float` or between `String` and `Float`.
The trailing-input law holds for **every** first extra token and suffix:

```ken
pub theorem json_decode_encode (value : Json) :
  Equal (Result JsonError Json)
    (json_decode (json_encode value))
    (Ok JsonError Json value)

pub theorem json_decode_trailing
  (value : Json) (extra : JsonToken) (more : List JsonToken) :
  Equal (Result JsonError Json)
    (json_decode
      (list_append JsonToken (json_encode value)
        (Cons JsonToken extra more)))
    (Err JsonError Json (TrailingToken extra))

pub theorem json_decode_empty :
  Equal (Result JsonError Json)
    (json_decode (Nil JsonToken))
    (Err JsonError Json UnexpectedEnd)

pub theorem json_decode_stray_close (more : List JsonToken) :
  Equal (Result JsonError Json)
    (json_decode (Cons JsonToken TokArrayClose more))
    (Err JsonError Json (UnexpectedToken TokArrayClose))
```

`json_decode_trailing` lets a caller rely on refusal with the first
extra token carried in the typed error, regardless of the remaining
suffix. The empty and stray-close laws distinguish exhausted input
from an unmatched array close.
None of these statements asserts the correct error and position for
every malformed token sequence. Closed examples of each constructor
and malformed input test the exported operations, but do not replace
the generic proof obligations. In particular, checking only arrays
and objects with empty contents would not pin order or preservation
of nested values.

The original codec's D0 proof uses **bounded induction on the encoded
token list's length**, not an axiom about `String` or `Int` and not a
decoder runtime fuel. Its main internal lemma relates running an encoded
value followed by any suffix on any stack to completing that value
and resuming the suffix. The strict structural premise bounds
`TokNull :: json_encode value`; array and object item lemmas recurse
on their respective member lists with a smaller bound. The top-level
law chooses `Suc (token_count (json_encode value))`, using the
existing `Data.Collections.Derived` proofs of `list_append`
associativity and right identity, and `Core.Logic.Transport`'s
`cong`, `sym` and `trans`. These are proof dependencies and a
feasibility account, **not additional public laws**. The token
decoder's runtime recursion consumes one token per step. Unlike the
location-carrying `Capability.Parsing.Decoder`, token decoding uses no
cursor, `DecoderFuelExhausted`, `DecoderZeroProgress`, or location
premise. The existing `Json` carrier's `char_cursor_ops` export is
unchanged.

### 1.4 Trust, delivery and deferred scope

For the original integral-only token codec, Architect's D0 development
on base `d61591c10` checked the four generic proofs and positive and
negative scratch seeds, with no `axiom`, `primitive`, `postulate` or
`opaque` declarations in that development. The four targeted mutations
of the encoder or decoder and three
individually enabled negative seed goals were reported to reject.
These are **Architect-reported scratch results** from before the catalog
landing, not an executed shipped conformance suite, CI, or a measured
zero `trusted_base()` delta. This D0 is not evidence for the extended
carrier. Increment B must re-prove all four laws over that carrier with
no trusted assumptions for the codec and no change to the exact
`trusted_base()` identity set. B registers no primitive, kernel rule or
round-trip fact and does not depend on A's new primitive declarations.

Derivation of generic `Encode`/`Decode` classes is deferred; §1 is an
explicit `Json` token codec, not a derived class instance. Section 2
covers text on the octet plane without converting to or from `Json`.
The separate `String`/`Bytes` primitive contract remains in
`../30-surface/38 §1.5`; §1 does not replace it. Those facts are not
smuggled into a zero-trust token law: the existing
`string_to_list_char_retraction` is an axiom, the `ord_int_*` order
laws are axioms, and `bytes_decode_encode` is an axiom. This section
does not re-prove or import those facts as an unstated dependency.

The separate `JsonText` package is unchanged: it delivers number
spellings as `List Octet` and still refuses fractions and exponents.
There is no registered `List Octet → String` bridge. The host `Bytes`
views are `List UInt8 ↔ Bytes`, not that bridge. Accepting fractional
and exponent spellings there, bridging to `String` for `String.toFloat`,
and mapping between `JsonText` and `Json` belong to a follow-on.

Duplicate-key **rejection** is deferred. The token decoder instead
preserves ordered members, even repeated keys. There is no native
String-equality primitive here. A `DecEq String` instance exists, but
its comparison goes through `string_to_list_char` and its proof of
soundness depends on the axiom-backed string bijection; using it would
not prove this codec's zero-assumption claim. D0 also observed that
`eq_int x x` does not reduce for an open variable, so an Int-based
shortcut cannot supply a transparent comparison either.

Merkle hashing, protocol and supply-chain work coordinated with
Lane B, source/error positions, and a token truncation-prefix law are
outside §1. The token laws do not specify text parsing, complete
malformed-input classification, byte canonicality, or a second
equality on `Json` values.

## 2. Integral JSON text codec

### 2.1 Carrier and operations

`Data.Serialization.JsonText` is a sibling of `Data.Serialization.Json`
and `Data.Serialization.JsonCodec`, not a change to either. It uses
`Octet` from `Protocol.Encoding.Varint` ([73 §1.1](73-protocol-encoding.md)).
The first `kv_service` slice can use it on body octets carried by
`Protocol.Http1.Message`; the package performs no I/O. It neither uses
`JsonCodec` to parse text nor bridges the result to `Json`.

```ken
pub data JsonText : Type where {
  TextNull : JsonText;
  TextBool : Bool → JsonText;
  TextNumber : List Octet → JsonText;
  TextString : List Octet → JsonText;
  TextArray : List JsonText → JsonText;
  TextObject : List (Pair (List Octet) JsonText) → JsonText
}
export TextNull, TextBool, TextNumber, TextString, TextArray, TextObject

pub data TextError : Type where {
  TextIncomplete : TextError;
  TextUnexpected : Octet → TextError;
  TextFraction : TextError;
  TextExponent : TextError
}
export TextIncomplete, TextUnexpected, TextFraction, TextExponent

pub fn read (input : List Octet) : Result TextError (Pair JsonText (List Octet))
pub fn render (value : JsonText) : List Octet
```

A number leaf stores its integral spelling, including an optional `-`;
`0` and `-0` are distinct leaves. A string leaf and an object key store
unescaped octets, not `String`. A string may contain any octets; the
codec does not validate UTF-8 in unescaped input or caller-supplied
leaves. Objects retain member order and duplicate keys. Arrays retain
element order. The codec does not assign map semantics to keys.

### 2.2 Reading a prefix

The syntax is RFC 8259 JSON with integral-only numbers and the Unicode
escape and octet boundary below. `read` consumes leading whitespace and
one value, then returns the value and the exact remaining input. It
neither consumes trailing whitespace after the root value nor validates
that suffix. A client expecting a whole JSON body must separately check
that the remainder contains only JSON whitespace.

- Whitespace is exactly `0x20`, `0x09`, `0x0A` and `0x0D`. It is skipped
  before a value, before an object key, and between structural tokens
  (including before a separator or closing delimiter), not inside a
  literal, number, string escape or Unicode escape. Inside quoted text,
  an ordinary space is data and a raw tab, LF or CR is an error.
- The exact lowercase spellings `null`, `true` and `false` give
  `TextNull`, `TextBool True` and `TextBool False`. Any differing byte
  before completion is `TextUnexpected` with that byte. Completion at
  the root is immediate after the last literal byte, as for a closing
  quote, `]` or `}`. For example, `truex` leaves `x`; `[truex]` is an
  error because inside an array a separator or close must follow.
- Arrays and objects may be empty. Within an array, commas separate
  values. Within an object, each member starts with a quoted key,
  followed by `:` and a value; commas separate members. Neither permits
  a trailing comma. An unquoted key, misplaced delimiter or missing
  separator with input still present gives `TextUnexpected` carrying
  the offending octet.
- The integral grammar is an optional `-` followed by `0` or a digit in
  `1`–`9` followed by zero or more digits. A second digit immediately
  after a leading zero gives `TextUnexpected` with that digit, with or
  without a sign. After a valid digit, the number is complete only at
  EOF or when the next octet is not a digit. A `.` at that boundary
  gives `TextFraction`; `e` or `E` gives `TextExponent`, even if no
  suffix follows the marker. These errors apply at the root and inside
  a composite. The first other non-digit octet is not part of the
  number: at the root it begins the remainder; inside a composite it
  is processed as the next structural input. A bare `-` needs a digit;
  before any digit, a dot or exponent marker is merely unexpected.

Within quotes, `0x22` ends a string and `0x5C` introduces an escape. An
unescaped `0x00`–`0x1F` returns `TextUnexpected` with the raw control
octet. Other octets are copied literally. The same rules apply in a key
and in a string value. The short escapes expand as follows:

| Escape | Octet |
|---|---|
| `\"` | `0x22` |
| `\\` | `0x5C` |
| `\/` | `0x2F` |
| `\b` | `0x08` |
| `\f` | `0x0C` |
| `\n` | `0x0A` |
| `\r` | `0x0D` |
| `\t` | `0x09` |

`\u` takes exactly four hexadecimal digits, admitting either case for
`A`–`F`. A non-surrogate code unit expands to the shortest UTF-8 octet
sequence for its Unicode scalar. A high surrogate (`D800`–`DBFF`) must
be followed immediately by a second `\uXXXX` containing a low surrogate
(`DC00`–`DFFF`). Together they encode the scalar
`0x10000 + ((high − 0xD800) × 0x400) + (low − 0xDC00)` as four UTF-8
octets. These equations define octet values, not computations in
primitive `Int` or conversions to `Char`. For a scalar, take the shortest
of the 7-, 11-, 16- or 21-bit UTF-8 payload formats that fits:
`0xxxxxxx`, `110xxxxx 10xxxxxx`, `1110xxxx 10xxxxxx 10xxxxxx`, or
`11110xxx 10xxxxxx 10xxxxxx 10xxxxxx`. Fill the `x` positions from most
to least significant, padding on the left with zeroes when needed.

An unknown escape, a non-hex digit or a wrong byte in the required
second `\u` introducer gives `TextUnexpected` at that octet. After
four valid hex digits, an isolated low surrogate or a non-low code
unit in the required second escape gives `TextUnexpected` carrying
that code unit's fourth digit. RFC 8259's grammar can spell an unpaired
surrogate, but it denotes no Unicode scalar to encode; the codec
refuses it rather than substituting a replacement or inventing UTF-8.
This escaped-scalar rule does not validate unescaped multibyte sequences.

When no earlier error occurred, exhaustion before root completion gives
`TextIncomplete`: for example, empty input, a partial literal, a bare
minus, an open composite, or a cut inside a string, escape or surrogate
pair. EOF directly after a complete root integer succeeds. The error
type carries no location, partial value or recovery state. A private
frame stack and lexical mode suffice: each step consumes one octet or
returns. When one octet ends an inner number and also serves as the next
structural input, the same step handles both; it does not consume that
octet twice. There is no runtime fuel or streaming interface.

### 2.3 Rendering and the law domain

`render` emits compact text with no whitespace between tokens. It
spells the literals in lowercase, copies the number leaf verbatim, and
quotes every string and object key. In quotes it escapes `0x22` and
`0x5C`, uses `\b`, `\f`, `\n`, `\r`, `\t` for the corresponding five
controls above, and uses `\u00xx` (lowercase hex) for the other controls.
It copies all other octets verbatim, including `/`. Arrays and objects
emit brackets or braces with commas between entries and a colon between
each key and value. No member is sorted, dropped or merged. Rendering
need not preserve the source spelling of an escape or the whitespace
that originally surrounded a value. If the leaf octets are not valid
UTF-8, rendering makes no claim to have repaired or validated them.

The public Boolean predicates for the laws are structural:

```ken
pub fn text_well_formed (value : JsonText) : Bool
pub fn text_is_composite (value : JsonText) : Bool
pub fn text_suffix_ok (value : JsonText) (rest : List Octet) : Bool
```

- `text_well_formed` holds exactly when every number leaf satisfies the
  integral grammar in §2.2. Strings and keys need no additional test.
  The carrier is not refined: rendering an ill-formed number still
  copies its octets, but the result need not be JSON and has no
  round-trip guarantee.
- `text_is_composite` holds exactly for `TextArray` and `TextObject`.
- `text_suffix_ok` always holds except when `value` is `TextNumber` and
  `rest` starts with a digit, `.`, `e` or `E`. Digits extend the number
  or trigger leading-zero refusal; the other markers trigger the typed
  float refusals. `Nil` is an admissible remainder even for a number.
  No such restriction is needed when the number is inside an array or
  object: its closing syntax separates it from the suffix.

### 2.4 Completion laws

These public theorems need checked bodies at zero new trust. In the type
schemata below, `TextReadResult` abbreviates `Result TextError (Pair
JsonText (List Octet))`, and `ok_at value rest` and `err_at error` denote
its `Ok` pair and `Err` constructors. `dot`, `lower_e` and `upper_e`
stand for the structural octets `0x2E`, `0x65` and `0x45`. These are
notation, not extra public declarations. `list_append` is the operation
from `Data.Collections.Derived`.

`read_render` lets a client recover a rendered body without changing
its value or losing bytes from the following input.

```text
pub theorem read_render
    (value : JsonText) (rest : List Octet)
  : Equal Bool (text_well_formed value) True
    → Equal Bool (text_suffix_ok value rest) True
    → Equal TextReadResult
        (read (list_append Octet (render value) rest)) (ok_at value rest)
```

`read_render_incomplete_prefix` distinguishes a cut inside a rendered
array or object from a shorter complete value. `Cons Octet next post`
witnesses a nonempty missing suffix. The law does not cover a truncated
bare number such as `1` from `12`, which can already be a complete value.

```text
pub theorem read_render_incomplete_prefix
    (value : JsonText) (pre : List Octet) (next : Octet) (post : List Octet)
  : Equal Bool (text_well_formed value) True
    → Equal Bool (text_is_composite value) True
    → Equal (List Octet) (list_append Octet pre (Cons Octet next post))
        (render value)
    → Equal TextReadResult (read pre) (err_at TextIncomplete)
```

The three marker laws let a client distinguish unsupported numeric
syntax from a successful integral-prefix read. They classify the
marker itself, without inspecting the following octets.

```text
pub theorem read_refuses_fraction (spelling : List Octet) (tail : List Octet)
  : Equal Bool (text_well_formed (TextNumber spelling)) True
    → Equal TextReadResult
        (read (list_append Octet spelling (Cons Octet dot tail)))
        (err_at TextFraction)

pub theorem read_refuses_lower_exponent
    (spelling : List Octet) (tail : List Octet)
  : Equal Bool (text_well_formed (TextNumber spelling)) True
    → Equal TextReadResult
        (read (list_append Octet spelling (Cons Octet lower_e tail)))
        (err_at TextExponent)

pub theorem read_refuses_upper_exponent
    (spelling : List Octet) (tail : List Octet)
  : Equal Bool (text_well_formed (TextNumber spelling)) True
    → Equal TextReadResult
        (read (list_append Octet spelling (Cons Octet upper_e tail)))
        (err_at TextExponent)
```

### 2.5 Conformance and trust boundary

In addition to the three accepted AC-0 values (`{"k":1}`, a nested
array of objects with trailing input, and a string with an escaped
quote), check each of the following distinctions. These are behavioral
rows, not extra public laws. Use literal input octets and independently
stated expected leaves and remainders, not only `read (render value)`.

| Probe | Distinguishing result |
|---|---|
| Each JSON whitespace byte between tokens, with trailing whitespace | Parsed value; trailing whitespace remains. `0x0B` is not JSON whitespace. |
| `[null,true,false]` and a literal with its last byte missing or wrong | Three distinct values; incomplete on the cut, unexpected on the wrong byte. |
| `-0`, `-12`, `-`, `01`, `-01` | Keep both valid negative spellings; incomplete minus; unexpected second digit in each zero case. |
| `1.5`, `1e2`, `1E2`, and the same markers after a nested integer | Fraction and exponent refusals, not a truncated value, even when a marker ends the input. |
| `12,` versus `123,` | Exact number digits and remainder `,`; the extra digit is consumed. |
| Every strict prefix of `{"k":1}` and of a rendered array containing an escaped quote | Incomplete up to but excluding the complete input. |
| `{k:1}` and `[1,]` | Unexpected `k` and unexpected `]` respectively. |
| Each short escape, in turn in a value and a key | Exactly its octet above; raw slash is also accepted. |
| `\u0000`, `\u007F`, `\u0080`, `\u0800`, `\uD834\uDD1E` in quotes | Octets `00`, `7F`, `C2 80`, `E0 A0 80`, and `F0 9D 84 9E`. |
| Raw `0x00`–`0x1F` and their escaped forms | Refuse each raw control; read its escape back as the original octet. Independently check the writer emits each required escape. |
| Cut escape or pair, unknown escape, invalid hex, unpaired surrogate | Incomplete for the cut, unexpected for the other cases, with no replacement octets. |
| Duplicate keys with different values, and an escape in a key | Both pairs preserved in order, with the same escape rules as string values. |

Architect AC-0 (`evt_7yjh1s32yf11q`, adopted by `evt_63ve5ykg9t01w`)
reported a checked reduced development on `c5f9b4a2e`, including the
`{"k":1}` instance of `read_render` with open remainder, the nested
and escaped-quote instances, and the cut-string, fraction and unquoted
key refusals. It measured the exact `trusted_base()` identity set as
unchanged (114 to 114, injected-axiom control 115). Those results do not
establish the general laws, the added grammar rows, or a catalog
implementation, executed conformance suite or CI result.

The catalog package must measure its own unchanged trusted identity
set across load. Its proof bodies must use neither
`string_to_list_char_retraction` nor any `ord_int_*` axiom, even if
those identities occur in the import closure. The Unicode escape
arithmetic is on fixed-width structural bits or inductive naturals;
no proof about primitive `Int` or opaque `String` is a substitute.
New trusted facts, primitives or a carrier change are stops, not
ways to finish a law. UTF-8 validation, `Octet → Char`, `Json`-level
laws, and fractional and exponent numbers are deferred.
