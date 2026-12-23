# Basic regular expression match spans

Format: `../../README.md`.
Spec: `spec/50-stdlib/98-basic-regex.md` and
`spec/50-stdlib/61-formal-languages.md` §4.

These are contract fixtures for AC-0 `evt_41ydqnye3p9kf` and the CV plan
`evt_msxnnhk44hvq`. The external checks use GNU sed 4.9 for the first
substitution span and GNU `expr` 9.7 for the anchored length, with
`LC_ALL=C`. Their results inform the fixtures; neither tool is needed to
check a Ken result. In length mode, `expr` prints `0` for both no match
and an empty match. The Ken distinction is grounded in the denotation.
The generic observer rows follow §61.4. They are observable examples,
not proofs of the general laws.

## stdlib/text/basic-regex-match-span-byte-selection

- spec: §98.4–§98.5.
- given: parse each pattern with `basic_regex`. With the resulting `r`,
  call `basic_regex_match_span r line` and separately call
  `basic_regex_match_span (at_line_start r) line` on the same line.
- expect: each parse succeeds, and both span results equal the table.
  In each `None` column, `basic_regex_search` on that same expression
  and line is `False`; in each `Some` column it is `True`.
- why: choose the earliest start even if its match is empty or a later
  match is longer. Only then maximize length. The anchor restricts
  the whole expression to offset zero. Testing a candidate must not
  rebase either edge onto a cut in the subject.

Backslashes in the pattern column are literal bytes. `[]` is the empty
byte list, `hex:` gives raw byte values, and other inputs are ASCII.
A line has no trailing delimiter. `(s,n)` means `Some (ByteSpan s n)`.

```text
Row                    Line            Pattern        Anywhere  At start
longest_prefix         foobar          foo\|foobar    (0,6)     (0,6)
early_empty            aabb            b*             (0,0)     (0,0)
early_shorter          abxxbbb         ab\|b*         (0,2)     (0,2)
leading_gap            a               ^a             (0,1)     (0,1)
original_left          xab             ^ab\|b         (2,1)     None
original_right         ab              a\>\|b         (1,1)     None
last_possible_end      aXbX            .*X            (0,4)     (0,4)
true_end_required      abcd            abc$           None      None
later_literal          abc             b              (1,1)     None
absent_literal         abc             z              None      None
empty_subject          []              []             (0,0)     (0,0)
end_boundary           abc             $              (3,0)     None
byte_coordinates       hex:C3 A9 61     hex:61         (2,1)     None
```

`original_left` preserves the byte immediately before each candidate;
for example, offset one follows `x`, so `^ab` cannot match there.
In `original_right` the `b` after `a` prevents a word end at offset one.
Testing the candidate as an isolated `a` would instead admit `(0,1)`.
In `byte_coordinates`, two bytes precede `61`, not one, irrespective of
whether the client would decode `C3 A9` as one scalar.

The five mutation discriminators are required even with the completion
proofs left out of the mutated build. Each assertion checks the exact
`Option` and both byte coordinates, not merely search success:

- First accepted prefix: `longest_prefix` must return `(0,6)`, not `(0,3)`.
- Replace an earlier hit with a later one: `early_shorter` must return
  `(0,2)`, not any later `Some`, including a longer match at offset four.
- Omit leading `AnyGap*`: `leading_gap` must return `(0,1)` anywhere.
  The first of two start-gap cells may be skipped so that the assertion
  can take the last cell before `a`.
- Erase the previous byte: `original_left` must return `(2,1)`, not
  `(1,2)` from admitting `^ab` inside the line.
- Count gap cells as bytes: `leading_gap` must return `(0,1)`, not
  `(0,3)` from counting both start-gap cells and the one consuming cell.

## stdlib/formal-languages/regex-longest-prefix

- spec: §61.4.1–§61.4.3.
- given: call `regex_longest_prefix` directly, not the byte-span wrapper.
  Use `a = UInt8`, `c = ByteClass`, and `has = accepts_byte`. In the
  table, `literal(s)` is the concatenation of `Sym (Only b)` for each
  byte `b` of the ASCII string `s`, with the empty concatenation `Eps`.
- expect: the `Option Nat` in the final column.
- why: an accepted prefix need not be the whole input. The empty prefix
  can be the only accepted one; a hit later in the word is not a prefix.

| Row | Expression | Word | Result |
|---|---|---|---|
| `proper_prefix` | `literal(ab)` | `abc` | `Some 2` |
| `competing_prefixes` | `Alt (literal(foo)) (literal(foobar))` | `foobar` | `Some 6` |
| `only_empty_prefix` | `Eps` | `abc` | `Some 0` |
| `later_is_not_prefix` | `literal(b)` | `abc` | `None` |

## stdlib/text/basic-regex-match-span-group-refusal

- spec: §98.1–§98.3.
- given: the listed patterns, `basic_regex`, and the parser-aware
  `basic_regex_has_group` flag. For the `expr` policy, parse first;
  consult the flag only after `Ok`, then use the anchored span for an
  admitted pattern.
- expect: the parse and flag in the table. The client preserves parse
  errors, refuses valid grouped patterns, and does not refuse the
  accepted group-free controls. No client diagnostic spelling or
  process status is asserted here.
- why: the parsed expression erases group identity. Searching only
  for opener bytes misclassifies quoted or bracketed bytes. The flag
  is not proof of validity and must not mask the parser's typed error.

```text
Row                  Pattern   Parse                Flag   Client outcome
real_group           ^\(a\)b   Ok                   True   unsupported group
bracket_member       [\(]b     Ok                   False  proceed to span
quoted_backslash     a\\*(b    Ok                   False  proceed to span
quoted_then_optional  \\\?ab   Ok                   False  proceed to span
unclosed_group       \(a       Err UnmatchedGroup   True   preserve parse error
```

For `unclosed_group`, the flag is `True` if queried directly, because
an opener was recognized before the error at end of input. The client
must report the parse error instead. GNU `expr` prints `a` for the
`real_group` pattern on `ab`; refusing that group is deliberate, not an
attempt to reproduce the first-group text with a whole-match span.
