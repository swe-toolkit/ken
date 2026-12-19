---
id: SPEC-DATA-TIME-DURATION-TEXT
title: "The coreutils sleep client needs to read a duration such as 1.5m, and no spec section or catalog package parses one. Contract the decimal duration text with its suffix and value laws"
status: ready
owner: spec
size: S
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-18: coreutils cycle across text, filesystem and process; 2026-12-06: every package driven by a client. Process slot of cycle 2. Spec lane runway after SPEC-SURFACE-LEXICAL-SAME-HEAD-SPINE. Steward-framed 2026-12-19."
---

# Duration text

## Objective

Contract the operand parser behind `sleep` (GNU coreutils 9.7): a total
function from a byte string to an optional exact duration in seconds,
with a `Completion laws` list. Client: a future `examples/sleep`, the
process slot of coreutils cycle 2. The contract covers one operand.
Summing several operands, rounding to the clock's nanoseconds, calling
`sleep_until`, and the usage and error messages are client work.

## Settled inputs (main `4892b4425`)

- **Grammar.** An operand is one or more decimal digits with at most one
  `.` among them, then at most one suffix: `s` (seconds, the default),
  `m` (60), `h` (3600) or `d` (86400). At least one digit is required.
- **GNU 9.7, measured on this host:** `0`, `.5`, `0.`, `00.0010s`,
  `0.000000001`, `1s`, `0m`, `0h`, `0d` and `+0` are accepted. `""`,
  `.`, `s`, `0ss`, `0S`, `1.5.0` and `0 ` (trailing space) exit 1 with
  `sleep: invalid time interval '<operand>'`.
- **Documented divergences.** GNU reads the number with `strtod`, so it
  also accepts `1e-9`, `0x0`, `inf`, a leading `+` and leading
  whitespace. The contract refuses these. The client records them as
  divergences.
- **Exact value.** `Data.Numeric.Rational` (`MkRational`) holds an exact
  decimal, so `0.000000001` and `1.5m` need no rounding inside the
  parser. If AC-0 prefers an integer of nanoseconds, the sub-nanosecond
  rule becomes a law: GNU rounds a positive remainder up.
- **Clock.** `Capability.Time.Monotonic` exports `monotonic_now` and
  `sleep_until` over nanoseconds. The client needs no new primitive.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `duration_default_seconds`: an operand without a suffix parses to the
   same value as the same digits followed by `s`.
2. `duration_suffix_scale`: for every digit text `t` that parses,
   `t ++ "m"`, `t ++ "h"` and `t ++ "d"` parse to 60, 3600 and 86400
   times the value of `t`.
3. `duration_decimal_value`: digits `a`, then `.`, then digits `b`, parse
   to `a + b / 10^(length b)`, with an empty side read as zero.

## Acceptance

- **AC-0 (Architect).** Rules the home (`Data.Time`, or `Data.Text`
  beside the numeric parsers), the value type (an exact rational, or
  nanoseconds with round-up), and the final law list.
- **AC-1.** The section states the parser and every law by public type.
  The package proves the laws. The CV and the Architect review it, with
  a Decision.
- **AC-2.** A seed with every measured accept and refuse row above, by
  value. `1.5m` must give 90 seconds. A parser that applies the suffix
  to the integer part only gives 61.5, and the row tells them apart.
  `00.0010s` must give 1/1000. A parser that drops leading zeros from
  the fraction gives 1/10.

## Stop

Hand back if a law needs a new primitive, a kernel change or a new
class. Hand back if the Architect rules that the parser belongs to an
existing numeric package whose contract would change.

Checks: 4 fired: `Data.Numeric.Rational` exports `MkRational`
(`Rational.ken.md:52`); `Monotonic.ken.md:23` exports `monotonic_now` and
`sleep_until` over nanoseconds, so the client's clock is landed. 8 fired:
the `1.5m` and `00.0010s` rows each give a different value under the
named wrong parser. A refuse-only row cannot separate them.
