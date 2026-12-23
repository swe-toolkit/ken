# Basic regular expressions over bytes

Format: `../../README.md`.
Spec: `spec/50-stdlib/98-basic-regex.md`.

The fixed inputs from SPEC-DATA-TEXT-BASIC-REGEX and the amended contract
(`evt_5vhb12mtw9c2v`, incorporating `evt_2bsxxnbc09ney`) were run against GNU
coreutils `csplit` 9.7 with `LC_ALL=C`, using `csplit -s in '%PATTERN%'` and a
single input line followed by LF. The direct-edge and unfinished-bracket
correction (`evt_3e5qskgjs8hcm`) was checked the same way. The Ken rows
below are byte fixtures; the
test needs no GNU executable. The plain-pattern, extra collating-endpoint
and error-order controls also follow §98 directly. No GNU source was used.

Each decision row names its Rust fixture in
`cat_data_text_basic_regex::basic_regex_matches_the_byte_contract`.
Backslashes in code spans are literal bytes. `<empty>` is the empty byte
list; `<HH>` denotes the byte with that hexadecimal value where shown.
The line column excludes LF. A dash there means parse only. `True` and
`False` mean a successful parse and the corresponding search decision.
`Err` requires the named constructor, not a successful parse with `False`.

## stdlib/text/basic-regex-repetition

- spec: §2.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: a postfix operator binds to its preceding atom, and a bounded interval
  stops at its upper bound. Bare `+` and a leading escaped `{` are literal.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `plus` | `^a\+$` | `aa` | `True` |
| `optional` | `^a\?$` | `a` | `True` |
| `double_star` | `^a**$` | `aaa` | `True` |
| `bare_plus` | `^a+$` | `a+` | `True` |
| `leading_brace` | `^\{$` | `{` | `True` |
| `range_interval` | `^a\{2,3\}$` | `aaa` | `True` |
| `no_lower` | `^a\{,2\}$` | `aa` | `True` |
| `no_upper` | `^a\{2,\}$` | `aaaaa` | `True` |
| `too_many_pieces` | `^a\{2,3\}$` | `aaaa` | `False` |

## stdlib/text/basic-regex-leading-quantifiers

- spec: §2.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: a branch or group with no preceding atom preserves a leading quantifier
  byte. A second quantifier may apply to that literal. Reading `*` as
  repetition after `^` must make `leading_star` return `False`.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `leading_star` | `^*a$` | `*a` | `True` |
