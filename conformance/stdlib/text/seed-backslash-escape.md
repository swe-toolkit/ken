# Data.Text.BackslashEscape conformance seed

Spec: [§96](../../../spec/50-stdlib/96-backslash-escape.md).
Frame: `SPEC-DATA-TEXT-BACKSLASH-ESCAPE`, AC-2.

## stdlib/text/backslash-escape/exact-results

- Promise class: normative compatibility vectors.
- Given: the left column as raw `Bytes` to `decode_backslash_escapes`,
  separately under `EchoEscapes`, `PrintfFormatEscapes` and
  `PrintfArgumentEscapes`.
- Expect: `MkEscapeResult` with the exact output prefix and exact ending.

The left field and every byte field on the right use hexadecimal octets;
`[]` is empty. Each result is `output / ending`. `Missing` abbreviates
`Malformed MissingHexadecimal`; `Invalid` abbreviates
`Malformed (InvalidUniversalCharacter payload)` and is followed by the
payload octets. No result includes an implicit newline or diagnostic.

```text
input | echo | FORMAT | %b
5c 61 | 07 / Exhausted | 07 / Exhausted | 07 / Exhausted
5c 62 | 08 / Exhausted | 08 / Exhausted | 08 / Exhausted
5c 65 | 1b / Exhausted | 1b / Exhausted | 1b / Exhausted
5c 66 | 0c / Exhausted | 0c / Exhausted | 0c / Exhausted
5c 6e | 0a / Exhausted | 0a / Exhausted | 0a / Exhausted
5c 72 | 0d / Exhausted | 0d / Exhausted | 0d / Exhausted
5c 74 | 09 / Exhausted | 09 / Exhausted | 09 / Exhausted
5c 76 | 0b / Exhausted | 0b / Exhausted | 0b / Exhausted
5c 5c | 5c / Exhausted | 5c / Exhausted | 5c / Exhausted
70 5c 63 78 | 70 / Stopped | 70 / Stopped | 70 / Stopped
5c 31 | 01 / Exhausted | 01 / Exhausted | 01 / Exhausted
5c 31 32 | 0a / Exhausted | 0a / Exhausted | 0a / Exhausted
5c 31 32 33 | 53 / Exhausted | 53 / Exhausted | 53 / Exhausted
5c 34 30 30 | 00 / Exhausted | 00 / Exhausted | 00 / Exhausted
5c 78 34 | 04 / Exhausted | 04 / Exhausted | 04 / Exhausted
5c 78 34 31 | 41 / Exhausted | 41 / Exhausted | 41 / Exhausted
5c 78 34 31 34 | 41 34 / Exhausted | 41 34 / Exhausted | 41 34 / Exhausted
5c 71 | 5c 71 / Exhausted | 5c 71 / Exhausted | 5c 71 / Exhausted
5c 38 | 5c 38 / Exhausted | 5c 38 / Exhausted | 5c 38 / Exhausted
5c 27 | 5c 27 / Exhausted | 5c 27 / Exhausted | 5c 27 / Exhausted
5c 45 | 5c 45 / Exhausted | 5c 45 / Exhausted | 5c 45 / Exhausted
5c | 5c / Exhausted | 5c / Exhausted | 5c / Exhausted
5c 30 31 30 31 | 41 / Exhausted | 08 31 / Exhausted | 41 / Exhausted
5c 22 | 5c 22 / Exhausted | 22 / Exhausted | 22 / Exhausted
5c 78 | 5c 78 / Exhausted | [] / Missing | [] / Missing
5c 78 67 | 5c 78 67 / Exhausted | [] / Missing | [] / Missing
5c 75 34 31 | 5c 75 34 31 / Exhausted | [] / Missing | [] / Missing
5c 75 30 30 34 31 | 5c 75 30 30 34 31 / Exhausted | 41 / Exhausted | 41 / Exhausted
5c 55 30 30 30 30 30 30 34 31 | 5c 55 30 30 30 30 30 30 34 31 / Exhausted | 41 / Exhausted | 41 / Exhausted
5c 75 64 38 30 30 | 5c 75 64 38 30 30 / Exhausted | [] / Invalid 5c 75 64 38 30 30 | [] / Invalid 5c 75 64 38 30 30
5c 75 30 30 65 39 | 5c 75 30 30 65 39 / Exhausted | c3 a9 / Exhausted | c3 a9 / Exhausted
5c 55 66 66 66 66 66 66 66 66 7a | 5c 55 66 66 66 66 66 66 66 66 7a / Exhausted | 5c 55 46 46 46 46 46 46 46 46 7a / Exhausted | 5c 55 46 46 46 46 46 46 46 46 7a / Exhausted
5c 55 30 30 31 31 30 30 30 30 | 5c 55 30 30 31 31 30 30 30 30 / Exhausted | 5c 55 30 30 31 31 30 30 30 30 / Exhausted | 5c 55 30 30 31 31 30 30 30 30 / Exhausted
5c 75 44 46 46 46 | 5c 75 44 46 46 46 / Exhausted | [] / Invalid 5c 75 64 66 66 66 | [] / Invalid 5c 75 64 66 66 66
70 5c 55 44 61 44 61 44 61 44 61 5a | 70 5c 55 44 61 44 61 44 61 44 61 5a / Exhausted | 70 5c 55 44 41 44 41 44 41 44 41 5a / Exhausted | 70 5c 55 44 41 44 41 44 41 44 41 5a / Exhausted
70 5c 55 30 30 30 30 44 61 44 61 5a | 70 5c 55 30 30 30 30 44 61 44 61 5a / Exhausted | 70 / Invalid 5c 55 30 30 30 30 64 61 64 61 | 70 / Invalid 5c 55 30 30 30 30 64 61 64 61
5c 75 32 31 32 42 5c 75 30 33 34 34 5c 75 32 31 32 36 | 5c 75 32 31 32 42 5c 75 30 33 34 34 5c 75 32 31 32 36 / Exhausted | e2 84 ab cd 84 e2 84 a6 / Exhausted | e2 84 ab cd 84 e2 84 a6 / Exhausted
5c 75 30 30 30 30 | 5c 75 30 30 30 30 / Exhausted | 00 / Exhausted | 00 / Exhausted
5c 75 30 30 37 66 | 5c 75 30 30 37 66 / Exhausted | 7f / Exhausted | 7f / Exhausted
5c 75 30 30 38 30 | 5c 75 30 30 38 30 / Exhausted | c2 80 / Exhausted | c2 80 / Exhausted
5c 75 30 37 66 66 | 5c 75 30 37 66 66 / Exhausted | df bf / Exhausted | df bf / Exhausted
5c 75 30 38 30 30 | 5c 75 30 38 30 30 / Exhausted | e0 a0 80 / Exhausted | e0 a0 80 / Exhausted
5c 75 66 66 66 66 | 5c 75 66 66 66 66 / Exhausted | ef bf bf / Exhausted | ef bf bf / Exhausted
5c 55 30 30 30 31 30 30 30 30 | 5c 55 30 30 30 31 30 30 30 30 / Exhausted | f0 90 80 80 / Exhausted | f0 90 80 80 / Exhausted
5c 55 30 30 31 30 66 66 66 66 | 5c 55 30 30 31 30 66 66 66 66 / Exhausted | f4 8f bf bf / Exhausted | f4 8f bf bf / Exhausted
70 5c 78 67 5a | 70 5c 78 67 5a / Exhausted | 70 / Missing | 70 / Missing
70 5c 75 34 31 21 5a | 70 5c 75 34 31 21 5a / Exhausted | 70 / Missing | 70 / Missing
70 5c 55 30 30 30 30 30 30 34 5a | 70 5c 55 30 30 30 30 30 30 34 5a / Exhausted | 70 / Missing | 70 / Missing
70 5c 6e 5c 63 5c 78 67 | 70 0a / Stopped | 70 0a / Stopped | 70 0a / Stopped
70 5c 5c 63 5a | 70 5c 63 5a / Exhausted | 70 5c 63 5a / Exhausted | 70 5c 63 5a / Exhausted
5c 30 30 30 30 | 00 / Exhausted | 00 30 / Exhausted | 00 / Exhausted
[] | [] / Exhausted | [] / Exhausted | [] / Exhausted
61 00 ff 25 62 5a | 61 00 ff 25 62 5a / Exhausted | 61 00 ff 25 62 5a / Exhausted | 61 00 ff 25 62 5a / Exhausted
```

