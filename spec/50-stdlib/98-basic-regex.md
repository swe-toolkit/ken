# Basic regular expressions over bytes

`Data.Text.BasicRegex` reads C-locale basic regular expressions over
`List UInt8`. It returns a typed error or an expression in the existing
`Algorithm.FormalLanguages.Regex` carrier ([§61.4][matcher]).
It can decide whether a line contains a match or return the
leftmost-longest byte span. The client supplies the line without its
delimiter and decides how to use the span or report errors. The package
neither performs I/O nor returns captures.

[matcher]: 61-formal-languages.md#4-regular-expressions-and-linear-matching

## 1. Public operations

```ken
pub data Edge = LineStart | LineEnd | WordStart | WordEnd | WordEdge | NotWordEdge
pub data Item c = Take c | At Edge
pub data ByteClass = Only UInt8 | OneOf Bool (List (Pair UInt8 UInt8))
pub data RegexMatchSpan = ByteSpan Nat Nat
export ByteSpan

pub fn basic_regex_match_span
  (r : Regex (Item ByteClass)) (line : List UInt8) : Option RegexMatchSpan
pub fn at_line_start (r : Regex (Item ByteClass)) : Regex (Item ByteClass)

pub fn basic_regex (pattern : List UInt8) : Result BasicRegexError (Regex (Item ByteClass))
pub fn basic_regex_has_group (pattern : List UInt8) : Bool
pub fn basic_regex_search (r : Regex (Item ByteClass)) (line : List UInt8) : Bool
pub fn basic_regex_error_text (e : BasicRegexError) : Bytes

pub fn accepts_byte (cls : ByteClass) (b : UInt8) : Bool
pub fn word_byte (b : UInt8) : Bool
```

`Only b` accepts precisely `b`. A `OneOf` accepts the union of its
inclusive unsigned ranges, or its complement if its Boolean is `True`.
A reversed range contributes no byte. A word byte is an ASCII letter,
digit, or underscore. A space byte is ASCII 9–13 or 32. Neither predicate
is locale dependent. The complement of a class includes zero whenever
the original class excludes it.

## 2. Reading the pattern

Unescaped ordinary bytes are literals. An expression is an alternation
of concatenations: `\|` separates alternatives, and `\(` and `\)` group.
An empty concatenation denotes the empty word, including an empty pattern,
empty group, or empty alternative. Postfix operators apply to the nearest
preceding atom or group; concatenation binds more tightly than alternation.
`*` admits zero or more repetitions, `\+` one or more, and `\?` zero or
one. A repeated `*` is accepted. Unescaped `+`, `?`, `{`, `}`, `(`, `)`,
and `|` are literal bytes.

`basic_regex_has_group` returns `True` if the parser recognizes a group
opener before encountering an error. It uses the opening-group syntax,
not a substring search: `\(` inside a bracket expression does not open a
group, and a quoted backslash followed by `(` does not open one either.
A `True` flag does not imply that the rest of the pattern is valid.
Clients that reject groups must call `basic_regex` first and preserve its
typed error. On a successful parse, `expr` uses the flag to refuse a
grouped pattern rather than return a whole-match length in place of GNU's
first-group text. Parentheses affect parsing but leave no capture marker
in the resulting expression.

- `^` is `LineStart` only at the start of the pattern, a group, or an
  alternative. In `^^a` only the first caret is an anchor. `$` is
  `LineEnd` only at the end or directly before `\)` or `\|`; `$*`
  repeats a literal dollar byte. The escapes `` \` `` and `\'` denote
  line start and end, respectively.
- At the start of an expression, or immediately after a zero-width test
  written directly (`^` or `$` as an anchor, `` \` ``, `\'`, `\<`, `\>`,
  `\b`, `\B`), `*`, `\+`, `\?`, and `\{` start a literal atom instead
  of repeating one. Thus `^*\+$` matches a line of one or more asterisks,
  and `\b*` finds an asterisk at a word edge. A test inside a group can
  be repeated, as in `\(\b\)*`.
- `.` is one byte other than zero. `\w` and `\s` are the word and space
  classes; `\W` and `\S` are their complements. `\<`, `\>`, `\b`, and
  `\B` are word start, word end, a word edge, and its negation.
- A backslash followed by `1`–`9` gives `BackReference`: general
  back-references do not denote regular languages. An otherwise
  unrecognized escape quotes its following byte. In particular `\0`,
  `\q`, and `\n` denote literal `0`, `q`, and `n`.

