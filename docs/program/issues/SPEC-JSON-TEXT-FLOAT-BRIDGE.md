---
id: SPEC-JSON-TEXT-FLOAT-BRIDGE
title: "JsonText refuses 1.5 and 1e2, and nothing maps a JsonText value to a Json value, so a kv_service body or a configuration file with a fractional number cannot be read. Admit RFC 8259 fractional and exponent spellings in JsonText and add the JsonText-to-Json bridge over the landed binary64 text primitives"
status: merged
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
  `1e400` gives `Err NumberNotFinite`, never a JSON number. Refused twin: a
  bridge that sends `2.5` to `JsonInt 2`.
- **AC-3.** The `kv_service` witness above, on the interpreter.

## AC-0 ruling (Architect `evt_76x7h8b0as4t8`, adopted `evt_3rgq67y3f94mw`)

- **Module.** New `Data.Serialization.JsonNumberText` (imports
  `JsonText`, `Json`, `Capability.Parsing.Numeric`). `JsonText` stays
  Json-free, Float-free, String-free and zero-trust.
- **API.** `NumberError = NumberMalformed | NumberNotFinite`;
  `text_number_to_json : List Octet → Result NumberError JsonNumeric`;
  `json_float_to_text : Float → Result NumberError (List Octet)`. The
  forward gate `text_well_formed` runs before any primitive. Bodies and
  helper placement are as ruled: `number_has_marker` and
  `ensure_fraction` public in `JsonText`; `octet_int` promoted from
  `Crc32.ken.md:310` to a public `octet_value` in
  `Protocol.Encoding.Varint` (one copy); integral parsing reuses
  `parse_int_chars` (Numeric:137).
- **Integral policy.** A spelling with no marker maps to `JsonInt`
  exactly at spec Int semantics; `-0` maps to `JsonInt 0`. Any marker
  goes through `string_to_float`. AC rows stay inside 2^63.
- **Reverse keeps the tag.** `ensure_fraction` appends `.0` when the
  printer emits no marker (2.0 → `2.0`, -0.0 → `-0.0`), and the output
  is gated through `text_well_formed`.
- **Grammar.** `-? (0|[1-9][0-9]*) (\.[0-9]+)? ([eE][+-]?[0-9]+)?`.
  `TextFraction`, `TextExponent` and the three `read_refuses_*` theorems
  retire; `TextError` is `TextIncomplete | TextUnexpected Octet`. A
  proper prefix of a valid number at EOF (`1.`, `1e`, `1e+`, `1.5e`) is
  `TextIncomplete`; `.5`, `-.5`, `01.5`, `1.e5`, `1.5.3`, `1e5.` and
  `1e5e` are `TextUnexpected` at the first bad octet. `read_render` and
  `read_render_incomplete_prefix` stay proved at zero trust.
- **No round-trip fact.** The five bridge laws in the ruling
  (`ensure_fraction_marked`, `text_number_to_json_malformed`, `_marked`,
  `_unmarked`, `json_float_to_text_spelling`) are structural.
- **Consumers that move:** `cat_serialization_json_text.rs` (lines
  26-28, 185-188, 240-242, 506-514), `seed-json-text.md:176`, spec 71
  §2.1, §2.2, §2.4, and `kv_service.ken:462` `replacement`, which must
  also require `number_has_marker = False` (a fractional version is a
  bad request). The implementing pass also corrects the stale "no
  division, remainder" clause at `Numeric.ken.md:519`.
- **Non-goals, no node.** A `JsonInt` reverse renderer (needs the
  Int-destruction substrate `show_int` waits on) and a whole-value
  `JsonText ↔ Json` bridge. Each earns a node when an application needs
  it.

## Stop conditions

- A trusted entry beyond the one authorized round-trip fact is needed.
- A JsonText law needs a premise about primitive `Float` or `String`.

Checks: 3 fired: grepped catalog/, crates/*/tests, crates/*/src/r_layer_tests,
examples/, conformance/ and library/ for `JsonText`, `TextFraction` and
`TextExponent`; the four consumers above. 4 fired: both conversions and
`list_char_to_string` are registered on main; no round-trip fact is.
