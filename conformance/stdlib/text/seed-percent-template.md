# Percent template conformance seed

Record the exact segmentation, not the client's rendering. See
[§94](../../../spec/50-stdlib/94-percent-template.md).

## stdlib/text/percent-template-vectors

- spec: §94.1–3.
- promise: normative scanner vectors for the stat and date dialects.
- given: The bytes in each Template cell, with no appended newline, `+`
  argument marker, or NUL terminator. Run `scan_percent_template` once
  with `stat_percent_dialect` and once with `date_percent_dialect`.
- expect: The complete ordered lists of segments in the table.
- why: Verify dialect boundaries independently of rendering, including
  rejected modifier lookahead, unfinished directives, and restart.

`L(text)` is `PercentLiteral`. `D(f|w|p|m|c)` is `PercentDirective`
with prefix flags `f`, width digits `w`, precision `p`, modifier bytes
`m`, and final `c`. `U(f|w|p|m)` is `PercentUnfinished`. An empty
precision field means `None`; `.` means `Some Nil`; `.3` means `Some`
with the one digit `3`. Other empty prefix fields are empty byte lists.

| Template | Stat segments | Date segments |
| --- | --- | --- |
| `%%` | <code>D(&#124;&#124;&#124;&#124;%)</code> | <code>D(&#124;&#124;&#124;&#124;%)</code> |
| `x%` | <code>L(x) U(&#124;&#124;&#124;)</code> | <code>L(x) U(&#124;&#124;&#124;)</code> |
| `%-` | <code>U(-&#124;&#124;&#124;)</code> | <code>U(-&#124;&#124;&#124;)</code> |
| `%5` | <code>U(&#124;5&#124;&#124;)</code> | <code>U(&#124;5&#124;&#124;)</code> |
| `%5%` | <code>D(&#124;5&#124;&#124;&#124;%)</code> | <code>U(&#124;5&#124;&#124;) U(&#124;&#124;&#124;)</code> |
| `%Q` | <code>D(&#124;&#124;&#124;&#124;Q)</code> | <code>D(&#124;&#124;&#124;&#124;Q)</code> |
| `%5Q` | <code>D(&#124;5&#124;&#124;&#124;Q)</code> | <code>D(&#124;5&#124;&#124;&#124;Q)</code> |
| `%_5s` | <code>D(&#124;&#124;&#124;&#124;_) L(5s)</code> | <code>D(_&#124;5&#124;&#124;&#124;s)</code> |
| `%_5d` | <code>D(&#124;&#124;&#124;&#124;_) L(5d)</code> | <code>D(_&#124;5&#124;&#124;&#124;d)</code> |
| `%.3X` | <code>D(&#124;&#124;.3&#124;&#124;X)</code> | <code>D(&#124;&#124;&#124;&#124;.) L(3X)</code> |
| `%.X` | <code>D(&#124;&#124;.&#124;&#124;X)</code> | <code>D(&#124;&#124;&#124;&#124;.) L(X)</code> |
| `%5:z` | <code>D(&#124;5&#124;&#124;&#124;:) L(z)</code> | <code>D(&#124;5&#124;&#124;:&#124;z)</code> |
| `%:d` | <code>D(&#124;&#124;&#124;&#124;:) L(d)</code> | <code>D(&#124;&#124;&#124;&#124;:) L(d)</code> |
| `%Hd` | <code>D(&#124;&#124;&#124;H&#124;d)</code> | <code>D(&#124;&#124;&#124;&#124;H) L(d)</code> |
| `%Hs` | <code>D(&#124;&#124;&#124;&#124;H) L(s)</code> | <code>D(&#124;&#124;&#124;&#124;H) L(s)</code> |
| `%E5y` | <code>D(&#124;&#124;&#124;&#124;E) L(5y)</code> | <code>D(&#124;&#124;&#124;E&#124;5) L(y)</code> |
| `%EOy` | <code>D(&#124;&#124;&#124;&#124;E) L(Oy)</code> | <code>D(&#124;&#124;&#124;E&#124;O) L(y)</code> |
| `%::::z` | <code>D(&#124;&#124;&#124;&#124;:) L(:::z)</code> | <code>D(&#124;&#124;&#124;::::&#124;z)</code> |
| `%5Ey` | <code>D(&#124;5&#124;&#124;&#124;E) L(y)</code> | <code>D(&#124;5&#124;&#124;E&#124;y)</code> |
| `%--5s` | <code>D(--&#124;5&#124;&#124;&#124;s)</code> | <code>D(--&#124;5&#124;&#124;&#124;s)</code> |
| `%-_d` | <code>D(-&#124;&#124;&#124;&#124;_) L(d)</code> | <code>D(-_&#124;&#124;&#124;&#124;d)</code> |
| `%_-d` | <code>D(&#124;&#124;&#124;&#124;_) L(-d)</code> | <code>D(_-&#124;&#124;&#124;&#124;d)</code> |
| `%5%Y` | <code>D(&#124;5&#124;&#124;&#124;%) L(Y)</code> | <code>U(&#124;5&#124;&#124;) D(&#124;&#124;&#124;&#124;Y)</code> |
| `%E:z` | <code>D(&#124;&#124;&#124;&#124;E) L(:z)</code> | <code>D(&#124;&#124;&#124;E:&#124;z)</code> |
| `%:Ez` | <code>D(&#124;&#124;&#124;&#124;:) L(Ez)</code> | <code>D(&#124;&#124;&#124;&#124;:) L(Ez)</code> |
| `%I10s` | <code>D(I&#124;10&#124;&#124;&#124;s)</code> | <code>D(&#124;&#124;&#124;&#124;I) L(10s)</code> |
| `%10%%` | <code>D(&#124;10&#124;&#124;&#124;%) U(&#124;&#124;&#124;)</code> | <code>U(&#124;10&#124;&#124;) D(&#124;&#124;&#124;&#124;%)</code> |
| `%HLd` | <code>D(&#124;&#124;&#124;&#124;H) L(Ld)</code> | <code>D(&#124;&#124;&#124;&#124;H) L(Ld)</code> |
| `%10::d` | <code>D(&#124;10&#124;&#124;&#124;:) L(:d)</code> | <code>D(&#124;10&#124;&#124;&#124;:) L(:d)</code> |
| `%Lr` | <code>D(&#124;&#124;&#124;L&#124;r)</code> | <code>D(&#124;&#124;&#124;&#124;L) L(r)</code> |
| `%005d` | <code>D(00&#124;5&#124;&#124;&#124;d)</code> | <code>D(00&#124;5&#124;&#124;&#124;d)</code> |
| `%2000000000Y` | <code>D(&#124;2000000000&#124;&#124;&#124;Y)</code> | <code>D(&#124;2000000000&#124;&#124;&#124;Y)</code> |

The long width row is a scanner-only case: all ten width digits remain
bytes. Do not run a renderer to test it. The other rows are grounded in
GNU coreutils 9.7 binary observations with `LC_ALL=C` and `TZ=UTC0`:
`date` is set to `2024-02-09T00:00:00Z`; the `stat` input is a regular
three-byte file with access timestamp `1709168523`. `%Hd` prints a
device major number, which need not be zero. Rendering and padding
help distinguish boundaries but are not assertions in this seed.

Four rows distinguish plausible wrong dialects:

- `%_5s` in stat: `_` ends the directive; `5s` stays literal.
- `%5:z` in date: the colon belongs to the directive that ends with `z`.
- `%5%Y` in date: `%5` is unfinished; the next `%` opens `%Y`.
- `%E:z` in date: `E` and `:` are both modifiers, in that order.

Losslessness alone would accept all four wrong splits.
