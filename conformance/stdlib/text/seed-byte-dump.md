# `Data.Text.ByteDump` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§84](../../../spec/50-stdlib/84-byte-dump.md).
Frame: SPEC-DATA-TEXT-BYTE-DUMP AC-2, as amended by `evt_4amj3xnkaqqaq`.

The rendering rows are normative compatibility vectors. GNU coreutils 9.7
`LC_ALL=C od -t x1` supplies the reference bytes, not the structured
rows, repeat counts, or malformed-entry verdicts. Those are derived from
§84. This seed uses the structured case format; evaluation in Ken awaits
`Data.Text.ByteDump`. These finite cases do not prove the Completion laws.

## stdlib/text/byte-dump-rendering

- spec: §84.1–§84.2 and §84.4.
- given: for each row, evaluate `byte_dump address verbose input`.
  For R04 also evaluate `byte_dump_list` with `bytes_to_list` of the
  same input, and compare to `bytes_to_list` of the same expected bytes.
  Below, `o`, `x`, `n` stand for `Some DumpOctal`, `Some DumpHexadecimal`,
  and `None`; `v` is the `verbose` argument.
- expect: exact bytes, including leading spaces and every LF. In the
  tables, `+` concatenates byte strings, `zero(N)` is exactly `N` input
  bytes `0x00`, and `Z` is the literal display suffix
  `b" 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n"`.
- why: row boundaries, the end address, address omission, and the repeat
  marker are different observations, not a comparison of decoded text.

| ID | Address | v | Input | Expected |
| --- | --- | --- | --- | --- |
| R01 | o | False | `b""` | `b"0000000\n"` |
| R02 | x | False | `b""` | `b"000000\n"` |
| R03 | n | False | `b""` | `b""` |
| R04 | o | False | `b"foo\n"` | `b"0000000 66 6f 6f 0a\n0000004\n"` |
| R05 | o | False | `zero(48)` | `b"0000000" + Z + b"*\n0000060\n"` |
| R06 | o | True | `zero(48)` | `b"0000000" + Z + b"0000020" + Z + b"0000040" + Z + b"0000060\n"` |
| R07 | o | False | `zero(32) + b"A" + zero(32)` | `b"0000000" + Z + b"*\n0000040 41 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n0000060" + Z + b"0000100 00\n0000101\n"` |
| R08 | o | True | `zero(17)` | `b"0000000" + Z + b"0000020 00\n0000021\n"` |
| R09 | o | False | `zero(17)` | `b"0000000" + Z + b"0000020 00\n0000021\n"` |
| R10 | x | False | `b"abcdefghijklmnopqrstu"` | `b"000000 61 62 63 64 65 66 67 68 69 6a 6b 6c 6d 6e 6f 70\n000010 71 72 73 74 75\n000015\n"` |
| R11 | n | False | `b"foo\n"` | `b" 66 6f 6f 0a\n"` |
| R12 | n | False | `zero(32)` | `Z + b"*\n"` |
| R13 | n | False | `zero(48)` | `Z + b"*\n"` |
| R14 | o | False | `zero(15)` | `b"0000000 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n0000017\n"` |
| R15 | o | False | `zero(16)` | `b"0000000" + Z + b"0000020\n"` |
| R16 | x | False | `zero(26)` | `b"000000" + Z + b"000010 00 00 00 00 00 00 00 00 00 00\n00001a\n"` |
| R17 | n | True | `zero(48)` | `Z + Z + Z` |
| R18 | x | True | `zero(48)` | `b"000000" + Z + b"000010" + Z + b"000020" + Z + b"000030\n"` |

R05/R06 vary only `verbose`. Ignoring it gives the same output for both,
so it cannot pass the pair. R08/R09 deliberately agree: a short row is
not a repeat of the full row even when its payload matches a prefix.
R12/R13 also agree, but their structured repeat counts below differ.

## stdlib/text/byte-dump-address-growth

- spec: §84.2 and §84.4.
- given: call `byte_dump` with the indicated address mode and `False`.
- expect: compare the whole rendering. `zero`, `+` and `Z` are the same
  as above. Each radix is tested immediately below and at the first
  offset that needs a wider numeral, then with a data row at that offset.
- why: a fixed-width numeral or a fix confined to the final line fails.

