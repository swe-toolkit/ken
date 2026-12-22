# Percent templates

`Data.Text.PercentTemplate` splits a byte template into literal text,
complete directives, and unfinished directives. `stat -c FORMAT` and
`date +FORMAT` use different dialect values with the same scanner. The
scanner neither looks up what a directive means nor renders it. Padding,
escapes such as those of `stat --printf`, and the handling of unknown or
unfinished directives belong to the client.

## 1. Types

```ken
pub data ModifierRule = MkModifierRule (List UInt8) Bool (Option (List UInt8))
pub data PercentDialect = MkPercentDialect (List UInt8) Bool (List ModifierRule) Bool
pub data PercentPrefix = MkPercentPrefix (List UInt8) (List UInt8) (Option (List UInt8)) (List UInt8)
pub data PercentSegment =
    PercentLiteral (List UInt8)
  | PercentDirective PercentPrefix UInt8
  | PercentUnfinished PercentPrefix

export MkModifierRule, MkPercentDialect, MkPercentPrefix,
  PercentLiteral, PercentDirective, PercentUnfinished

pub const stat_percent_dialect : PercentDialect
pub const date_percent_dialect : PercentDialect
pub fn scan_percent_template (d : PercentDialect) (input : Bytes) : List PercentSegment
pub fn percent_segment_octets (s : PercentSegment) : List UInt8
pub fn percent_segments_octets (ss : List PercentSegment) : List UInt8
```

The four fields of a prefix are flags, width digits, precision, and
modifier bytes, in that order. Empty width means absent width.
`None` means no precision; `Some Nil` means a bare dot; `Some ds`
means a dot and the given digits. Width and precision preserve their
original ASCII digits, not numbers: `2000000000` takes ten digit bytes,
with no overflow or unary expansion. The caller decides whether and how
much to pad. A complete directive carries its final byte even when no
client recognizes it. An unfinished directive has no final byte.

`percent_segment_octets` returns a literal's bytes unchanged. For either
directive constructor it returns `%` followed by flags, width, optional
dot and precision digits, and modifiers, then the final byte if present.
`percent_segments_octets` joins the spellings in list order. None of the
operations decodes Unicode or appends a terminator.

## 2. Dialect values

`MkPercentDialect` takes a list of flag bytes, a precision switch, an
ordered list of modifier rules, and a percent-restart switch. Each
`MkModifierRule` gives a byte class, a repeat switch, and an optional
class of required followers. Membership means that a byte appears in the
list; duplicates in a class do not change membership. `None` for the
follower class imposes no lookahead requirement; `Some Nil` cannot match.

| Field | `stat_percent_dialect` | `date_percent_dialect` |
| --- | --- | --- |
| Flags | `-`, `+`, space, `#`, `0`, `'`, `I` | `-`, `_`, `0`, `^`, `#`, `+` |
| Precision | On | Off |
| Modifier rules | One `H` or `L` before `d` or `r` | One optional `E` or `O`, then a run of `:` before `z` |
| Percent restart | Off | On |

The caller can supply a different `PercentDialect`. No part of the scan
checks the name of the dialect or validates a user's rendering codes.

## 3. Scanning

At a byte other than `%`, emit the longest available run of bytes other
than `%` as `PercentLiteral`. Empty input yields an empty list, and the
scanner emits no empty literals. At `%`, consume the opener and read
these phases in order, without skipping bytes between phases:

1. The longest run of flags. Flags may repeat and retain their order. A
   byte that is both flag and digit, such as `0` in the shipped dialects,
   is a flag while this phase is active.
2. The longest run of ASCII decimal digits (`0` through `9`).
3. If precision is enabled and the next byte is `.`, consume it and the
   longest run of ASCII decimal digits after it. Otherwise precision is
   absent. Do not read this phase again.
4. Try the modifier rules once each, in order, on the remaining bytes.
   The candidate is one byte in the class, or the longest run in the
   class if the rule repeats. Consume the candidate only if it is
   nonempty and passes its follower requirement, if any. An absent or
   rejected candidate consumes nothing. A follower is tested just after
   the candidate, not consumed by this rule. If the longest run fails
   its lookahead test, do not retry a shorter run.

After these phases, emit `PercentUnfinished` if no byte remains. Also
emit `PercentUnfinished` if the dialect restarts, the next byte is `%`,
and the prefix consumed at least one byte. In that case leave the `%`
for the next segment. Otherwise consume the next byte as the final byte
of `PercentDirective`. Continue at the first unconsumed byte.

In both shipped dialects `%%` is one complete directive with empty
prefix and final `%`; a lone `%` is unfinished. In the date dialect
`%5%Y` is unfinished `%5` then complete `%Y`. In the stat dialect it is
complete `%5%` then literal `Y`. The scanner makes no claim that `%5%`
can be rendered. In stat `%Hd` uses modifier `H`, whereas `%Hs` has
final `H` then literal `s`. In date `%E:z` uses both `E` and `:`, whereas
`%:Ez` has final `:` then literal `Ez`. Date `%::::z` retains all four
colons; accepting or rejecting that directive is a rendering decision.

## 4. Completion laws

```ken
pub fn percent_literals_valid (ss : List PercentSegment) : Bool
pub fn percent_directives_valid (d : PercentDialect) (ss : List PercentSegment) : Bool

pub theorem percent_scan_lossless (d : PercentDialect) (input : Bytes)
  : Equal Bytes (list_to_bytes (percent_segments_octets (scan_percent_template d input))) input

pub theorem percent_scan_literals (d : PercentDialect) (input : Bytes)
  : IsTrue (percent_literals_valid (scan_percent_template d input))

pub theorem percent_scan_directives (d : PercentDialect) (input : Bytes)
  : IsTrue (percent_directives_valid d (scan_percent_template d input))
```

- `percent_scan_lossless` lets either client reproduce the template or an
  individual segment's spelling without keeping a second copy of the input.
- `percent_scan_literals` lets a client copy each literal directly: it is
  nonempty, contains no `%`, and has no adjacent literal.
- `percent_scan_directives` pins the boundaries used by both clients.
  The checker examines a directive's fields together with the spelling of
  all later segments. It validates the phase rules of §3: class membership,
  maximal runs, permitted precision and modifiers, and the first byte left
  for the final. An unfinished directive must end the input or leave a `%`
  for the next segment under the restart rule. The checker does not run the
  scanner to obtain these answers. For example, it refuses complete `%H`
  followed by literal `d` under the stat dialect, even though that split
  would lose no bytes.

These laws concern every dialect value and byte input. The [checked
package](../../catalog/packages/Data/Text/PercentTemplate.ken.md) uses the
existing byte-list view of [§18a](../10-kernel/18a-primitive-registry.md).
The [vectors](../../conformance/stdlib/text/seed-percent-template.md) pin
observable boundaries of the two shipped dialects.