### Brackets

A bracket expression starts with `[`, optionally followed by `^` to
negate it. The first `]` in member position is literal; subsequent `]`
closes the expression. A final `-` and a `-` not between endpoints are
literal. A backslash inside a bracket expression is a byte, not an
escape. Each member contributes one byte or an inclusive range.

C-locale bracket classes use the spellings `[:alnum:]`, `[:alpha:]`,
`[:blank:]`, `[:cntrl:]`, `[:digit:]`, `[:graph:]`, `[:lower:]`,
`[:print:]`, `[:punct:]`, `[:space:]`, `[:upper:]`, and `[:xdigit:]`
inside the enclosing brackets. They use ASCII classes: `blank` is tab and
space; `cntrl` is 0–31 and 127; `graph` is 33–126; `print` is 32–126;
`punct` consists of graphical bytes other than letters and digits.
`alnum` is letters and digits, `alpha` letters, `lower` and `upper`
respectively lowercase and uppercase letters, `digit` decimal digits,
and `xdigit` adds `A`–`F` and `a`–`f` to the digits.

A collating member `[.x.]` is a single byte and can be a range endpoint.
`[=x=]` contributes a single-byte equivalence class, not a range endpoint.
A class or equivalence member as either endpoint, or a chained interval
such as `[a-c-e]`, gives `BadRangeEnd`. `[--/]`, `[%--]`, and `[]-a]` are
valid ranges. A collating or equivalence name of the wrong length gives
`BadCollation`; an unknown named class gives `BadClassName`.

### Intervals and limits

`x\{m\}`, `x\{m,n\}`, `x\{,n\}`, and `x\{m,\}` give exactly `m`,
from `m` through `n`, zero through `n`, and at least `m` pieces of `x`,
respectively. With a comma either absent lower field is zero and an
absent upper field is unbounded. Bounds contain only decimal digits.
First find the closing `\}` by reading backslash pairs; a closing brace
paired with another backslash is not a delimiter. Without that delimiter,
including in `a\{1\\}`, report `UnmatchedInterval` before inspecting the
contents. With it, bad content or descending bounds give `BadInterval`.

After checking the content's syntax, check both numeric bounds against
255 before comparing their order. A finite bound of 255 is allowed; a
larger number gives `TooBig`. This is below GNU's 32,767. Repetition that
would emit more than 4,096 atom occurrences also gives `TooBig`. For that
check, concatenation and
alternation add atom counts, finite repetition multiplies by the upper
bound, and unbounded repetition multiplies by the minimum plus one
copy under `Star`. Nested counts multiply. The parser checks the compact
plan before emitting copies. A zero-count repetition denotes the empty
word; a repeated all-empty plan need not be expanded.

## 3. Errors

Errors are detected in reading order, with incomplete groups diagnosed
when input ends. For intervals the delimiter is located before validating
or bounding the numbers. This ordering and the refusal of back-references
are Ken's contract, not a claim about GNU precedence. If the pattern ends
immediately after an opening `[` or its negation marker `[^`, report
`UnfinishedBracket`. If a bracket expression already has a member, as in
`[a`, `[]`, or `[^]`, but no closing delimiter, report `UnmatchedBracket`.
`basic_regex_error_text` returns only the following reason bytes, with no
quotes, prefix, or newline added.

| Constructor | Reason |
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

## 4. Independent language and search meaning

```ken
pub fn found_lang (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool)
  (r : Regex (Item c)) : Option a → List a → Option a → Omega
```

`found_lang a c has word r p u q` means that `u` matches `r` between the
neighbours `p` and `q`. `None` means there is no neighbour on that side.
`Fail` is `Bottom`; `Eps` says `u = []`. `Take s` requires exactly one
symbol `x` with `has s x = True`. `At e` requires `u = []` and the edge
test to hold. `LineStart` and `LineEnd` require absent left and right
neighbours respectively. `WordStart` requires a nonword left and a word
right neighbour; `WordEnd` reverses that test. `WordEdge` is either,
`NotWordEdge` neither. An absent neighbour is nonword, so an empty line
admits `NotWordEdge`.

