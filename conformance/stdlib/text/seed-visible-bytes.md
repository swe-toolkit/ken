# `Data.Text.Visible` conformance seed

Format: [conformance case format](../../README.md).
Spec: [§85](../../../spec/50-stdlib/85-visible-bytes.md).
Frame: SPEC-DATA-TEXT-VISIBLE-BYTES and AC-0 ruling `evt_61d0pmyqgfb5x`.

These are normative compatibility vectors and structural cases. The
reference for the display bytes is GNU coreutils 9.7 `cat` under
`LC_ALL=C`, using only its input and output. The structural state
expectations are derived from §85. Evaluating these cases in Ken awaits
`Data.Text.Visible`; the finite cases do not prove the Completion laws.

## stdlib/text/visible-bytes-rendering

- spec: §85.1–§85.4.
- given: evaluate `visible_list` in each mode on `bytes_to_list` of the
  exact input. Compare to `bytes_to_list` of the expected bytes. For R04
  and R08 also compare the `visible_bytes` wrapper to the same exact
  expected byte string.
- expect: the complete output, without omitting LF, spaces or raw bytes.
  Modes list enabled flags; all omitted flags are false. `plain` means
  all three flags are false. `P` is `b"a\tb\x01\x7f\x89\x8a\xff\r\n"`.
- why: the low HT/LF exceptions, high-byte caret rule, and raw mode
  cannot be distinguished by testing printable ASCII alone.

| ID | Mode | Input | Expected |
| --- | --- | --- | --- |
| R01 | `-v` | `b" !A^~\n"` | `b" !A^~\n"` |
| R02 | `-v` | `b"a\tb\n"` | `b"a\tb\n"` |
| R03 | `-vT` | `b"a\tb\n"` | `b"a^Ib\n"` |
| R04 | `-E` | `b"a\tb\n"` | `b"a\tb$\n"` |
| R05 | `-v` | `b"\x00\x01\x1b\x1f\r\x7f"` | `b"^@^A^[^_^M^?"` |
| R06 | `-v` | `b"\x80\x89\x8a\x9f\xa0\xc3\xa9\xfe\xff"` | `b"M-^@M-^IM-^JM-^_M- M-CM-)M-~M-^?"` |
| R07 | `-vT` | `b"\x89\x8a"` | `b"M-^IM-^J"` |
| R08 | `-vTE` | `b"\x89\x8a\r\n"` | `b"M-^IM-^J^M$\n"` |
| R09 | `-v` | `b"^A"` | `b"^A"` |
| R10 | `-v` | `b"\x01"` | `b"^A"` |
| R11 | `-E` | `P` | `b"a\tb\x01\x7f\x89\x8a\xff^M$\n"` |
| R12 | `-T` | `P` | `b"a^Ib\x01\x7f\x89\x8a\xff\r\n"` |
| R13 | `-TE` | `P` | `b"a^Ib\x01\x7f\x89\x8a\xff^M$\n"` |
| R14 | `plain` | `P` | `P` |
| R15 | `-vE` | `P` | `b"a\tb^A^?M-^IM-^JM-^?^M$\n"` |
| R16 | every mode | `b""` | `b""` |
| R17 | `-v` | `b"\n"` | `b"\n"` |

For the CLI flag mapping, check `-A` against R08, `-e` against R15,
and `-t` against R03 on the same input. R06/R07 isolate the high HT
exception from the `-T` flag; R09/R10 show why there is no decode law.

## stdlib/text/visible-bytes-caret-and-byte

- spec: §85.1, §85.4.1, §85.4.2 L13, and §85.5.
- given: observe the direct `caret_byte` results for HT, LF, DEL,
  `0x89`, `0x8a`, `0xa0`, `0xff`, and the low control `0x01`.
- expect: `b"^I"`, `b"^J"`, `b"^?"`, `b"M-^I"`, `b"M-^J"`,
  `b"M- "`, `b"M-^?"`, and `b"^A"`, respectively.
- why: the mode-sensitive operation cannot substitute for the low
  caret argument in L4. In mode `-v` with neither other flag set,
  `visible_byte` of HT and LF gives `b"\t"` and `b"\n"` instead.

The direct caret observations compare evaluated byte results. In
particular, a high-byte observation does not supply a kernel proof of
L4's `low` premise.

