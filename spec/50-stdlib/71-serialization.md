# JSON serialization: tokens and text

> **Section 1:** The token codec `Data.Serialization.JsonCodec` is in the
> catalog with tagged integral and binary64 payloads
> (`SPEC-JSON-FLOAT-NUMBERS`, increment B). Section 1.4 describes the
> original codec's D0 evidence.
>
> **Sections 2–3: DRAFT v0 (SPEC-JSON-TEXT-FLOAT-BRIDGE).** The existing
> integral text codec is in the catalog. This increment specifies the
> extended number grammar and a separate number-leaf bridge. The new
> behavior and completion obligations are not catalog delivery or executed
> conformance. See §2.5 for the earlier scratch evidence.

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

The separate `JsonText` package stores number spellings as `List Octet`.
Section 2 admits fractions and exponents without converting those
spellings to numeric values. Section 3 specifies conversion of number
leaves only, separate from the token codec. Neither the host `Bytes`
views (`List UInt8 ↔ Bytes`) nor the number-leaf bridge supplies a
general `List Octet → String` conversion.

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

## 2. JSON text codec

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
  TextUnexpected : Octet → TextError
}
export TextIncomplete, TextUnexpected

pub fn read (input : List Octet) : Result TextError (Pair JsonText (List Octet))
pub fn render (value : JsonText) : List Octet
pub fn number_has_marker (spelling : List Octet) : Bool
pub fn ensure_fraction (spelling : List Octet) : List Octet
```

`TextFraction` and `TextExponent` retire. A number leaf stores its
complete spelling, including sign, fraction, exponent case and exponent
sign where present; `0` and `-0` are distinct leaves. The package does not
convert number leaves to `Int`, `Float` or `String`.

`number_has_marker` is `True` exactly when the list contains `.`, `e` or
`E` (`0x2E`, `0x65`, `0x45`). `ensure_fraction` returns its input unchanged
when it contains a marker, and otherwise appends the two ASCII octets
for `.0` (`0x2E 0x30`). Neither helper validates the spelling. In
particular, `read` and `render` do not call `ensure_fraction` to change
an input spelling.

A string leaf and an object key store unescaped octets, not `String`.
A string may contain any octets; the codec does not validate UTF-8 in
unescaped input or caller-supplied leaves. Objects retain member order
and duplicate keys. Arrays retain element order. The codec does not
assign map semantics to keys.

### 2.2 Reading a prefix

The syntax is RFC 8259 JSON, including its full number grammar, with the
Unicode escape and octet boundary below. `read` consumes leading
whitespace and one value, then returns the value and the exact remainder. It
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
- A number spelling matches the following grammar, where the spaces
  separate components and are not input bytes:

  ```text
  -? (0|[1-9][0-9]*) (\.[0-9]+)? ([eE][+-]?[0-9]+)?
  ```

  Only ASCII digits count. A digit immediately following the integer
  part `0` is unexpected, even with a leading minus. A decimal point needs at
  least one following digit. An exponent marker needs at least one
  exponent digit, with an optional sign immediately after the marker.
  A plus sign belongs to a number only in that exponent position.
- At the root or inside a composite, a digit, `.`, `e` or `E` after a
  complete numeric prefix is either a valid continuation or an error,
  never a delimiter. In particular a second decimal point, a decimal
  point after the exponent, or a second exponent marker is unexpected.
  Once a digit is required, EOF gives `TextIncomplete` and a present
  nondigit gives `TextUnexpected` carrying that octet. After a complete
  number, any other octet not consumed as part of the number starts
  the exact root remainder, or is processed as the next structural
  input inside a composite. A client expecting a whole body must still
  check the remainder. See §2.5 for the boundary rows.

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
pair. EOF directly after a complete root number succeeds. The error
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
  number grammar in §2.2. Strings and keys need no additional test.
  The carrier is not refined: rendering an ill-formed number still
  copies its octets, but the result need not be JSON and has no
  round-trip guarantee.
- `text_is_composite` holds exactly for `TextArray` and `TextObject`.
- `text_suffix_ok` always holds except when `value` is `TextNumber` and
  `rest` starts with a digit, `.`, `e` or `E`. Those octets can extend a
  number or cause a numeric syntax error rather than start a remainder.
  `Nil` is an admissible remainder even for a number.
  No such restriction is needed when the number is inside an array or
  object: its closing syntax separates it from the suffix.

### 2.4 Completion laws

These public theorems need checked bodies at zero new trust. In the type
schemata below, `TextReadResult` abbreviates `Result TextError (Pair
JsonText (List Octet))`, and `ok_at value rest` and `err_at error` denote
its `Ok` pair and `Err` constructors. These are notation, not extra
public declarations. `list_append` is the operation from
`Data.Collections.Derived`.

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

`ensure_fraction_marked` lets the reverse number bridge establish that
its output stays on the marked path (§3), without a Float or String fact.

```text
pub theorem ensure_fraction_marked (spelling : List Octet)
  : Equal Bool (number_has_marker (ensure_fraction spelling)) True
