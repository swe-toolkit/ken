---
id: SPEC-JSON-FLOAT-NUMBERS
title: "The Json carrier holds only integral numbers, so configuration files and service payloads with fractional or exponent numbers cannot be represented. Give Json full IEEE binary64 numbers, with the platform's text-to-float and float-to-text conversions taken as trusted primitives (operator 2026-12-06), and keep the JsonCodec laws at zero trust"
status: merged
owner: spec
size: L
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-06: \"we do need to support full floating point in JSON. I recognize that this is non-trivial, and in fact, platform dependent and not stricly specified. Here we can take the platform's text to float and float to text capabilities as axiomatic.\" L3 (Foundation), after the JSON text codec in the practical program order. Steward-filed per COORDINATION section 2."
---

# JSON numbers with fractions and exponents

## Objective

`Data.Serialization.Json` represents integers as it does today, and
represents fractional or exponent numbers as IEEE binary64 `Float`
whenever the value rounds to a finite binary64. Text whose value falls
outside that range, such as `1e400`, gets the out-of-range result that
AC-0 rules. It never becomes a JSON number. Two platform conversions,
text to `Float` and `Float` to text, become registered primitives that
the trusted base names. `JsonCodec`'s laws stay proved at zero trust over
the extended carrier. Downstream client, not acceptance: `kv_service`
JSON bodies, once a later WP bridges the octet text codec to `Json`.

## Settled inputs (main `93570cfe8`)

- **The operator ruling is the TCB authorization.** It covers the two
  conversions as primitives and, at most, one stated round-trip fact for
  finite floats (`parse (show f)` gives `f`). Any other trusted entry
  returns to the operator.
- **`Float` exists.** It is opaque IEEE binary64
  (`spec/40-runtime/41-values.md:20`); arithmetic is registered
  (`18a-primitive-registry.md` §5.5), and `eq_float` is not a proof
  equality (`:468`). No float-to-text or text-to-float primitive exists;
  `Float.toDecimal` and `Decimal.toFloat` are GAP rows (`:612-614`).
  Primitive registration sites include `crates/ken-elaborator/src/
  numbers.rs` and `crates/ken-interp/src/eval.rs`.
- **The carrier.** `JsonNumber : Int` is the only number constructor
  (`spec/50-stdlib/71-serialization.md` §1.1). The token codec treats
  number payloads as opaque, so a float payload adds no proof
  obligation that inspects it.
- **The octet text codec is landed and out of scope** (Steward
  amendment, 12-08, on spec-leader evt_4pszbzj56h3dd). `JsonText`
  (`catalog/packages/Data/Serialization/JsonText.ken.md`, main
  `b46fb87b9`) has its own carrier, `TextNumber : List Octet`. It admits
  integral spellings only and does not convert to or from `Json` (spec
  71 §2). This WP does not touch it. A later WP will admit fractional
  and exponent spellings there and bridge them to `Json`.
- **Known consumers of the carrier:** `JsonCodec.ken.md`,
  `conformance/stdlib/serialization/seed-json-token-codec.md`,
  `crates/ken-elaborator/src/r_layer_tests/cat_tier_e_json_import.rs`.
- **Ring.** Foundation (L3) runs it. The primitive increment takes the
  reviewers its touched crates require.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Two increments; the Architect may re-cut them in AC-0.

- **A.** Registry rows and the spec text for the two primitives (names,
  types, behavior on NaN, infinities and out-of-range text), their
  interpreter and native implementations, and the `trusted_base()` delta.
- **B.** The carrier's number model (the Spec author rules between a
  second constructor and a number type), spec 71 §1 updated, and
  `JsonCodec`'s laws re-proved over it.

The JSON text codec (lexing, escaping, number spelling) is not in scope.

## Acceptance

- **AC-0 (Architect, before spec text).** Rules the primitive names and
  types, the carrier shape, the increment cut, and every consumer of the
  carrier across `catalog/`, `conformance/`, `crates/`, `spec/` and
  `library/`.
- **AC-1.** `trusted_base()` grows by exactly the ruled entries, measured
  as an identity-set difference, and by nothing else.
- **AC-2.** Rows: the text `"0.1"` converts to the float whose text is
  `"0.1"`; `"1e400"` gives the ruled out-of-range result; NaN converts
  to the ruled refusal, never to a JSON number. A JSON value holding
  `2.5` round-trips through `JsonCodec`'s token encode and decode.
  Refused twin: a codec that turns the `2.5` payload into `2`.

## Stop conditions

- A trusted entry beyond the two conversions and the one round-trip fact
  is needed.
- A `JsonCodec` law needs a premise that inspects a number payload.

Checks: 3 fired: grepped `catalog/`, `crates/*/src`, `conformance/` for
`Serialization.Json` and `JsonCodec`; the three consumers above. 4
fired: `Float` and its arithmetic are registered; the conversions are
not, so increment A creates them.