| ID | Address | Input | Expected |
| --- | --- | --- | --- |
| G01 | o | `zero(2097151)` | `b"0000000" + Z + b"*\n7777760 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\n7777777\n"` |
| G02 | o | `zero(2097152)` | `b"0000000" + Z + b"*\n10000000\n"` |
| G03 | o | `zero(2097152) + b"\xff"` | `b"0000000" + Z + b"*\n10000000 ff\n10000001\n"` |
| G04 | x | `zero(16777215)` | `b"000000" + Z + b"*\nfffff0 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00\nffffff\n"` |
| G05 | x | `zero(16777216)` | `b"000000" + Z + b"*\n1000000\n"` |
| G06 | x | `zero(16777216) + b"\xff"` | `b"000000" + Z + b"*\n1000000 ff\n1000001\n"` |

Generate the inputs rather than checking in expanded files. The largest
rendering input need not be written as a closed unary Nat or a byte literal
in a Ken fence. The address-digit observations below isolate numeral
arithmetic from the whole-input rendering observations.

## stdlib/text/byte-dump-rows-and-repeats

- spec: §84.1 and §84.3 L1–L4.
- given: in the table, `A = zero(16)`, `B` is 16 copies of `0xff`, and
  `C = b"A" + zero(15)`. `row(i,p)` denotes `MkDumpRow i` of the byte
  list `p`, `data(i,p)` wraps it in `DumpData`, and `rep(k)` denotes
  `DumpRepeat k`. The bracketed sequences are exact lists in order.
- expect: compare the typed values below, not the displayed text.
  For every S row also expand the expected non-verbose entries and
  require exactly `Some` of that input's `dump_rows` value. The V rows
  distinguish verbose `dump_entries` without using the renderer.
- why: the count in a repeat is one less than the number of rows
  omitted; it is not a line count, byte count or global duplicate count.

| ID | Call on structural input bytes | Expected |
| --- | --- | --- |
| P01 | `dump_rows b""`; `dump_end b""` | `[]`; `0` |
| P02 | `dump_rows zero(15)`; `dump_end zero(15)` | `[row(0,zero(15))]`; `15` |
| P03 | `dump_rows A`; `dump_end A` | `[row(0,A)]`; `16` |
| P04 | `dump_rows zero(17)`; `dump_end zero(17)` | `[row(0,A), row(16,zero(1))]`; `17` |
| P05 | `dump_rows (A + A + C + A + zero(1))`; `dump_end` of that input | `[row(0,A), row(16,A), row(32,C), row(48,A), row(64,zero(1))]`; `65` |
| S00 | `dump_entries False b""` | `[]` |
| S01 | `dump_entries False (A + A)` | `[data(0,A), rep(0)]` |
| S02 | `dump_entries False (A + A + A)` | `[data(0,A), rep(1)]` |
| S03 | `dump_entries False (A + A + C + A + zero(1))` | `[data(0,A), rep(0), data(32,C), data(48,A), data(64,zero(1))]` |
| S04 | `dump_entries False (A + A + B + B + A)` | `[data(0,A), rep(0), data(32,B), rep(0), data(64,A)]` |
| S05 | `dump_entries False zero(17)` | `[data(0,A), data(16,zero(1))]` |
| V01 | `dump_entries True (A + A + A)` | `[data(0,A), data(16,A), data(32,A)]` |
| V02 | `dump_entries True zero(17)` | `[data(0,A), data(16,zero(1))]` |

For L3 on live pipeline values, also call `dump_expand` on the actual
result of each S call and compare to its input's `dump_rows`. Comparing
only that round trip would miss two compensating wrong operations; keep
the fixed entry and row expectations as independent observations.

## stdlib/text/byte-dump-expand-boundaries

- spec: §84.1 and §84.3 L3–L4.
- given: evaluate `dump_expand` on the entry lists below. Notation is
  as above; these entries are supplied directly, not by `dump_entries`.
- expect: match the whole `Option (List DumpRow)` value. `None` is the
  result of a successful evaluation, not a check or import failure.
- why: each malformed row violates a different predecessor condition.
  The valid non-canonical verbose list shows that expansion is not a
  canonicality test.

| ID | Entries | Expected |
| --- | --- | --- |
| E01 | `[]` | `Some []` |
| E02 | `[data(16,A), rep(1)]` | `Some [row(16,A), row(32,A), row(48,A)]` |
| E03 | `[data(0,A), data(16,A)]` | `Some [row(0,A), row(16,A)]` |
| E04 | `[rep(0), data(16,A)]` | `None` (no preceding data row) |
| E05 | `[data(0,A), rep(0), rep(0)]` | `None` (preceding entry is a repeat) |
| E06 | `[data(0,zero(1)), rep(0)]` | `None` (preceding data payload is short) |
| E07 | `[data(0,zero(1))]` | `Some [row(0,zero(1))]` |
| E08 | `[data(0,A), rep(1)]` | `Some [row(0,A), row(16,A), row(32,A)]` |
| E09 | `[data(0,zero(17)), rep(0)]` | `None` (preceding data payload exceeds 16 bytes) |