```

`read_refuses_fraction`, `read_refuses_lower_exponent` and
`read_refuses_upper_exponent` retire. A marker after an integer part is
not by itself an error under the extended grammar.

### 2.5 Conformance and trust boundary

In addition to the three accepted values from the integral codec's
AC-0 (`{"k":1}`, a nested array of objects with trailing input, and a
string with an escaped quote), check each of the following distinctions.
These are behavioral rows, not extra public laws. Use literal input
octets and independently stated expected leaves and remainders, not
only `read (render value)`.

| Probe | Distinguishing result |
|---|---|
| Each JSON whitespace byte between tokens, with trailing whitespace | Parsed value; trailing whitespace remains. `0x0B` is not JSON whitespace. |
| `[null,true,false]` and a literal with its last byte missing or wrong | Three distinct values; incomplete on the cut, unexpected on the wrong byte. |
| `-0`, `-12`, `-`, `01`, `-01` | Keep both valid negative spellings; incomplete minus; unexpected second digit in each zero case. |
| `1.5`, `-0.0`, `1E+2`, `[1e-3]` | Read the exact number spellings as leaves, with empty remainder; render each value byte-identically. |
| `1.5e0,` | Read the leaf `1.5e0` with exact remainder `,`. |
| `1.`, `1e`, `1E`, `1e+`, `1e-`, `1.5e` at EOF | `TextIncomplete`, not an accepted shorter number. |
| `1.x`, `1ex`, `1.e5` | `TextUnexpected` carrying `x`, `x`, `e`, respectively. |
| `.5`, `-.5`, `01.5` | `TextUnexpected` carrying `.`, `.`, `1`, respectively. |
| `1.5.3`, `1e5.`, `1e5e` | `TextUnexpected` carrying `.`, `.`, `e`, respectively. |
| `12,` versus `123,` | Exact number digits and remainder `,`; the extra digit is consumed. |
| Every strict prefix of `{"k":1}` and of a rendered array containing an escaped quote | Incomplete up to but excluding the complete input. |
| `{k:1}` and `[1,]` | Unexpected `k` and unexpected `]` respectively. |
| Each short escape, in turn in a value and a key | Exactly its octet above; raw slash is also accepted. |
| `\u0000`, `\u007F`, `\u0080`, `\u0800`, `\uD834\uDD1E` in quotes | Octets `00`, `7F`, `C2 80`, `E0 A0 80`, and `F0 9D 84 9E`. |
| Raw `0x00`–`0x1F` and their escaped forms | Refuse each raw control; read its escape back as the original octet. Independently check the writer emits each required escape. |
| Cut escape or pair, unknown escape, invalid hex, unpaired surrogate | Incomplete for the cut, unexpected for the other cases, with no replacement octets. |
| Duplicate keys with different values, and an escape in a key | Both pairs preserved in order, with the same escape rules as string values. |

For the original integral-only codec, Architect AC-0 (`evt_7yjh1s32yf11q`,
adopted by `evt_63ve5ykg9t01w`) reported a checked reduced development on
`c5f9b4a2e`, including the `{"k":1}` instance of `read_render` with open
remainder, the nested and escaped-quote instances, and the cut-string,
fraction and unquoted key refusals. It measured the exact
`trusted_base()` identity set as
unchanged (114 to 114, injected-axiom control 115). Those results do not
establish the general laws, the extended number grammar, or an executed
conformance suite or CI result. They predate the integral catalog codec
and do not establish delivery of this increment.

The catalog package must measure its own unchanged trusted identity
set across load. Its proof bodies must use neither
`string_to_list_char_retraction` nor any `ord_int_*` axiom, even if
those identities occur in the import closure. The Unicode escape
arithmetic is on fixed-width structural bits or inductive naturals;
no proof about primitive `Int`, `Float` or opaque `String` is a substitute.
New trusted facts, primitives or a carrier change are stops, not ways
 to finish a law. `JsonText` remains independent of `Json`, `Float` and
`String`. General octet-to-character conversion and UTF-8 validation
remain outside its contract; §3 uses a private ASCII view for numbers
only.

## 3. JSON number-leaf bridge

### 3.1 Module and operations

`Data.Serialization.JsonNumberText` uses `Data.Serialization.JsonText`,
`Data.Serialization.Json` and `Capability.Parsing.Numeric`. It converts
only the spelling carried by a `TextNumber` leaf. It does not walk any
JSON structure or convert a string leaf or object key. A caller that
converts structure does so separately. There is no whole-value
`JsonText` ↔ `Json` bridge or reverse renderer for `JsonInt` in this
increment. `Data.Serialization.JsonCodec` is unchanged.

```ken
pub data NumberError : Type where {
  NumberMalformed : NumberError;
  NumberNotFinite : NumberError
}
export NumberMalformed, NumberNotFinite