| `group_leading_star` | `^\(*a\)$` | `*a` | `True` |
| `plus_of_leading_star` | `^*\+$` | `**` | `True` |
| `leading_plus` | `^\+$` | `+` | `True` |
| `leading_question` | `^\?$` | `?` | `True` |
| `absolute_start_leading_star` | `` \`\*a$ `` | `*a` | `True` |
| `absolute_start_bare_star` | `` \`*a$ `` | `*a` | `True` |

## stdlib/text/basic-regex-anchor-positions

- spec: §2, §4.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: a misplaced caret or dollar is literal, even when a valid anchor occurs
  elsewhere. `$*` is pinned both as in the ruling and in an anchored pattern
  with a required following byte, so zero repetitions alone cannot explain
  the consuming case. A start anchor never holds inside a line.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `inner_caret` | `^a^b$` | `a^b` | `True` |
| `inner_dollar` | `^a$b$` | `a$b` | `True` |
| `group_caret` | `\(^a\)` | `a` | `True` |
| `branch_caret` | `a\<7C>^b` | `b` | `True` |
| `literal_second_caret` | `^^a` | `^a` | `True` |
| `second_caret_required` | `^^a` | `a` | `False` |
| `dollar_repeated` | `$*` | `$$` | `True` |
| `dollar_repeated_consumes` | `^$*a$` | `$a` | `True` |
| `dollar_repeated_empty` | `^$*a$` | `a` | `True` |
| `dollar_repeated_nonmember` | `^$*a$` | `xa` | `False` |
| `absolute_anchors` | `` \`a\' `` | `a` | `True` |
| `nullable_before_start` | `x*\(^a\)` | `a` | `True` |
| `no_inner_anchor` | `x*\(^a\)` | `xa` | `False` |

## stdlib/text/basic-regex-stacked-edges

- spec: §4.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: two assertions may need the same position, including at opposite line
  ends of empty text and at the end of a word. Emitting only one gap cell
  per position must make `twice_start` return `False`.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `twice_start` | `^\(^a\)` | `a` | `True` |
| `twice_end` | `\(a$\)$` | `a` | `True` |
| `empty_end_start` | `\($\)\(^\)` | `<empty>` | `True` |
| `twice_word` | `\(a\>\)\(\b b\)` | `a b` | `True` |
| `opposite_edge_empty` | `\B` | `<empty>` | `True` |

## stdlib/text/basic-regex-bracket-members

- spec: §2.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: first `]`, final `-`, and `\` can be members. Closing at the first `]`
  must make `first_bracket` return `False`. Complement, reversed ranges,
  and collating versus equivalence members are separately pinned.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `first_bracket` | `^[]a]$` | `]` | `True` |
| `final_dash` | `^[a-]$` | `-` | `True` |
| `literal_backslash` | `^[a\]$` | `\` | `True` |
| `digit_class` | `^[[:digit:]]$` | `7` | `True` |
| `collating_symbol` | `[[.a.]]` | `a` | `True` |
| `equivalence_class` | `[[=a=]]` | `a` | `True` |
| `reversed_set_exit` | `^[^]a]$` | `]` | `False` |
| `reversed_range` | `^[z-a]$` | `b` | `False` |
| `collation_range` | `^[[.a.]-c]$` | `b` | `True` |
| `dash_range` | `^[--/]$` | `.` | `True` |
| `percent_dash_range` | `^[%--]$` | `+` | `True` |
| `bracket_range` | `^[]-a]$` | `_` | `True` |
| `range_on_both_collating_endpoints` | `^[[.a.]-[.c.]]$` | `b` | `True` |

## stdlib/text/basic-regex-byte-classes-and-escapes

- spec: §2, §4.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: classes use C-locale byte membership; dot excludes NUL, but class
  complements include it when the original class excludes it. Word
  neighbours distinguish a true word edge from an interior position.
  Ordinary escapes do not introduce C escape syntax.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `word_nonalpha` | `^\w$` | `_` | `True` |
| `not_word` | `^\W$` | `.` | `True` |
| `space_tab` | `^\s$` | `<09>` | `True` |
| `word_start_end` | `\<ab\>` | `x.ab.y` | `True` |
| `inside_word` | `\bab\b` | `xab` | `False` |
| `wildcard_high` | `^.$` | `<FF>` | `True` |
| `wildcard_two` | `^.$` | `ab` | `False` |
| `wildcard_zero` | `^a.b$` | `a<00>b` | `False` |
| `wildcard_only_zero` | `^.$` | `<00>` | `False` |
| `unknown_escape` | `^\q$` | `q` | `True` |
| `escape_n` | `^\n$` | `n` | `True` |
| `complement_set_zero` | `^[^a]$` | `<00>` | `True` |
| `complement_word_zero` | `^\W$` | `<00>` | `True` |
| `complement_space_zero` | `^\S$` | `<00>` | `True` |
| `space_vt` | `^\s$` | `<0B>` | `True` |
| `space_ff` | `^\s$` | `<0C>` | `True` |
| `space_cr` | `^\s$` | `<0D>` | `True` |
| `no_space_zero` | `^\s$` | `<00>` | `False` |
| `escaped_zero` | `^\0$` | `0` | `True` |

## stdlib/text/basic-regex-empty-and-plain

- spec: §2, §4–§5.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: an empty branch or group denotes the empty word; plain patterns search
  for contiguous literal bytes, including NUL and a high byte.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `trailing_empty_branch` | `a\<7C>` | `<empty>` | `True` |
| `leading_empty_branch` | `\<7C>a` | `<empty>` | `True` |
| `empty_group` | `\(\)` | `<empty>` | `True` |
| `plain_inside` | `ab+` | `Yab+X` | `True` |
| `plain_absent` | `ab+` | `abx` | `False` |
| `plain_empty` | `<empty>` | `an input` | `True` |
| `plain_high_nul` | `<FF><00>` | `a<FF><00>z` | `True` |

## stdlib/text/basic-regex-quantifiers-after-direct-edges

- spec: §2, §4.
- given: the pattern and line bytes in the table.
- expect: the successful parse and search decision shown for each row.
- why: a quantifier after a direct edge starts a literal atom. The anchored
  star row must consume `*`; without the anchors, repeating the edge zero
  times could also return `True` on `a*`. The no-star rows guard against
  that empty match. A group containing an edge is still repeatable.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `direct_word_edge_star_anchored` | `^a\b*$` | `a*` | `True` |
| `direct_word_edge_star` | `\b*` | `a*` | `True` |
| `direct_word_edge_brace` | `\b\{2\}` | `a{2}` | `True` |
| `direct_word_edge_plus` | `\b\+` | `a+` | `True` |
| `direct_word_edge_question` | `\b\?` | `a?` | `True` |
| `absolute_end_star` | `\'*` | `a` | `False` |
| `inner_absolute_start_star` | `` a\`* `` | `a` | `False` |
| `grouped_word_edge_star` | `\(\b\)*a` | `ba` | `True` |
| `direct_word_start_no_star` | `\<*a` | `a` | `False` |
| `direct_word_edge_empty_no_star` | `\b*` | `<empty>` | `False` |
| `direct_word_edge_no_star` | `\b*` | `a` | `False` |

## stdlib/text/basic-regex-back-reference

- spec: §2–§3.
- given: `^\(a\)\1$`.
- expect: `Err BackReference`.
- why: GNU matches this pattern on `aa`, but Ken refuses back-references
  instead of admitting a non-regular feature into the matcher.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `valid_gnu_backref` | `^\(a\)\1$` | — | `Err BackReference` |

## stdlib/text/basic-regex-expansion-limits

- spec: §2–§3.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: GNU accepts 255 and 256 (its numeric ceiling is 32,767) and matches the
  nested interval on 4,160 `a` bytes. Ken allows 255, rejects 256, and
  rejects 65 × 64 atoms before expanding the plan. These are parse-only
  checks; inspecting the compact plan is what locates the allocation guard.
  In Ken, the bound check also takes priority over descending order.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `bound_255` | `^a\{255\}$` | — | `Ok` |
| `bound_256` | `^a\{256\}$` | — | `Err TooBig` |
| `nested_oversize` | `^\(a\{65\}\)\{64\}$` | — | `Err TooBig` |
| `interval_huge` | `a\{99999\}` | — | `Err TooBig` |
| `interval_bound_before_order` | `a\{99999,2\}` | — | `Err TooBig` |

## stdlib/text/basic-regex-incomplete-and-bad-intervals

- spec: §2–§3.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: the escaped closer must exist before the content is checked. In
  `interval_escaped_backslash` two backslashes form a pair, leaving `}`
  unescaped. A complete delimiter does not excuse empty, bad, or descending
  bounds. In Ken, malformed content takes priority over the bound check.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `interval_no_content` | `a\{` | — | `Err UnmatchedInterval` |
| `interval_no_end` | `a\{1` | — | `Err UnmatchedInterval` |
| `interval_junk_then_eof` | `a\{1x` | — | `Err UnmatchedInterval` |
| `interval_unescaped_end` | `a\{1}` | — | `Err UnmatchedInterval` |
| `interval_escaped_backslash` | `a\{1\\}` | — | `Err UnmatchedInterval` |
| `interval_bad_content` | `a\{x\}` | — | `Err BadInterval` |
| `interval_empty` | `a\{\}` | — | `Err BadInterval` |
| `interval_descending` | `a\{3,2\}` | — | `Err BadInterval` |
| `interval_syntax_before_bound` | `a\{99999x\}` | — | `Err BadInterval` |

## stdlib/text/basic-regex-other-parse-errors

- spec: §2–§3.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: group ends, incomplete groups or sets, unknown classes, invalid range
  endpoints and collating names, and a trailing escape remain distinct.
  A bracket opener with no member is unfinished; a literal first `]` is
  already a member, so a missing closer there is `UnmatchedBracket`.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `open_group` | `\(a` | — | `Err UnmatchedGroup` |
| `close_group` | `a\)` | — | `Err UnmatchedGroupEnd` |
| `bracket_unclosed` | `[a` | — | `Err UnmatchedBracket` |
| `bracket_unclosed_first_member` | `[]` | — | `Err UnmatchedBracket` |
| `bracket_unclosed_negated_first_member` | `[^]` | — | `Err UnmatchedBracket` |
| `bracket_open_only` | `[` | — | `Err UnfinishedBracket` |
| `bracket_negated_open_only` | `[^` | — | `Err UnfinishedBracket` |
| `bracket_open_in_group` | `\([` | — | `Err UnfinishedBracket` |
| `class_unknown` | `[[:foo:]]` | — | `Err BadClassName` |
| `class_left_end` | `[[:digit:]-a]` | — | `Err BadRangeEnd` |
| `class_right_end` | `[a-[:digit:]]` | — | `Err BadRangeEnd` |
| `equivalence_left_end` | `[[=a=]-z]` | — | `Err BadRangeEnd` |
| `equivalence_right_end` | `[a-[=z=]]` | — | `Err BadRangeEnd` |
| `range_chained` | `[a-c-e]` | — | `Err BadRangeEnd` |
| `collation_long` | `[[.ab.]]` | — | `Err BadCollation` |
| `slash_final` | `a\` | — | `Err TrailingBackslash` |

## stdlib/text/basic-regex-reading-order

- spec: §3.
- given: the pattern and line bytes in the table.
- expect: the parse or search result in the table.
- why: an earlier unsupported escape or invalid range end wins over a later
  error; this is Ken’s ordering, not a GNU compatibility promise.

| Fixture | Pattern | Line | Result |
|---|---|---|---|
| `read_order_backref_first` | `\1[` | — | `Err BackReference` |
| `read_order_bad_range_first` | `[a-c-e]\1` | — | `Err BadRangeEnd` |

## stdlib/text/basic-regex-error-bytes

- spec: §3.
- given: each `BasicRegexError` constructor passed to `basic_regex_error_text`.
- expect: exactly the bytes below, with no added prefix or line ending.
- why: clients attach diagnostic context, without parsing a message to
  recover the reason.

| Constructor | Exact bytes |
|---|---|
| `UnmatchedGroup` | `Unmatched ( or \(` |
| `UnmatchedGroupEnd` | `Unmatched ) or \)` |
| `UnmatchedInterval` | `Unmatched \{` |
| `BadInterval` | `Invalid content of \{\}` |
| `TooBig` | `Regular expression too big` |
| `UnmatchedBracket` | `Unmatched [, [^, [:, [., or [=` |
| `BadClassName` | `Invalid character class name` |
| `BadRangeEnd` | `Invalid range end` |
| `BadCollation` | `Invalid collation character` |
| `TrailingBackslash` | `Trailing backslash` |
| `BackReference` | `Back-references are not supported` |
| `UnfinishedBracket` | `Invalid regular expression` |

## stdlib/text/basic-regex-completion-laws

- spec: §5.
- given: the checked imports of `Data.Text.BasicRegex`, then the package.
- expect: the six named laws are public checked definitions; the set of
  trusted identities is unchanged by loading the package.
- why: the concrete rows do not stand in for a proof of the general
  occurrence, substring, or piece-count statements.
- test: `basic_regex_exports_checked_laws_without_new_trust` in
  `cat_data_text_basic_regex`.