In the catalog test, evaluate `visible_byte` on each byte and
`visible_list` on its singleton list, for all 256 byte values in all
eight modes. Compare both results to §85.1's four caret cases and
HT/LF exceptions, not just to each other. With `-v` on, test that every
byte in each evaluated output is printable ASCII, LF, or HT only with
`-T` off. This is an evaluated bound on the stated population, not a
proof for arbitrary lists. R11 is a raw-output control when `-v` is off.
The next case varies adjacency, which singletons cannot test.

## stdlib/text/visible-bytes-cr-stream

- spec: §85.2–§85.4.2.
- given: render with `MkVisibleMode False False True` (`-E` alone).
  C01–C04 use `visible_list`. For C05, compare a whole call on the
  concatenated bytes and stepping across the given file boundary.
- expect: exact complete output, with raw CR distinct from ASCII `^M`.
- why: only CR immediately preceding LF is replaced, and the lookahead
  is over the output stream's input bytes, not just a chunk or file.

| ID | Input | Expected |
| --- | --- | --- |
| C01 | `b"a\rb\n"` | `b"a\rb$\n"` |
| C02 | `b"a\r\r\n"` | `b"a\r^M$\n"` |
| C03 | `b"a\r"` (EOF) | `b"a\r"` |
| C04 | `b"\r\n\r\n"` | `b"^M$\n^M$\n"` |
| C05 | `b"a\r"` then `b"\nb\n"` | `b"a^M$\nb$\n"` |
| C06 | `b"\r\n"` | `b"^M$\n"` |

For C05, `visible_step` on `b"a\r"` from `visible_start` emits `b"a"`
and holds one CR. Stepping on the second part emits `b"^M$\nb$\n"`
and clears the state. Finish then emits nothing. Step over the joined
input must give `MkVisibleStep` with the concatenation of those
emissions and the same cleared state. Finishing/resetting at the
boundary instead gives `b"a\r$\nb$\n"`; the exact outputs differ.

For C03, the step emits `b"a"` and holds CR, and finishing emits a
single raw CR, not caret CR, `$` or LF. An empty chunk from either
state emits nothing and returns that same state. To exercise L12 from
an already-held state, split C06 as `b"\r"` then `b"\n"` and start
held. The first step emits raw `b"\r"` and is still held, the second
emits `b"^M$\n"` and is cleared. The joined step from that state emits
`b"\r^M$\n"` and is cleared. This models a CR held from prior input.
For an explicitly supplied held state with all flags off, stepping on
`b"\n"` instead emits `b"^M\n"` and clears it. Starting cleared with
those flags emits just `b"\n"`; the held-state rule processes the
supplied state even though that mode cannot create a held CR.

## stdlib/text/visible-bytes-refused-twins

- spec: §85.4.1 L2/L4, §85.4.2 L9/L13, and the tested bound in §85.5.
- given: change only the stated operation at its seam. Keep inputs,
  assertions and other flags unchanged. The changed operation must
  still evaluate; import, check or evaluation failure is not a byte
  mismatch. Restore and require the honest result again.
- expect: reject the exact wrong output at the stated assertion.
- why: printable-output alone admits some wrong caret spellings.

| Twin | Honest control | Refused result and assertion |
| --- | --- | --- |
| T01: preserve HT after `M-` | `caret_byte 0x89` and its `-v` rendering give `b"M-^I"`; the computed low byte is `0x09` | `b"M-\t"` disagrees with L4's expected form at this input: the high test on the input is true and on the computed low byte is false. L2 gives `^I` for that low control. With `-T` off both spellings satisfy L13's bound and the tested bound, so compare exact bytes. |
| T02: add `0x41` instead of `0x40` for low controls | `caret_byte 0x01` and R10 give `b"^A"` | The in-range `0x42` gives `b"^B"`, which disagrees with L2. Both outputs satisfy L13's bound and the tested bound; the exact spelling distinguishes them. |
| T03: skip CR lookahead when `-v` is off and `-E` on | C06 gives `b"^M$\n"` for successive bytes with Int codes 13 and 10 | `b"\r$\n"` disagrees with L9 on those codes in CR mode; the standalone CR of C03 still renders raw. |