pub fn text_number_to_json (spelling : List Octet) : Result NumberError JsonNumeric
pub fn json_float_to_text (x : Float) : Result NumberError (List Octet)
```

`text_number_to_json` checks `text_well_formed (TextNumber spelling)`
first. The entire spelling, not just a prefix, must satisfy §2.2. On a
failed check it returns `Err NumberMalformed` without calling any
conversion primitive. Otherwise a private `number_chars` view converts
each octet to its corresponding ASCII character in order, using
`intToChar (octet_value o)` ([73 §1.1](73-protocol-encoding.md)). Failure
of that view gives `Err NumberMalformed`; it is not reachable for the
ASCII grammar accepted by the gate. The marker test then selects one
of two paths:

- Without a marker, reuse `parse_int_chars` on the character list,
  supplying its diagnostic locator. A successful parse returns
  `Ok (JsonInt n)` for the exact signed decimal
  integer `n`; a parser diagnostic maps to `Err NumberMalformed`.
  This path uses neither binary64 nor a local digit fold. It has no
  magnitude cutoff in the unbounded `Int` semantics of `35 §3.1`.
  The spelling `-0` maps to `JsonInt 0`; this does not change the
  distinction between `0` and `-0` in `JsonText`.
- With a marker, assemble the characters with `list_char_to_string`
  and call `string_to_float` ([18a §5.7.1][binary64-text]). `Some x`
  gives `Ok (JsonFloat x)` and `None` gives `Err NumberNotFinite`.
  A marked spelling uses this path even if its value is integral.
  Overflow refuses; finite underflow uses the primitive's result,
  including signed zero when applicable.

`json_float_to_text` calls `float_to_string` ([18a §5.7.1][binary64-text]).
`None` gives `Err NumberNotFinite`, including for NaN and infinities.
For `Some str`, use `string_to_list_char` and the private `ascii_octets`
view. The view preserves order: for each character, its `charToInt`
code must be in `0..127`. It maps that code to bits 0 through 6 by seven
successive remainder and division steps by 2 from least significant
bit upward, with bit 7 `False`. A code outside that range makes the view
fail and the bridge return `Err NumberMalformed`; the printer contract
rules out that case. Both character views remain private to the number
bridge; `intToChar` and `charToInt` come from
`Core.Classes.LawfulClasses`.

Apply `ensure_fraction` to the printer's octets, then check
`text_well_formed (TextNumber spelling)` on the resulting spelling.
Return `Ok spelling` only if that check succeeds; otherwise return
`Err NumberMalformed`. The added `.0` keeps an integral-looking printer
result on the marked path, including `2` → `2.0` and `-0` → `-0.0`.
A printer spelling that already has a marker is unchanged. This is a
statement about the output spelling and tag selection, not equality of
Float values after re-bridging.

### 3.2 Completion laws

The bridge owes the following public theorems. `NumberRead` abbreviates
`Result NumberError JsonNumeric` and `NumberWrite` abbreviates
`Result NumberError (List Octet)` in these type schemata. The first law
lets a caller rely on rejecting malformed spellings at the gate. The
next two justify choosing a consumer by marker class, without comparing
numeric payloads. The last lets a caller use a successful reverse
output as a well-formed, marked number leaf.

```text
pub theorem text_number_to_json_malformed (s : List Octet)
  : Equal Bool (text_well_formed (TextNumber s)) False
    → Equal NumberRead (text_number_to_json s) (Err NumberMalformed)

pub theorem text_number_to_json_marked (s : List Octet) (n : Int)
  : Equal Bool (number_has_marker s) True
    → Not (Equal NumberRead (text_number_to_json s) (Ok (JsonInt n)))

pub theorem text_number_to_json_unmarked (s : List Octet) (x : Float)
  : Equal Bool (number_has_marker s) False
    → Not (Equal NumberRead (text_number_to_json s) (Ok (JsonFloat x)))

