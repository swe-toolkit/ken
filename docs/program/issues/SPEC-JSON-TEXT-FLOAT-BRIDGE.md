---
id: SPEC-JSON-TEXT-FLOAT-BRIDGE
title: "JsonText refuses 1.5 and 1e2, and nothing maps a JsonText value to a Json value, so a kv_service body or a configuration file with a fractional number cannot be read. Admit RFC 8259 fractional and exponent spellings in JsonText and add the JsonText-to-Json bridge over the landed binary64 text primitives"
status: ready
owner: spec
size: L
tier: T1
gate: architect
depends_on: [SPEC-JSON-FLOAT-NUMBERS, SPEC-SERIALIZATION-JSON-TEXT-CODEC]
blocks: []
github: null
origin: "Operator 2026-12-06: \"we do need to support full floating point in JSON ... take the platform's text to float and float to text capabilities as axiomatic.\" The follow-on named in spec/50-stdlib/71-serialization.md section 1 (JsonText fractions, the String bridge, and the JsonText/Json mapping). L3 Foundation roadmap row 'JSON text codec, then floating-point numbers'. Steward-filed per COORDINATION section 2."
---

# Fractional JSON text, bridged to Json

## Objective

`Data.Serialization.JsonText` reads and renders the full RFC 8259 number
grammar, and a new bridge maps a well-formed `JsonText` value to `Json`
(integral spellings to `JsonInt`, fractional or exponent spellings to
`JsonFloat` through `string_to_float`) and back (through
`float_to_string`). Client witness: `examples/kv_service` accepts a body
holding `2.5` and returns it unchanged in the next read.

## Settled inputs (main `212f7e796`)

- **Conversions are landed.** `string_to_float : String → Option Float`
  and `float_to_string : Float → Option String` (spec 18a §5.7.1, main
  `cd9dac438`) accept exactly the RFC 8259 number grammar. No round-trip
  fact is registered (`binary64_text_trust.rs`).
- **The carrier is landed.** `Json` numbers are `JsonNumber (JsonInt n)`
  or `JsonNumber (JsonFloat x)` (`Json.ken.md:55`, main `13262b9c7`).
- **JsonText refuses today.** `TextFraction` and `TextExponent`, with the
  theorems `read_refuses_fraction`, `read_refuses_lower_exponent` and
  `read_refuses_upper_exponent` (`JsonText.ken.md:1459-1475`).
- **The String bridge exists in pieces.** `list_char_to_string` is
  registered (`prelude.rs:1958`). A number spelling is ASCII, so an
  `Octet → Char` map on that alphabet is ordinary Ken.
- **Trust.** The operator's 2026-12-06 ruling authorizes, at most, one
  round-trip fact for finite floats (`parse (show f)` gives `f`). Any
  other trusted entry returns to the operator.
- **Consumers of the refusal:** `cat_serialization_json_text.rs:240,506`,
  `conformance/stdlib/serialization/seed-json-text.md`,
  `examples/kv_service` with `crates/ken-cli/tests/cat_kv_service_memory.rs`.
- **Ring.** Foundation (L3).

Anchors are perishable. If one is false on the landed base, stop and
report it.

## Acceptance

- **AC-0 (Architect, before spec text).** Rules the bridge's names and
  result types, whether integral spellings outside binary64 stay exact,
  whether the round-trip fact is registered, and the fate of the three
  refusal theorems and `TextFraction`/`TextExponent`.
- **AC-1.** `read_render` stays proved at zero trust over the extended
  grammar. Rows: `1.5`, `-0.0`, `1E+2` and `[1e-3]` read and render
  byte-identically. `1.`, `.5`, `1e` and `01.5` are refused.
- **AC-2.** The bridge maps `2.5` to `JsonNumber (JsonFloat 2.5)` and
  `9007199254740993` to `JsonNumber (JsonInt 9007199254740993)`.
  `1e400` gets the ruled refusal, never a JSON number. Refused twin: a
  bridge that sends `2.5` to `JsonInt 2`.
- **AC-3.** The `kv_service` witness above, on the interpreter.

## Stop conditions

- A trusted entry beyond the one authorized round-trip fact is needed.
- A JsonText law needs a premise about primitive `Float` or `String`.

Checks: 3 fired: grepped catalog/, crates/*/tests, crates/*/src/r_layer_tests,
examples/, conformance/ and library/ for `JsonText`, `TextFraction` and
`TextExponent`; the four consumers above. 4 fired: both conversions and
`list_char_to_string` are registered on main; no round-trip fact is.
