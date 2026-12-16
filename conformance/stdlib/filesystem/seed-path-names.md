# `Capability.Filesystem.Path.Name` conformance seed

These are structured expected values for the raw-byte operations in
[§83](../../../spec/50-stdlib/83-path-names.md). Evaluate each row as a
closed `base_name` or `dir_name` result. All input and output literals are
exact `Bytes`; `\xHH` denotes one byte. The command's final output newline
is not part of a result. P01–P24 and S01–S05 are measured vectors; P25
and S06–S08 are derived from §83.1, not new GNU measurements.

## stdlib/filesystem/path-name-vectors

- spec: §83.1 and §83.4; the amended AC-2 frame and AC-0 ruling.
- promise: normative compatibility vector.
- given: Apply `base_name` and `dir_name` to each operand.
- expect: Each result is the exact byte string shown.
- why: These vectors pin empty and all-slash inputs and the behavior on
  ordinary, repeated-separator, root-attached, and dot-component paths.

| ID | Operand | `base_name` | `dir_name` |
| --- | --- | --- | --- |
| P01 | `b""` | `b""` | `b"."` |
| P02 | `b"/"` | `b"/"` | `b"/"` |
| P03 | `b"//"` | `b"/"` | `b"/"` |
| P04 | `b"///"` | `b"/"` | `b"/"` |
| P05 | `b"a"` | `b"a"` | `b"."` |
| P06 | `b"a/"` | `b"a"` | `b"."` |
| P07 | `b"a//"` | `b"a"` | `b"."` |
| P08 | `b"/a"` | `b"a"` | `b"/"` |
| P09 | `b"/a/"` | `b"a"` | `b"/"` |
| P10 | `b"//a"` | `b"a"` | `b"/"` |
| P11 | `b"///a"` | `b"a"` | `b"/"` |
| P12 | `b"a/b"` | `b"b"` | `b"a"` |
| P13 | `b"a/b/"` | `b"b"` | `b"a"` |
| P14 | `b"/a/b//"` | `b"b"` | `b"/a"` |
| P15 | `b"a/b/c"` | `b"c"` | `b"a/b"` |
| P16 | `b"a//b/c"` | `b"c"` | `b"a//b"` |
| P17 | `b"//usr/lib"` | `b"lib"` | `b"//usr"` |
| P18 | `b"//usr//lib//"` | `b"lib"` | `b"//usr"` |
| P19 | `b"."` | `b"."` | `b"."` |
| P20 | `b".."` | `b".."` | `b"."` |
| P21 | `b"a/."` | `b"."` | `b"a"` |
| P22 | `b"x/.."` | `b".."` | `b"x"` |
| P23 | `b"a//b"` | `b"b"` | `b"a"` |
| P24 | `b"a///b//c///"` | `b"c"` | `b"a///b"` |
| P25 | `b"\xFF/a\xFE"` | `b"a\xFE"` | `b"\xFF"` |

The six additional AC-0 measured operands are all present: `a//b` is P23,
`//usr//lib//` is P18, `/a` is P08, `//a` is P10, `///a` is P11, and
`a///b//c///` is P24. The original frame rows and all §83.4 path examples
are retained in P01–P24. P25 is an additional derived case: the input
is not valid UTF-8, but both operations must preserve its exact component
and parent bytes rather than reject or replace them.

## stdlib/filesystem/path-name-suffix-vectors

- spec: §83.1 and §83.4; the amended AC-2 frame and AC-0 ruling.
- promise: normative compatibility vector.
- given: Apply `base_name` to the operand, then apply
  `strip_suffix suffix` to that result.
- expect: Both intermediate and final byte strings match the table.
- why: Suffix handling follows trailing-slash removal and preserves the
  name when the suffix is empty or consumes the whole name.