pub theorem json_float_to_text_spelling (x : Float) (s : List Octet)
  : Equal NumberWrite (json_float_to_text x) (Ok s)
    → And (Equal Bool (text_well_formed (TextNumber s)) True)
          (Equal Bool (number_has_marker s) True)
```

These laws and `ensure_fraction_marked` (§2.4) are structural. The
catalog must check them with the exact trusted identity set unchanged
and no trusted premise about primitive `Float` or `String`. The bridge
uses the existing conversion primitives but registers no round-trip
fact. It promises neither preservation of a Float payload under
print-then-parse nor a bijection between the carriers. A proof needing
another trusted entry or a primitive Float or String fact is a stop,
not permission to weaken the laws.

### 3.3 Behavioral rows and client boundary

These are requirements, not executed catalog or conformance results.
The reader in §2 can retain a well-formed spelling even when its marked
numeric conversion would overflow.

| Probe | Required behavior |
|---|---|
| `text_number_to_json` on `2.5` | The conforming result is `Ok (JsonFloat 2.5)`, which a caller can wrap in `JsonNumber`. A twin that returns `Ok (JsonInt 2)` is nonconforming: it violates `text_number_to_json_marked`. |
| `text_number_to_json` on `9007199254740993` | `Ok (JsonInt 9007199254740993)` exactly, not a rounded binary64 value. |
| `text_number_to_json` on `-0` | `Ok (JsonInt 0)`. |
| `text_number_to_json` on `1e400` | `Err NumberNotFinite`, not `NumberMalformed` and never a JSON number. |
| `text_number_to_json` on `1.` | `Err NumberMalformed`, unlike the prefix reader's `TextIncomplete` at EOF. |
| `json_float_to_text` on `2.0` and negative zero | `Ok` with `2.0` and `-0.0`, respectively. A verbatim printer result of `2` or `-0` would fail the marked-spelling requirement. |
| `json_float_to_text` on NaN or either infinity | `Err NumberNotFinite`. |

The integer acceptance rows stay within signed 64-bit range. They do
not measure or change any evaluator limit, and the exact integer
semantics are not bounded by the example values.

The interpreter witness is `kv_service` accepting a body holding `2.5`
and returning it unchanged on the next read. The service stores
`JsonText`; this witness exercises §2's grammar and spelling retention,
not a conversion to `JsonFloat`. The `replacement` version field still
requires an unmarked, nonnegative integer spelling: in addition to the
existing sign check, require `number_has_marker = False`. A fractional
or exponent version is a bad request, not a version conflict.

## 4. Typed JSON object bodies

> **Status: DRAFT v0 (SPEC-DATA-JSON-BODY-DECODE).** Section 4.4 records
> the checked scratch evidence. Catalog delivery and client migration
> are separate.

`Data.Serialization.JsonMembers` lives at
`catalog/packages/Data/Serialization/JsonMembers.ken.md`, beside
`JsonText`. It decodes a complete body into named object members with
presence and shape requirements. It uses the structural octets and
`JsonText` values of §2. It does not use `Application.Input.Schema`:
that interface describes command-line and configuration inputs with
`String` names and different shapes. The decoder chooses no HTTP status.

### 4.1 Public types and operation

```ken
pub data MemberPresence = MemberRequired | MemberOptional

export MemberRequired, MemberOptional

pub data MemberShape =
  ShapeAny
  | ShapeNatural
  | ShapeNumber
  | ShapeString
  | ShapeBool
  | ShapeArray
  | ShapeObject

export ShapeAny, ShapeNatural, ShapeNumber, ShapeString, ShapeBool,
  ShapeArray, ShapeObject

pub data MemberSpec = MkMemberSpec (List Octet) MemberPresence MemberShape

export MkMemberSpec

pub data Decoded = Present JsonText | Absent

export Present, Absent

pub data BodyRefusal =
  BodyMalformed TextError
  | BodyTrailing
  | BodyNotObject
  | MemberUndeclared (List Octet)
  | MemberDuplicate (List Octet)
  | MemberMissing (List Octet)
  | MemberWrongShape (List Octet)

export BodyMalformed, BodyTrailing, BodyNotObject, MemberUndeclared,
  MemberDuplicate, MemberMissing, MemberWrongShape

pub const Decoding : Type = Result BodyRefusal (List Decoded)

