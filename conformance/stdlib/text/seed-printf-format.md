# Printf format conformance seed

Spec: [§97](../../../spec/50-stdlib/97-printf-format.md). Format:
[conformance cases](../../README.md).

## Format-reader vectors

- spec: §97.1.
- promise: exact typed pieces, then reconstruction of the original bytes.
- given: run `scan_printf_format` on the raw bytes in each Input cell.
- expect: the ordered pieces below, `printf_text_valid` true, and
  `list_to_bytes (printf_pieces_octets …)` equal to the input.
- why: a reader that keeps bytes but misclassifies fields can still be
  lossless. Compare fields and constructors before checking reconstruction.

`T(s)` is `PrintfText`. `A(p,f,w,r,m,c)` is `PrintfApply` with value
position, flags, width, precision, modifiers and final, in that order.
`–` means absent or empty; `.` in the precision field means present but
empty digits; `*` is a sequential argument and `*N` is position `N`.
`B(s)` and `F(s)` are `PrintfBad` with invalid and unsupported-floating
errors, respectively. The notation shows backslashes literally.

| Input | One or more pieces |
| --- | --- |
| empty | no pieces |
| `%%` | `PrintfPercent` |
| `%*d` | `A(–,–,*,–,–,d)` |
| `%.*d` | `A(–,–,–,*,–,d)` |
| `%5.3d` | `A(–,–,5,3,–,d)` |
| `%-4x` | `A(–,-,4,–,–,x)` |
| `%.X` | `A(–,–,–,.,–,X)` |
| `%2$s` | `A(2,–,–,–,–,s)` |
| `%00001$s` | `A(00001,–,–,–,–,s)` |
| `%2$*1$d` | `A(2,–,*1,–,–,d)` |
| `%.*2$d` | `A(–,–,–,*2,–,d)` |
| `%'Id` | `A(–,'I,–,–,–,d)` |
| `%5c` | `A(–,–,5,–,–,c)` |
| `%hlLjtzs` | `A(–,–,–,–,hlLjtz,s)` |
| `%1$b` | `A(1,–,–,–,–,b)` |
| `%#o` | `A(–,#,–,–,–,o)` |
| `%0i` | `A(–,0,–,–,–,i)` |
| `%Iu` | `A(–,I,–,–,–,u)` |
| `%s-%s\n` | `A(–,–,–,–,–,s) T(-) A(–,–,–,–,–,s) T(\n)` |
| `x` | `T(x)` |
| `%qd` | `A(–,–,–,–,–,q) T(d)` |
| `%2$qd` | `A(2,–,–,–,–,q) T(d)` |
| `%hqd` | `B(%hq) T(d)` |
| `%*qd` | `B(%*q) T(d)` |
| `%*5d` | `B(%*5) T(d)` |
| `%*123d` | `B(%*1) T(23d)` |
| `%*0$d` | `B(%*0) T($d)` |
| `%0$s` | `B(%0$) T(s)` |
| `%$s` | `B(%$) T(s)` |
| `%1$1$s` | `B(%1$1$) T(s)` |
| `%5-d` | `B(%5-) T(d)` |
| `%l5d` | `B(%l5) T(d)` |
| `%.-5d` | `B(%.-) T(5d)` |
| `%\\d` | `B(%\) T(\d)` |
| `\%s` | `T(\%s)` |
| `\\%s` | `T(\\) A(–,–,–,–,–,s)` |
| `\045s` | `T(\045s)` |
| `A\c%y` | `T(A\c) B(%y)` |
| `a\` | `T(a\)` |
| `%#f` | `F(%#f)` |
| `%'5f` | `F(%'5f)` |

The following each produce a single `B` piece containing the entire input:
`%`, `%5`, `%5.`, `%1$`, `%*`, `%l`, `%y`, `%5%`, `%-b`, `%3q`, `%05s`,
`%0c`, `%#d`, `%#s`, `%'x`, `%.1c`, `%lb`, `%-%`, `%l%`, `%2$%`, `%3b`,
`%.1b`.

For `%d|%5.3d|%-4x|%*d|%.*d\n`, the five directives in order are `d`,
`A(–,–,5,3,–,d)`, `A(–,-,4,–,–,x)`, `A(–,–,*,–,–,d)`, and
`A(–,–,–,*,–,d)`, separated by literal pipe pieces and followed by `T(\n)`.
The first `d` has all prefix fields absent or empty.