E02 holds the start offset at 16: copies must advance from the supplied
row's offset, not from an assumed first offset of zero. E05 differs from
E08 only in the marker partition; accepting E05 would conflate the
immediately preceding entry with the most recent expanded row. E09
rules out checking only that the predecessor has at least 16 bytes.

## stdlib/text/byte-dump-digits

- spec: §84.2 and §84.3 L5.
- given: evaluate the calls below on the specified values. `o` and `x`
  in this case mean `DumpOctal` and `DumpHexadecimal`, not `Option`.
  Digit lists contain Nat values, not ASCII codes.
- expect: exact digit lists, options, or bytes (via the structural byte
  view for `byte_hex`). For each address-digit result, also feed the
  actual digits to `dump_read_address` in the same radix and expect
  `Some` of the original offset.
- why: a left inverse alone cannot pin address spelling. Reading an
  out-of-range digit is distinct from accepting a padded numeral.

| ID | Call | Expected |
| --- | --- | --- |
| D01 | `byte_hex 0x00`; `byte_hex 0x0a` | `b"00"`; `b"0a"` |
| D02 | `byte_hex 0x80`; `byte_hex 0xab`; `byte_hex 0xff` | `b"80"`; `b"ab"`; `b"ff"` |
| D03 | `dump_address_digits o 16`; `dump_address_digits x 16` | `[0,0,0,0,0,2,0]`; `[0,0,0,0,1,0]` |
| D04 | `dump_address_digits o 2097151`; `dump_address_digits o 2097152` | `[7,7,7,7,7,7,7]`; `[1,0,0,0,0,0,0,0]` |
| D05 | `dump_address_digits x 16777215`; `dump_address_digits x 16777216` | `[15,15,15,15,15,15]`; `[1,0,0,0,0,0,0]` |
| D06 | `dump_read_address o [0,0,7]`; `dump_read_address x [0,0,15]` | `Some 7`; `Some 15` |
| D07 | `dump_read_address o [0,0,8]`; `dump_read_address x [0,0,16]` | `None`; `None` |
| D08 | `dump_read_address o []`; `dump_read_address x []` | `None`; `None` |
| D09 | `dump_read_address o [1,0]`; `dump_read_address x [1,0]` | `Some 8`; `Some 16` |

## stdlib/text/byte-dump-refused-twins

- spec: §84.3 L2–L4 and §84.4.
- given: keep the named input and expected observations unchanged.
  Replace only the indicated behavior for one twin at a time. The
  candidate implementation must still evaluate the row; a missing module,
  failed build, or failed evaluation is not the required mismatch.
- expect: each wrong observation below is refused at its named
  assertion. The original must satisfy that same assertion on restore.
- why: each fault has a specific failing assertion; identity is not
  detectable by an expansion-only oracle.

| Twin | Paired control | Wrong observation and assertion |
| --- | --- | --- |
| T01: suppress a full payload if it appeared anywhere earlier | R07 / S03 | Replace `data(48,A)` with `rep(0)` after `data(32,C)`. Expansion has `row(48,C)` instead of `row(48,A)`; L3 fails. |
| T02: suppress a short row equal to a prefix of the previous row | R09 / S05 | Replace `data(16,zero(1))` with `rep(0)`. Expansion has `row(16,A)` instead of `row(16,zero(1))`; L3 fails. |
| T03: store the row number instead of the byte offset | R08 / P04 / V02 | The second row offset is `1` instead of `16`; the octal line starts `0000001` instead of `0000020`. Keep the end address at `17`; L2's offset assertion fails. |
| T04: use the verbose entries for the non-verbose squeeze | R05 / S02, with V01 as the twin's entries | Expansion still equals the original rows, but the second full `DumpData` has the preceding expanded payload. L4(b) fails. |

T01 is not a comparison with the last printed **data** row. At offset
48, that row has payload `C`, which differs from `A`; such a comparison
would retain the correct row. T04 must be refused by the canonicality
assertion even if the rendered comparison and L3 are not used.