pub fn decode_body (specs : List MemberSpec) (input : List Octet) : Decoding
```

A declaration gives a name, presence and shape, in that order. On success,
`decode_body` returns one `Decoded` per declaration in declaration order,
regardless of object member order. `Present v` retains the original
`JsonText` member value; `Absent` is reserved for an optional member with
no occurrence. A present `TextNull` is not absence.

`ShapeAny` accepts any `JsonText` value. `ShapeNumber`, `ShapeString`,
`ShapeBool`, `ShapeArray` and `ShapeObject` select the respective
`TextNumber`, `TextString`, `TextBool`, `TextArray` and `TextObject`
constructors. These are tests of the member's outer shape, not recursive
schemas. `ShapeNatural` selects a `TextNumber` with a nonempty spelling,
no leading minus, and no number marker (`.`, `e` or `E`; §2). Since `read`
has already checked the number grammar, this is an unsigned integral
spelling. It accepts `0` but refuses `-0`, `1.0` and `1e0`. Neither number
shape converts or narrows the spelling to a numeric carrier.

### 4.2 Refusal order

The first applicable refusal in this sequence is returned as `Err`:

1. Apply `JsonText.read`. If it returns `Err t`, return `BodyMalformed t`
   with that same `TextError`.
2. If the remainder is not blank (empty or entirely JSON whitespace),
   return `BodyTrailing` before testing the value's shape.
3. If the value is not `TextObject`, return `BodyNotObject`.
4. Scan the object's members in document order. If a member's name has
   no declaration, return `MemberUndeclared` with the first such name.
5. Process declarations in declaration order. For each name, no
   occurrence gives `MemberMissing` if required and `Absent` otherwise.
   Two or more occurrences give `MemberDuplicate` regardless of shape.
   Exactly one occurrence gives `MemberWrongShape` if its value fails
   the shape test, and `Present` of the unchanged value otherwise. A
   member-level refusal carries the offending name.

Names compare by equality of the decoded name octets, not the key's source
spelling or a case-folded form. Thus `"a"` and `"\u0061"` name the same
member. Duplicate object members are not collapsed to the first or last
value. A duplicated undeclared name yields `MemberUndeclared`, not
`MemberDuplicate`, because the undeclared-member check precedes the
per-declaration checks.

### 4.3 Completion laws

The following predicates are public law vocabulary. `Member` below
abbreviates `Pair (List Octet) JsonText`, the member type of `TextObject`;
it is not an additional export. `IsTrue` comes from
`Core.Classes.LawfulClasses`. The propositions below use conjunction in
the form `(x : P) × Q`.

```ken
const Member : Type = Pair (List Octet) JsonText

pub fn json_blank (rest : List Octet) : Bool

pub fn all_declared (specs : List MemberSpec) (ms : List Member) : Omega

pub fn agree (ms : List Member) (specs : List MemberSpec)
      (ds : List Decoded) : Omega

pub fn body_law (specs : List MemberSpec) (input : List Octet)
      (r : Decoding) : Omega
```

- `json_blank` is `True` on `Nil`. At `Cons o tail`, it is
  `json_blank tail` if `JsonText.is_white o` is `True` (SPACE, TAB, LF
  or CR), and `False` otherwise.
- `all_declared specs ms` is `Top` on an empty member list. At each
  member it conjoins `IsTrue` of the name having a declaration with
  `all_declared` of the rest.
- `agree ms specs ds` is `Top` on two empty lists and `Bottom` if
  exactly one list is empty. With two heads it conjoins the following
  agreement of the heads with `agree` of the two tails. A `Present v`
  requires exactly one occurrence of the declaration's name, equality
  of that member's value to `v`, and `IsTrue` of the shape test on `v`.
  An `Absent` requires no occurrence and equality of the declaration's
  presence to `MemberOptional`.
- `body_law specs input r` is defined by the result of `read input`.
  On `Err t`, it is equality of `r` to `Err (BodyMalformed t)`. On a
  successful read with a nonblank remainder, it is equality of `r` to
  `Err BodyTrailing`. With a blank remainder and a non-object, it is
  equality of `r` to `Err BodyNotObject`. With a blank remainder and an
  object `ms`, it has these cases on `r`:
  - `Ok ds`: `all_declared specs ms` conjoined with `agree ms specs ds`.
  - `Err (MemberUndeclared k)`: `k` occurs and the name has no
    declaration.
  - `Err (MemberDuplicate k)`: `k` occurs at least twice and is declared.
  - `Err (MemberMissing k)`: `k` does not occur and a declaration
    requires it.
  - `Err (MemberWrongShape k)`: exactly one `k` occurs and a declaration
    for `k` rejects that value's shape.
  - `Err` with any body-level refusal: `Bottom`.

`decode_body_sound` lets callers rely on the decoded values or the fault
named by the refusal. The refusal order is specified in §4.2; the object
branch of `body_law` characterizes the fault, not its order.
`decode_body_complete` lets callers establish success with a particular
list `ds` from a checked whole-document object and agreement with its
declarations. Both laws need checked public bodies with no change to
the exact trusted identity set.

```ken
pub theorem decode_body_sound
      (specs : List MemberSpec) (input : List Octet)
    : body_law specs input (decode_body specs input)