The text-checker controls bypass the scanner: `T(\%s)` passes against
`T(%s)` which fails; one backslash in a text piece before `PrintfPercent`
fails while two pass; a lone final backslash passes. An empty text piece,
adjacent text pieces, and text followed by a bad piece not starting with
`%` fail. `T(a) B(%y)` passes the text checker, which does not certify the
meaning of a directive.

The grammar rows are grounded in GNU coreutils 9.7 binary observations
with `LC_ALL=C`. The typed result is Ken's. In particular, GNU does
not visit the bad piece after `A\c`, and this scan does not select a
process exit status or create an error message. The scanner treats
floating formats as unsupported by contract rather than rendering them.

## Integer operands and notices

- spec: §97.2.
- promise: the returned binary value and notice, including at the limits.
- given: read each raw operand without inserting a terminator.
- expect: the typed results below. `OK`, `Expected`, `Partial` and `Range`
  abbreviate `PrintfIntegerOK`, `PrintfExpectedNumeric`,
  `PrintfPartialNumeric` and `PrintfNumericRange`.

| Reader | Input | Value | Notice |
| --- | --- | ---: | --- |
| signed | `'A` | 65 | OK |
| signed | `'AB` | 65 | `PrintfCharacterTail` of `B` |
| signed | `27 C3 A9` (`'é` in UTF-8) | 195 | `PrintfCharacterTail` of octet `A9` |
| signed | `'` | 0 | Expected |
| signed | `010` | 8 | OK |
| signed | `0x1f` | 31 | OK |
| signed | `0x` | 0 | Partial |
| signed | `0b2` | 0 | Partial |
| signed | `09` | 0 | Partial |
| signed | `1x` | 1 | Partial |
| signed | empty | 0 | Expected |
| signed | `9223372036854775807` | 9223372036854775807 | OK |
| signed | `9223372036854775808` | 9223372036854775807 | Range |
| signed | `-9223372036854775808` | −9223372036854775808 | OK |
| signed | `-9223372036854775809` | −9223372036854775808 | Range |
| signed | `99999999999999999999` | 9223372036854775807 | Range |
| signed | `99999999999999999999x` | 9223372036854775807 | Range |
| unsigned | `-0` | 0 | OK |
| unsigned | `-1` | 18446744073709551615 | OK |
| unsigned | `-18446744073709551615` | 1 | OK |
| unsigned | `-18446744073709551616` | 18446744073709551615 | Range |
| unsigned | `18446744073709551615` | 18446744073709551615 | OK |
| unsigned | `18446744073709551616` | 18446744073709551615 | Range |

The range controls also call each applicable `fits` predicate directly,
using the exact endpoint and the first value past it. In particular, the
proof premises alone would not catch a consistently wrong limit.

## Resolved fields and command boundaries

- spec: §97.1–3.
- promise: byte output for resolved fields, not tool behavior.
- given: the fixed five-directive format above, with its integer inputs
  `0x1f`, `7`, `255`, `42` and `5` passed through the readers. Resolve the
  dynamic width to 6 and the dynamic precision to 3 before rendering.
- expect: join the rendered fields with the four literal pipes and a newline:
  `31|  007|ff  |    42|005` followed by LF. Treating precision as width
  gives `007` rather than `  007` in the second field. Width 2 with precision
  3 still gives `007`, because the digits fill more than the minimum width.

Exact rows also pin `+0007` and `-0007` with width 5 and zero fill;
`0X002F` with width 6 and alternate uppercase hex; `%#.0o` of zero as `0`
against `%.0o` of zero as empty; and alternate octal of 8 with precision
3 as `010`, not `0010`. Text precision 2 and width 5 on `abc` yields
three spaces and `ab`. A left-aligned byte field for NUL at width 2 emits
NUL followed by a space.

The GNU command `%s-%s\n` with `a b c` prints `a-b` and `c-` on separate
lines; the scanner provides the two directives and their text boundaries,
while the tool owns repeating and using the empty argument. `%2$s\n`
with `a b` uses `b` by the preserved position. GNU's `x` with `a b`
warns but exits 0; the package supplies a text-only scan. The `%y` and
`%5%` rows provide distinct bad pieces with the original bytes; GNU
reports the respective invalid spelling and exits 1 with no output.
The integer notices similarly let the client distinguish partial, empty
and range failures while retaining a value. These diagnostic and exit
observations are GNU measurements, not package outputs.