| ID | Operand | Suffix | `base_name` | After `strip_suffix` |
| --- | --- | --- | --- | --- |
| S01 | `b"a.txt"` | `b".txt"` | `b"a.txt"` | `b"a"` |
| S02 | `b".txt"` | `b".txt"` | `b".txt"` | `b".txt"` |
| S03 | `b"/x/y.c/"` | `b".c"` | `b"y.c"` | `b"y"` |
| S04 | `b"x.c"` | `b""` | `b"x.c"` | `b"x.c"` |
| S05 | `b"/"` | `b"/"` | `b"/"` | `b"/"` |
| S06 | `b"x.c"` | `b".txt"` | `b"x.c"` | `b"x.c"` |
| S07 | `b"x\xFE"` | `b"\xFE"` | `b"x\xFE"` | `b"x"` |
| S08 | `b"x\xFE"` | `b"\xFF"` | `b"x\xFE"` | `b"x\xFE"` |

S06 covers an absent nonempty suffix; S01 is its matching control. S07
and S08 keep the name fixed and vary one suffix byte, distinguishing a
byte-exact match from a byte-different absent suffix. These derived rows
exercise the raw-byte and absent-suffix clauses without adding a GNU
measurement.

## stdlib/filesystem/path-name-path-parent-twin

- spec: §83.3, `name_split`; AC-2 amended-frame twin 1.
- promise: normative compatibility vector.
- given: `dir_name b"//usr/lib"`; compare with the alternate
  `path_render (path_parent (path_parse b"//usr/lib"))`.
- expect: `dir_name` is `b"//usr"`. The path-parent alternate is
  `b"/usr"` and is refused by `name_split` with `d = b"//usr"`,
  `s = b"/"`, and `b = b"lib"`.
- why: The positive `dir_name` result preserves the two leading slashes;
  the structured-Path rendering does not. P17 is the same-input positive
  control, and P18 retains the measured trailing-slash variant.

## stdlib/filesystem/path-name-whole-suffix-twin

- spec: §83.3, `suffix_strip`; AC-2 amended-frame twin 2.
- promise: normative compatibility vector.
- given: `strip_suffix b".txt" b".txt"`, plus
  `strip_suffix b".txt" b"a.txt"` as a nonempty-remainder control.
- expect: The whole-name case returns `b".txt"`; an alternate that
  returns empty is refused by the no-nonempty-remainder arm of
  `suffix_strip`. The control returns `b"a"`.
- why: The two inputs distinguish retaining a whole-name match from
  removing a suffix whose remainder is nonempty. S01 and S02 also pin
  the corresponding client-level results after `base_name`.

## stdlib/filesystem/path-name-partial-separator-twin

- spec: §83.3, `name_split`; AC-2 amended-frame twin 3.
- promise: normative compatibility vector.
- given: `dir_name b"a//b"`; compare with an alternate that removes only
  the last separator slash. P12 is the single-slash positive control.
- expect: The required result for `a//b` is `b"a"`; the alternate
  `b"a/"` is refused by `name_split` with `d = b"a"`, `s = b"//"`,
  and `b = b"b"`. P12 returns `b"a"` for `a/b`.
- why: The law removes the entire nonempty slash run, not one slash.
  The result mismatch is on `dir_name`, not an import or evaluation error.

## stdlib/filesystem/path-name-root-as-bare-twin

- spec: §83.3, `name_root`; AC-2 amended-frame twin 4.
- promise: normative compatibility vector.
- given: `dir_name b"/a"`; compare with an alternate that treats the
  root-attached name as bare. P10 and P11 are additional root controls.
- expect: The required result for `/a` is `b"/"`; the alternate
  `b"."` is refused by `name_root` with `s = b"/"` and `b = b"a"`.
  P10 and P11 both return `b"/"`.
- why: The leading slash run is the entire prefix before the final
  component, so the parent is root rather than the bare-name result `.`.

## Provenance and execution boundary

The expected values rest on the first-party frame
(`docs/program/issues/SPEC-FILESYSTEM-PATH-BASENAME-DIRNAME.md`), its
amendment (`evt_144npnmd6wna9`), the AC-0 ruling (`evt_6sneg6t80dzsr`),
§83, and the byte rules stated there. P25 and S06–S08 are derived from
§83.1's raw-byte, exact-suffix, and absent-suffix behavior. The GNU 9.7
outputs are inherited black-box observations recorded by those artifacts;
this seed adds no new GNU measurement and does not claim source contact.
No Ken or seed execution, official conformance run, CI, publication, or
landing is claimed.