`Alt` truncates an `Or`. `Cat` truncates `Joined`: two words join to `u`,
the left sees the first symbol of the right or `q` if empty, and the right
sees the last symbol of the left or `p` if empty. `Star` truncates
`Repeated`: a finite list of pieces concatenates to `u`, with each
piece seeing the nearest symbol on either side, passing across empty
pieces. The empty list of pieces witnesses the empty word. `Occurrence`
witnesses `before ++ found ++ after = line` and membership of `found`
between the last byte of `before` and the first of `after`, or absent
neighbours when those lists are empty.

`basic_regex_search` decides that occurrence proposition using
`accepts_byte` and `word_byte`. It adapts line bytes to consuming cells,
with a gap at each position that may test true. A gap names the two
neighbours and has twice as many cells as edge occurrences that hold
there. This permits a pattern to test one position more than once. With
word edges, an atom may skip gaps before its own test; with only line
anchors no gap is inserted inside the line and no skip is needed within
that translation. The Boolean search is unchanged by span selection.

`plain_pattern` is `True` exactly when the bytes contain none of `.`,
`[`, `\`, `^`, `$`, `*`. `plain_expression` forms the concatenation of
one literal atom per byte, with `Eps` for no bytes. `substring p line`
is `‖ Infix UInt8 (λw. Equal (List UInt8) w p) line ‖`, meaning that some
prefix and suffix surround exactly `p`.

`interval c r lower extra` expands `lower` required pieces followed by
at most `n` extra pieces if `extra = Some n`, or an unbounded `Star` if
`extra = None`. `IntervalPieces a l lower extra p u q` has the same
witness and boundary condition as `Repeated a l p u q`, with the added
proof that the list has at least `lower` pieces and at most `lower + n`
when `extra = Some n`. `interval_count` is that Ω count condition: strip
one piece per required count (failure if absent), then accept any
remainder for `None` or check it has at most `n` pieces for `Some n`.

### Spans and anchoring

`basic_regex_match_span r line` returns `Some (ByteSpan s n)` for the
least starting byte offset `s` of a match and the greatest matching byte
length `n` at that offset. Offsets are zero-based and include the end of
the line; neither coordinate counts Unicode scalars. A zero-length match
is `Some (ByteSpan s Zero)`, not `None`. A later match cannot win by
consuming more bytes. `None` means no match anywhere on the line.

`at_line_start r` is the concatenation of `Sym (At LineStart)` and `r`.
In `basic_regex_match_span (at_line_start r) line` only offset zero is
eligible; each alternative of `r` is subject to that restriction.
Either search tests edges against neighbours in the original line.
Cutting out a candidate match must not create a new edge.

```ken
pub data SpanAt
  (a : Type) (l : Option a → List a → Option a → Omega)
  (line : List a) (s : Nat) (n : Nat) : Type where {
  MkSpanAt : (before : List a) → (found : List a) → (after : List a) →
    Equal (List a) (list_append a before (list_append a found after)) line →
    Equal Nat (length a before) s → Equal Nat (length a found) n →
    l (previous_neighbour a (None a) before) found (next_neighbour a after (None a)) →
    SpanAt a l line s n
}
export MkSpanAt

pub fn span_lang (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) : Omega
```

`span_lang r line s n` is
`‖ SpanAt UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) line s n ‖`.
`SpanAt` is a `Type`-sorted witness of a match with the given coordinates;
its truncation is independent of the search and inhabits Ω at level zero.

Span selection first runs `basic_regex_search` to rule out a miss in one
scan. On a hit, it examines byte boundaries in order. At a boundary it
uses `regex_longest_prefix` on the adapted suffix, retaining the previous
byte and the gap labels from the original line. A match may begin within
that boundary's gap cells. These leading cells may be skipped, but no
byte may be skipped. Only consuming cells contribute to the match length;
extra gap cells cannot make one matching byte span longer than another.

For a fixed expression and an `n`-byte line, a candidate start costs
linear work in its remaining suffix, including the boundary itself.
A miss costs `O(n + 1)` work. With `at_line_start`, a hit succeeds at
start zero and a miss ends at the initial Boolean search, so the same
linear bound applies. An unrestricted hit may try a succession of
suffixes and takes `O((n + 1)^2)` work in the worst case. These are
structural work bounds, not timings.

## 5. Completion laws

All twelve laws must be kernel-checked with no new trust. The families
`Joined`, `Repeated`, `Occurrence`, `IntervalPieces`, and `SpanAt` inhabit
`Type` at level zero. Their truncated witness propositions and the
following implications inhabit Ω at level zero.

```ken
pub theorem basic_regex_search_sound (r : Regex (Item ByteClass)) (line : List UInt8) :
  Equal Bool (basic_regex_search r line) True →
  ‖ Occurrence UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) line ‖