- Measured: GNU coreutils 9.7 `echo -e`, `printf` with a single format
  operand, and `printf '%b'` with a single argument. The original AC-0
  rows were measured in `LC_ALL=C`; the scalar rows use `LC_ALL=C.UTF-8`.
  For GNU `echo -e`, remove only the tool's appended LF on exhaustion.
  A reached `\c` suppresses that LF and exits 0; GNU `printf` exits 1 on
  either malformed ending, after writing the listed prefix. Its message
  is `missing hexadecimal number in escape` or `invalid universal
  character name` followed by the normalized spelling. These messages
  and exit statuses ground the tags but are not fields of the result.
- Claimed: the decoder yields these bytes and outcomes independently of
  locale. The `\u00e9` row deliberately follows the UTF-8 locale (`c3 a9`),
  not C-locale GNU (`\u00E9`). The three non-NFC scalars, in one row,
  distinguish direct scalar encoding from converting through `String`.
- Gap: the final row is Ken-only because argv cannot carry NUL; it also
  confirms that `%b` in plain input is not a conversion. The vectors do
  not prove any of the five general laws or exercise whole-tool behavior.

The `5c 30 31 30 31` row (`\0101`) detects giving FORMAT the leading-zero
marker. The `5c 78 34 31 34` row (`\x414`) detects taking a third hex
digit. Both have nearby controls for legal short escapes.
