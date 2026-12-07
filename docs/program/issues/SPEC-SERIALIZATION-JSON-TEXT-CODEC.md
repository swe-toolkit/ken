---
id: SPEC-SERIALIZATION-JSON-TEXT-CODEC
title: "kv_service cannot read or write a JSON body: Data.Serialization.JsonCodec maps Json to tokens, but no package reads JSON text from the bytes of a request or renders a Json value to bytes. Deliver a pure JSON text reader and writer over List Octet, through the token codec, with its laws, as the first kv_service slice's body dependency"
status: ready
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06: practical catalog briefing (docs/PRACTICAL-CATALOG-STEWARD-BRIEFING.md); layered roadmap row 'JSON text codec, then floating-point numbers (Data.Serialization)', driven by kv_service bodies (docs/program/06-catalog-campaign.md, Practical software program). L3b (Ergo) takes the catalog child, as with HTTP/1.1, so the endpoint does not wait behind Foundation's record-log chain. Steward-filed per COORDINATION section 2."
---

# JSON text on the byte plane

## Objective

`Data.Serialization` gains a JSON text package: a reader that takes
`List Octet` and returns a `Json` value plus the remaining input, or a
typed refusal, and a writer that renders a `Json` value to `List
Octet`. It goes through the landed token codec rather than beside it.
Client witness: the first `kv_service` slice, whose request and
response bodies are JSON carried by `Protocol.Http1.Message`.

**Amended** (Architect AC-0 `evt_7yjh1s32yf11q`, route (a) adopted
`evt_63ve5ykg9t01w`; binding over the paragraph above). Law 1 on the
`Json` carrier needs `string_to_list_char_retraction` and Int arithmetic
facts the catalog lacks, so the package is a text view with octet
leaves. `Data.Serialization.JsonText` carries `JsonText = TextNumber
(List Octet) | TextString (List Octet) | TextArray (List JsonText) |
TextObject (List (Pair (List Octet) JsonText))`. The reader is `read :
List Octet → Result TextError (Pair JsonText (List Octet))`, with
`TextError = TextIncomplete | TextUnexpected Octet | TextFraction |
TextExponent`; the writer is `render : JsonText → List Octet`. It does
not go through `JsonCodec`. `Json` is unchanged.

- Zero trust: `trusted_base()` 114 → 114, and no proof uses
  `string_to_list_char_retraction` or `ord_int_*`.
- AC-1 also rules whitespace, null, true and false, the minus sign,
  leading-zero refusal and the mandated escapes. Fraction and exponent
  are refused. UTF-8 validation is out of scope: a string leaf is octets.
- The Octet → Char bridge to `Json`, and any `Json`-level law, is a
  follow-on node when `kv_service` needs it. Laws over that bridge need
  new trusted facts and go to the operator.

## Fixed inputs (main `885a52777`)

- **The carrier and token codec are landed.** `Data.Serialization.Json`
  (six constructors, integral `JsonNumber`, object as ordered pair
  list) and `Data.Serialization.JsonCodec` (spec 71 section 1, four
  laws at zero trust). Spec 71 says explicitly that nothing there
  claims a JSON text parser.
- **The byte plane is `List Octet`** from `Protocol.Encoding.Varint`,
  the plane HTTP/1.1 bodies use (Architect AC-0 `evt_4vaptqadnbtgg`).
- **The hard input is the String leaf.** Keys and string payloads are
  `String`. Spec 71 section 1 notes that `DecEq String` goes through
  `string_to_list_char` and the axiom-backed string bijection. Reading
  octets into a `String` leaf, and rendering it back, must not rest on
  that bijection unless AC-0 shows the laws still hold without it.
- **Floats are a separate node.** `SPEC-JSON-FLOAT-NUMBERS` (L3)
  extends the carrier later. This node reads and writes integral
  numbers only, and refuses fraction and exponent spellings.

Treat anchors as perishable. If a fixed input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The spec section (the Spec author places it in chapter 71 or a sibling
and rules the module name), the CV seed, and the catalog package with
its laws proved. UTF-8 validation beyond what the String leaf needs,
escapes other than the JSON-mandated set, whitespace preservation and
streaming are out of scope. No kernel, surface, primitive or `Json`
carrier change.

Working hypothesis for the law list, which the Spec author and the
Architect may revise at AC-0:

1. a rendered value reads back as itself with the trailing input left
   over;
2. a strict prefix of a rendered composite value is refused as
   incomplete, never accepted as a shorter value;
3. a fraction or exponent number spelling is refused with a typed
   error, not truncated.

## Acceptance

- **AC-0 (D0, Architect, before spec text).** A checked development on
  the landed base: rc 0, no `Axiom`, and `trusted_base()` unchanged as
  an identity set. It rules the String-leaf route from `List Octet`,
  the reader's result type and the module home. It proves law 1 on a
  reduced value: an object with one string key and one integral
  number.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed whose accepted rows read `{"k":1}` and a nested
  array of objects followed by trailing input, and a string with an
  escaped quote. Refused twins: a body cut inside a string, `1.5`, and
  an unquoted key.

## Stop conditions

- Any law needs a new trusted fact or primitive, including leaning on
  the string bijection. That is TCB growth and returns to the operator.
- The String leaf cannot be built from octets without a carrier change.
  Stop and report; do not widen scope.

Checks: 3 fired: grepped catalog/, spec/50-stdlib/, examples/ and
conformance/ for a JSON text reader or writer; none (spec 71 line 218
disclaims one). 4 fired: the obligation "build a String leaf from List
Octet at zero trust" is not yet written in delivered vocabulary, so
AC-0 must write it before spec text.