pub theorem decode_body_complete
      (specs : List MemberSpec)
      (input : List Octet)
      (ms : List Member)
      (rest : List Octet)
      (ds : List Decoded)
      (parsed : Equal
        (Result TextError (Pair JsonText (List Octet)))
        (read input)
        (Ok
          TextError
          (Pair JsonText (List Octet))
          (mk_pair JsonText (List Octet) (TextObject ms) rest)))
      (blank : IsTrue (json_blank rest))
      (a : all_declared specs ms)
      (g : agree ms specs ds)
    : Equal Decoding (decode_body specs input) (Ok BodyRefusal (List Decoded) ds)
```

### 4.4 Witnesses and client boundary

For the following rows, declare `a` as required `ShapeNatural` and `b`
as optional `ShapeAny`, in that order. Inputs are literal octets. In
results, `Present 1` abbreviates `Present` of the `TextNumber` spelling
`1`. The first nine rows are the AC-0 witnesses; the remaining rows
separate competing outcomes under the same declarations.

| Body | Required result |
|---|---|
| `{"a":1}` | `Ok [Present 1, Absent]` |
| `{"b":1,"a":1}` | `Ok [Present 1, Present 1]` |
| `{"b":1}` | `Err (MemberMissing a)` |
| `{"a":1,"a":1}` | `Err (MemberDuplicate a)` |
| `{"a":1,"x":1}` | `Err (MemberUndeclared x)` |
| `{"a":-1}` | `Err (MemberWrongShape a)` |
| `{"a":1}x` | `Err BodyTrailing` |
| `1` | `Err BodyNotObject` |
| `{"a":` | `Err (BodyMalformed TextIncomplete)` |
| `{k:1}` | `Err (BodyMalformed (TextUnexpected k))`, with the offending octet `k` (`0x6B`), not `TextIncomplete`. |
| `{"b":null,"a":0}` followed by SPACE, TAB, LF and CR | `Ok [Present 0, Present TextNull]`, not document order or absence. |
| `{"a":1}` followed by vertical tab (`0x0B`) | `Err BodyTrailing`, not blank. |
| `1 x` | `Err BodyTrailing`, not `BodyNotObject`. |
| `{"a":1,"\u0061":-1}` | `Err (MemberDuplicate a)` despite different key spelling and a wrong shape. |
| `{"y":0,"x":1,"y":2}` | `Err (MemberUndeclared y)`, before a missing `a` and from the first undeclared member. |
| `{"b":1,"b":2}` | `Err (MemberMissing a)`, before the later declaration's duplicate. |
| `{"a":-0}`, `{"a":1.0}`, `{"a":1e0}` | `Err (MemberWrongShape a)` in each case. |

For each body below, use a single required declaration for `v`. Try
`ShapeAny` and each of `ShapeNumber`, `ShapeString`, `ShapeBool`,
`ShapeArray` and `ShapeObject`. `ShapeAny` and the specialized shape
listed in the row must return `Ok [Present value]` with the indicated
value unchanged. Every other shape in this matrix must return
`Err (MemberWrongShape v)` with the name octets for `v`.

| Body | Value carried by `Present` | Specialized shape that accepts |
|---|---|---|
| `{"v":null}` | `TextNull` | None |
| `{"v":-1.5e0}` | `TextNumber` with the exact spelling `-1.5e0` | `ShapeNumber` |
| `{"v":"s"}` | `TextString` containing the octet `s` | `ShapeString` |
| `{"v":true}` | `TextBool True` | `ShapeBool` |
| `{"v":[null]}` | `TextArray` containing only `TextNull` | `ShapeArray` |
| `{"v":{"n":false}}` | `TextObject` with one member, name `n` and value `TextBool False` | `ShapeObject` |

For `kv_service` PUT bodies, declare `replace` as required `ShapeNatural`
and `value` as required `ShapeAny`, in that order. The request member is
`replace`, not the response's `version`. The application maps a decoder
refusal to `BadRequest` and retains its own version and status policy.

Architect AC-0 (`evt_59bqphqjpq07s`, corrected by `evt_6e4avjk26f68d`)
reported a checked development on `2c0027504` at
`681f73dbc:design/json-body-decode/JsonMembers-D0.ken`. It checked both
law bodies and the nine witnesses using only landed imports, with no
new axiom, postulate, primitive or hole. It is scratch evidence, not a
check of the public catalog module or an executed conformance seed.

### 4.5 Encoding a body

> **Status: DRAFT v0 (SPEC-DATA-JSON-BODY-ENCODE).** This subsection
> specifies the encoder and its completion laws. The development
> described below is scratch evidence, not catalog delivery.

`Data.Serialization.JsonMembers` uses the same declarations and
`Decoded` values for encoding and decoding. There is no separate
response value carrier.

```ken
pub fn encode_body (specs : List MemberSpec) (values : List Decoded) : List Octet
pub fn value_fits (shape : MemberShape) (v : JsonText) : Bool
pub fn fits (specs : List MemberSpec) (values : List Decoded) : Bool
pub fn distinct_names (specs : List MemberSpec) : Bool

pub fn natural_digits (n : Nat) : List Octet
pub fn natural_value (n : Nat) : JsonText
pub fn digits_value (ds : List Octet) : Nat
```

`encode_body` pairs the declarations and values from the front, stopping
when either list ends. For each pair, `Present v` contributes the member
with the declared name and unchanged value `v`; `Absent` contributes no
member, not a member with value `TextNull`. The members stay in declaration
order. The result is `JsonText.render` (§2.3) of `TextObject` with just
those members. With no members it renders `{}`.

Encoding is total. It does not validate shapes or requiredness, and it
does not collapse duplicate names. Outside the round-trip premises below,
encoding still returns octets; neither valid text nor successful decoding
is promised. In particular, `render` can copy an ill-formed number spelling.

- `value_fits shape v` is `True` exactly when both `text_well_formed v`
  (§2.3) and the shape test (§4.1) are `True`. A matching outer shape
  alone does not suffice.
- `fits specs values` is `True` exactly when the lists have equal
  length, each `Present v` passes `value_fits` for its declaration's
  shape, and each `Absent` is paired with `MemberOptional`. The two
  empty lists fit.
- `distinct_names specs` is `True` exactly when no two declarations
  have equal name octet lists. This tests the whole declaration list,
  including declarations paired with `Absent`. It is independent of `fits`.

`natural_digits n` gives the canonical unsigned ASCII decimal spelling
of the natural `n`, most significant digit first: `0` for zero, and no
leading zero for a positive number. It emits no sign, fraction or exponent.
`natural_value n` is `TextNumber (natural_digits n)`.

`digits_value` reads the decimal digit values left to right. Start with
`Zero`; for each octet, multiply the running value by ten and add the
unsigned value of that octet's low four bits. This gives the decimal value
on ASCII digits. The operation is total, including `Zero` on an empty
list, and does not validate that its input consists of digit octets.

#### Completion laws

The following public theorems need checked bodies with no change to the
exact trusted identity set. `IsTrue` is the predicate from
`Core.Classes.LawfulClasses`.

1. `encode_body_round_trip` lets an endpoint recover the exact positional
   values it encoded, including absent slots. The law assumes both distinct
   names and fitting values; the encoder does not enforce them.
2. `natural_fits` lets a caller fill a `ShapeNatural` slot from a `Nat`:
   the generated number is both well formed and of that shape.
3. `natural_digits_value` guarantees that the spelling preserves the
   input natural, not just that it is accepted as a natural spelling.
   Together with `natural_fits`, this rules out writing non-digit octets
   with matching low bits or writing a fixed valid number for every input.

```ken
pub theorem encode_body_round_trip
      (specs : List MemberSpec)
      (values : List Decoded)
      (distinct : IsTrue (distinct_names specs))
      (fitting : IsTrue (fits specs values))
    : Equal Decoding
        (decode_body specs (encode_body specs values))
        (Ok BodyRefusal (List Decoded) values)

pub theorem natural_fits (n : Nat)
  : IsTrue (value_fits ShapeNatural (natural_value n))

pub theorem natural_digits_value (n : Nat)
  : Equal Nat (digits_value (natural_digits n)) n
```

#### Behavioral witnesses and evidence

Compare encoded octets directly as well as checking round trips. Decoding
alone can miss reordered members because it returns values in declaration
order. The following are requirements, not executed conformance results.

| Probe | Required behavior |
|---|---|
| `natural_digits` at 0, 9, 10, 12 and 100 | Literal octets `0`, `9`, `10`, `12` and `100` respectively. |
| `digits_value (natural_digits 100)` | The natural 100. In particular, a constant-`0` spelling is accepted as a natural but fails this value observation. |
| `digits_value` on `[]` and on `[0x31, 0x3A]` | `Zero` and the natural 20, respectively. The latter uses low-bit values 1 and 10; it is not a validation result. |
| Required `a: ShapeNatural`, optional `b: ShapeAny`; values `[Present (natural_value 12), Absent]` | Exact octets `{"a":12}`, not a member `b` with `null`. |
| In order, required `z: ShapeNatural`, optional `m: ShapeAny`, required `a: ShapeAny`; values `[Present (natural_value 12), Absent, Present TextNull]` | Exact octets `{"z":12,"a":null}`. Decoding with the same declarations returns those three slots, not a present `null` at `m`. |
| Required `a: ShapeAny` with `Absent`, or no values | `fits` is `False` in each case; `encode_body` still emits `{}`. |
| No declarations with `[Present TextNull]` | `fits` is `False`; the unpaired value emits no member. |
| Required `a: ShapeNatural`, value `Present TextNull` | Shape mismatch makes `fits` `False`; encoding still emits `{"a":null}`. |
| `value_fits ShapeAny` on `TextNumber` with spelling `01` | `False` even though the outer shape passes. |
| Two declarations named `a`, both optional `ShapeAny`, paired with `[Absent, Absent]` | `fits` is `True` but `distinct_names` is `False`; the round-trip law does not apply. |
| The same duplicate declarations paired with `[Present TextNull, Present (natural_value 12)]` | Exact octets `{"a":null,"a":12}`; encoding neither refuses nor collapses the duplicate. |

The empty pair has `fits [] [] = True` and encodes to `{}`.
`distinct_names` returns `True` for `[]` and for declarations named `a`
then `ab`: sharing a prefix is not equality. A required `a: ShapeNatural`
and an optional `b: ShapeAny` fit `[Present (natural_value 12), Absent]`.

For each value below, call `value_fits` with each of the seven shapes in
§4.1. The result is `True` exactly for the shapes listed in the row and
`False` for all the others. Number and string arguments denote octet
lists, not host numbers or strings.

| Value | Shapes for which `value_fits` is `True` |
|---|---|
| `TextNull` | `ShapeAny` |
| `TextNumber` with spelling `12` | `ShapeAny`, `ShapeNumber`, `ShapeNatural` |
| `TextNumber` with spelling `-1.5e0` | `ShapeAny`, `ShapeNumber` |
| `TextString` containing octet `s` | `ShapeAny`, `ShapeString` |
| `TextBool True` | `ShapeAny`, `ShapeBool` |
| `TextArray` containing only `TextNull` | `ShapeAny`, `ShapeArray` |
| `TextObject` with one member, name `n` and value `TextBool False` | `ShapeAny`, `ShapeObject` |
| `TextArray` containing only a `TextNumber` spelled `01` | None, including `ShapeAny` and `ShapeArray` |

Also call `fits` directly for every shape/value pair in the table, with
one declaration `[MkMemberSpec a presence shape]` and one value
`[Present v]`. Here `a` is the one-octet name `[0x61]`. Try both
`MemberRequired` and `MemberOptional`: expect `True` exactly where the
row lists the shape and `False` otherwise. Use the table as the expected
result, not a call to `value_fits`. In particular, `Present TextNull`
against each specialized shape is a mismatch control. For the same
single declaration of each shape, `[Absent]` gives `True` with
`MemberOptional` and `False` with `MemberRequired`.

For the exact-output rows below, use one required declaration named `a`
with `ShapeAny` and encode `[Present v]`. The expected octets include the
whole body. Construct the number with spelling `01` directly rather than
trying to read it from JSON text.

| `v` | Exact octets from `encode_body` |
|---|---|
| `TextNumber` with spelling `01` | `{"a":01}` even though `fits` is `False` |
| `TextString` with octets `[0x22, 0x2F, 0x0A]` (quote, slash, LF) | `{"a":"\"/\n"}` (with the two literal backslashes shown) |
| `TextBool False` | `{"a":false}` |
| `TextArray` with `TextBool True` then a `TextNumber` spelled `1E+2` | `{"a":[true,1E+2]}` |
| `TextObject` with member `z` equal to `TextBool False`, then member `b` equal to `TextNull` | `{"a":{"z":false,"b":null}}` |

Architect AC-0 (`evt_g71bm0ratj6q`) reports a check with rc 0 on
`1fb134288` for the scratch module at
`bf47eb579:ac0/SPEC-DATA-JSON-BODY-ENCODE/JsonMembers.checked.ken.md`.
It checked all three law bodies and the closed natural and encoder
witnesses without a new axiom, postulate or hole. The constant-`0`
mutation kept `natural_fits` but was rejected at `natural_digits_value`.
This does not check the catalog increment, client migration, or a
conformance seed on the later Spec base.