pub theorem basic_regex_search_complete (r : Regex (Item ByteClass)) (line : List UInt8) :
  ‖ Occurrence UInt8 (found_lang UInt8 ByteClass accepts_byte word_byte r) line ‖ →
  Equal Bool (basic_regex_search r line) True

pub theorem basic_regex_plain_sound (p : List UInt8) (line : List UInt8) :
  Equal Bool (plain_pattern p) True →
  ‖ And (Equal (Result BasicRegexError (Regex (Item ByteClass))) (basic_regex p)
         (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
    (Equal Bool (basic_regex_search (plain_expression p) line) True → substring p line) ‖

pub theorem basic_regex_plain_complete (p : List UInt8) (line : List UInt8) :
  Equal Bool (plain_pattern p) True →
  ‖ And (Equal (Result BasicRegexError (Regex (Item ByteClass))) (basic_regex p)
         (Ok BasicRegexError (Regex (Item ByteClass)) (plain_expression p)))
    (substring p line → Equal Bool (basic_regex_search (plain_expression p) line) True) ‖

pub theorem interval_sound (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool)
  (r : Regex (Item c)) (lower : Nat) (extra : Option Nat) (p : Option a) (u : List a) (q : Option a) :
  found_lang a c has word (interval c r lower extra) p u q →
  ‖ IntervalPieces a (found_lang a c has word r) lower extra p u q ‖

pub theorem interval_complete (a : Type) (c : Type) (has : c → a → Bool) (word : a → Bool)
  (r : Regex (Item c)) (lower : Nat) (extra : Option Nat) (p : Option a) (u : List a) (q : Option a) :
  ‖ IntervalPieces a (found_lang a c has word r) lower extra p u q ‖ →
  found_lang a c has word (interval c r lower extra) p u q
```

`basic_regex_search_sound` gives a client independent evidence of an
occurrence; `basic_regex_search_complete` ensures a witnessed occurrence
cannot be missed. `basic_regex_plain_sound` guarantees a plain pattern
parses successfully and never finds anything other than that substring;
`basic_regex_plain_complete` ensures every such substring is found.
`interval_sound` lets a client recover the required count and boundary
conditions from an interval match; `interval_complete` accepts any
joined piece list satisfying those conditions.

### Span selection and anchoring laws

```ken
pub theorem basic_regex_match_span_sound
  (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) :
  Equal (Option RegexMatchSpan)
    (basic_regex_match_span r line) (Some RegexMatchSpan (ByteSpan s n)) →
  span_lang r line s n

pub theorem basic_regex_match_span_leftmost
  (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) (i : Nat) (k : Nat) :
  Equal (Option RegexMatchSpan)
    (basic_regex_match_span r line) (Some RegexMatchSpan (ByteSpan s n)) →
  span_lang r line i k → Equal Bool (leq_nat s i) True

pub theorem basic_regex_match_span_longest
  (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) (k : Nat) :
  Equal (Option RegexMatchSpan)
    (basic_regex_match_span r line) (Some RegexMatchSpan (ByteSpan s n)) →
  span_lang r line s k → Equal Bool (leq_nat k n) True

pub theorem basic_regex_match_span_none (r : Regex (Item ByteClass)) (line : List UInt8) :
  Equal (Option RegexMatchSpan) (basic_regex_match_span r line) (None RegexMatchSpan) →
  Equal Bool (basic_regex_search r line) False

pub theorem at_line_start_sound
  (r : Regex (Item ByteClass)) (line : List UInt8) (s : Nat) (n : Nat) :
  span_lang (at_line_start r) line s n →
  ‖ And (Equal Nat s Zero) (span_lang r line Zero n) ‖

pub theorem at_line_start_complete (r : Regex (Item ByteClass)) (line : List UInt8) (n : Nat) :
  span_lang r line Zero n → span_lang (at_line_start r) line Zero n
```

`basic_regex_match_span_sound` lets a client use the returned byte span as
an occurrence. `basic_regex_match_span_leftmost` excludes an earlier
start; `basic_regex_match_span_longest` excludes a longer match at that
start. `basic_regex_match_span_none` connects absence to the existing
Boolean search; together with search completeness it rules out any span.
`at_line_start_sound` restricts an anchored witness to offset zero
without changing the match, and `at_line_start_complete` retains every
match already at offset zero.
