# JSON Text codec — seed cases

Format: `../../README.md`.
Spec: `spec/50-stdlib/71-serialization.md` §§2.1–2.5.
Package: `Data.Serialization.JsonText`.
Frame: `SPEC-SERIALIZATION-JSON-TEXT-CODEC` AC-2; the number spelling
cases follow `SPEC-JSON-TEXT-FLOAT-BRIDGE` AC-1.
Spec child: `1d0c483def6bf9ec008c0eb67f98107c64293933`.

These are black-box input/output expectations, not executed cases. The
structured corpus has no executable runner. No catalog test, CI result,
publication, or landing is claimed.

The result of `read` is `Result TextError (Pair JsonText (List Octet))`.
The following notation keeps the byte plane explicit:

- `b("text")` is the ASCII octet list of the literal text.
- `N("digits")` is `TextNumber` containing those exact ASCII octets;
  it is not a numeric conversion.
- `S(octets)` is `TextString` containing exactly the listed octets.
- `A[values]` is `TextArray`; `O[(key, value), ...]` is an ordered
  `TextObject`, with each key an octet list.
- `Ok(value, rest)` abbreviates
  `Ok (Pair JsonText (List Octet) value rest)`; `Err(error)` abbreviates
  its `Err` result. Hex values denote octets.
- Backslashes inside a backtick-delimited wire spelling are literal
  ASCII bytes; `\uXXXX` is six input bytes, not a decoded character.

Every expected string and key is a `List Octet`, not a `String` or
`Char`. The seed exercises the adopted byte-plane behavior, but cannot
establish the unchanged `trusted_base()` identity set or the absence of
axioms. Section 2.5 assigns those checks to the catalog package's trust
gate; these cases do not claim that gate has run.

## AC-2 accepted values and exact remainders

### stdlib/serialization/json-text-object-keeps-exact-suffix

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `{"k":1}` followed by octets `[0x2C, 0x00]`.
- expect: `Ok(O[(b("k"), N("1"))], [0x2C, 0x00])`.
- false twin: returning an empty remainder or consuming either suffix
  octet is rejected.
- measured: the root object and both following octets.
- claimed: `read` consumes exactly one value and leaves unchecked
  trailing input unchanged.
- gap: this instance does not establish `read_render` for all values.
- why: the suffix includes a non-JSON control octet that must not be
  validated or consumed after root completion.

### stdlib/serialization/json-text-nested-array-keeps-suffix

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: the exact wire `[{"a":1},[{"b":false}]]TAIL`.
- expect: `Ok(A[O[(b("a"), N("1"))],
  A[O[(b("b"), TextBool False)]]], b("TAIL"))`.
- false twin: dropping the nested array or any part of `TAIL` is
  rejected.
- measured: two nested object values and the exact four-octet suffix.
- claimed: object and array structure is retained, and the remainder is
  not parsed as part of the root.
- gap: this value does not classify every nesting or object shape.
- why: the ordered structure and suffix are independently stated, not
  obtained by calling `render`.

### stdlib/serialization/json-text-string-escape-is-an-octet

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `"A\"B"!`.
- expect: `Ok(S([0x41, 0x22, 0x42]), [0x21])`.
- false twin: retaining the wire backslash in the leaf, or consuming
  `!`, is rejected.
- measured: the escaped quote, decoded leaf octets, and suffix.
- claimed: a JSON escape becomes its specified octet without a
  `String` or `Char` conversion.
- gap: this case does not establish every escape mapping.
- why: the independently expected leaf contains the quote but not the
  escape introducer.

## Whitespace and literal boundaries

### stdlib/serialization/json-text-whitespace-positions-and-remainder

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: octets `[0x20, 0x7B, 0x09, 0x22, 0x6B, 0x22, 0x0A,
  0x3A, 0x0D, 0x31, 0x20, 0x7D, 0x09, 0x21]`.
- expect: `Ok(O[(b("k"), N("1"))], [0x09, 0x21])`.
- false twin: treating the final tab as leading/inter-token whitespace
  and consuming it after the root is rejected.
- measured: all four JSON whitespace octets in grammar positions and a
  trailing tab that must remain in the remainder.
- claimed: `0x20`, `0x09`, `0x0A` and `0x0D` are skipped before or
  between tokens, but not after root completion.
- gap: this vector does not enumerate every placement of each byte.
- why: the same whitespace byte is observed on opposite sides of the
  root-completion boundary.

### stdlib/serialization/json-text-vertical-tab-is-not-whitespace

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: octets `[0x5B, 0x0B, 0x31, 0x5D]`.
- expect: `Err(TextUnexpected 0x0B)`.
- control: the whitespace-position case accepts the four permitted
  whitespace octets in structural positions.
- measured: vertical tab before an array value.
- claimed: the JSON whitespace set is closed; `0x0B` is not skipped.
- gap: no claim is made about other non-whitespace bytes here.
- why: accepting `0x0B` as whitespace would return an array instead of
  identifying that exact octet as unexpected.

### stdlib/serialization/json-text-literals-and-prefix-boundaries

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `[null,true,false]` followed by `!`; also the root inputs
  `tru`, `truX`, `truex`, and the composite `[truex]`.
- expect: the array is `Ok(A[TextNull, TextBool True, TextBool False],
  [0x21])`; `tru` is `Err(TextIncomplete)`; `truX` is
  `Err(TextUnexpected 0x58)`; `truex` is `Ok(TextBool True, [0x78])`;
  `[truex]` is `Err(TextUnexpected 0x78)`.
- false twins: treating a cut literal as unexpected, treating a wrong
  byte before literal completion as a suffix, or accepting `x` inside
  the array is rejected.
- measured: all three literal values, a cut, a wrong byte, and the
  same extra byte at root versus inside a composite.
- claimed: literals have exact lowercase spelling and root completion
  returns immediately, while a composite still requires its separator
  or closing delimiter.
- gap: these cases do not classify all literal-prefix bytes.
- why: the same `x` is a valid returned remainder only after root
  completion; in the array it is an unexpected structural input.

## Number spellings

### stdlib/serialization/json-text-integral-spelling-and-leading-zero

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `0`, `-0!`, `-12,`, `-`, `01`, and `-01`.
- expect: `0` is `Ok(N("0"), [])`; `-0!` is `Ok(N("-0"), [0x21])`;
  `-12,` is `Ok(N("-12"), [0x2C])`; `-` is `Err(TextIncomplete)`;
  `01` and `-01` are each `Err(TextUnexpected 0x31)`.
- measured: sign, zero spelling, a negative integral spelling, bare
  minus, and the second digit after signed and unsigned zero.
- claimed: `0` and `-0` remain distinct leaves; a leading zero cannot
  absorb a second digit.
- gap: no arbitrary-length integer census is implied.
- why: the accepted negative values differ from the refused leading-zero
  forms only at the grammar boundary after zero.

### stdlib/serialization/json-text-number-delimiter-and-exact-digits

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `12,` and `123,` as separate root inputs.
- expect: `Ok(N("12"), [0x2C])` and `Ok(N("123"), [0x2C])`.
- false twin: leaving the third digit in the remainder for `123,`, or
  consuming the comma for either input, is rejected.
- measured: exact number leaf octets and exact delimiter remainder.
- claimed: digits extend the integral leaf; the first other root octet
  remains untouched.
- gap: this pair does not cover every delimiter byte.
- why: only one digit differs, and both observations must leave the same
  comma.

### stdlib/serialization/json-text-fraction-and-exponent-spellings

- spec: §2.2, §2.3 and §2.5.
- promise class: durable invariant.
- given: roots `1.5`, `-0.0` and `1E+2`; the nested input `[1e-3]`;
  and the root `1.5e0,`.
- expect: `Ok(N("1.5"), [])`, `Ok(N("-0.0"), [])`, `Ok(N("1E+2"), [])`
  and `Ok(A[N("1e-3")], [])`; `render` of each value gives back the
  input octets exactly. `1.5e0,` is `Ok(N("1.5e0"), [0x2C])`.
- false twins: returning the integral prefix `N("1")` with the marker
  in the remainder, normalizing the exponent case or sign, or dropping
  the `-` of `-0.0` is rejected.
- measured: the whole leaf octets and the exact remainder after a
  fraction, an exponent with each sign, and an upper-case marker.
- claimed: a number leaf keeps its complete RFC 8259 spelling, and the
  octet after a complete number is left for what follows it.
- gap: one spelling per grammar position, not every spelling.
- why: a reader that stops at the marker, or a writer that rewrites the
  spelling, changes a leaf or a remainder that these rows fix.

### stdlib/serialization/json-text-cut-number-is-incomplete

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: roots `1.`, `1e`, `1E`, `1e+`, `1e-` and `1.5e`, each at end
  of input.
- expect: each is `Err(TextIncomplete)`.
- false twin: accepting a shorter number such as `N("1")` or
  `N("1.5")`, or reporting `TextUnexpected`, is rejected.
- measured: end of input in every position where the grammar still
  needs a digit.
- claimed: once a digit is required, end of input is incomplete, not an
  accepted shorter value.
- gap: these are root inputs; inside a composite a cut is also
  incomplete by the composite rule.
- why: each input is a proper prefix of a valid number, so more input
  could still complete it.

### stdlib/serialization/json-text-malformed-number-is-unexpected

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `1.x`, `1ex`, `1.e5`, `.5`, `-.5`, `01.5`, `1.5.3`, `1e5.`
  and `1e5e` as root inputs.
- expect: `Err(TextUnexpected o)` with `o` respectively `x` (0x78),
  `x`, `e` (0x65), `.` (0x2E), `.`, `1` (0x31), `.`, `.` and `e`.
- false twins: accepting a prefix and leaving the bad octet in the
  remainder, or reporting the error at a different octet, is rejected.
- measured: the first octet that can neither continue the number nor
  end it, after a decimal point, after an exponent marker, before an
  integer part and after a complete fraction or exponent.
- claimed: a digit, `.`, `e` or `E` after a complete numeric prefix is
  a continuation or an error, never a delimiter.
- gap: one octet per refusal position.
- why: the carried octet distinguishes these refusals from each other
  and from a structural error after a number.

## Composite prefixes and structural errors

### stdlib/serialization/json-text-composite-strict-prefixes

- spec: §2.2, §2.4 and §2.5.
- promise class: durable invariant.
- given: the complete wire `{"k":1}` and the octets
  `[0x5B, 0x22, 0x41, 0x5C, 0x22, 0x42, 0x22, 0x5D]`, which spell
  `["A\"B"]`. For each wire, test every strict prefix, including the
  empty prefix.
- expect: the complete first wire reads as
  `Ok(O[(b("k"), N("1"))], [])`; the complete second wire reads as
  `Ok(A[S([0x41, 0x22, 0x42])], [])`. Every strict prefix of either
  wire is `Err(TextIncomplete)`.
- false twin: accepting any strict prefix as a shorter value is rejected.
- measured: every proper cut of both finite wire strings, including cuts
  inside the escaped-quote string and before each closing delimiter.
- claimed: a cut inside a composite cannot be accepted as a complete
  value, even when an inner scalar or string is complete.
- gap: this exhausts prefixes of these two wires, not all composites.
- why: full-input controls are accepted, so the strict-prefix errors
  cannot be explained by rejecting the fixtures wholesale.

### stdlib/serialization/json-text-string-cut-is-incomplete

- spec: §2.2, §2.5 and AC-2.
- promise class: durable invariant.
- given: the string prefix octets `[0x22, 0x41, 0x5C]` (an opening
  quote, `A`, and a cut after the escape introducer).
- expect: `Err(TextIncomplete)`.
- control: the complete `"A\"B"` input in
  `json-text-string-escape-is-an-octet` succeeds.
- measured: EOF inside a string escape.
- claimed: truncation is not accepted as a value or changed to a
  malformed-byte result.
- gap: this does not classify cuts at every position in a string.
- why: the accepted complete string and this proper prefix differ only
  by the unprovided continuation.

### stdlib/serialization/json-text-unquoted-key-and-trailing-comma

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: `{k:1}`, `[1,]`, and `{"k":1,}`.
- expect: the first is `Err(TextUnexpected 0x6B)`; the second and third
  are `Err(TextUnexpected 0x5D)` and `Err(TextUnexpected 0x7D)`.
- controls: `{"k":1}` and `[null,true,false]` are accepted in the
  positive rows above.
- measured: an unquoted key and closing delimiters where a value or
  member is required.
- claimed: object keys must be quoted, and neither composite accepts a
  trailing comma.
- gap: no claim is made about every malformed composite.
- why: each error identifies the supplied offending octet; the controls
  show the corresponding valid delimiters are accepted in their roles.

## Escapes and Unicode scalar boundaries

### stdlib/serialization/json-text-short-escapes-in-key-and-value

- spec: §2.2, §2.3 and §2.5.
- promise class: durable invariant.
- given: let `E` be
  `[0x5C,0x22, 0x5C,0x5C, 0x5C,0x2F, 0x5C,0x62, 0x5C,0x66,
  0x5C,0x6E, 0x5C,0x72, 0x5C,0x74]`, `D` be
  `[0x22,0x5C,0x2F,0x08,0x0C,0x0A,0x0D,0x09]`, and `C` be
  `[0x5C,0x22,0x5C,0x5C,0x2F,0x5C,0x62,0x5C,0x66,
  0x5C,0x6E,0x5C,0x72,0x5C,0x74]`. Read
  `[0x7B,0x22] ++ E ++ [0x2F,0x22,0x3A,0x22] ++ E ++
  [0x2F,0x22,0x7D]`.
- expect: `Ok(O[(D ++ [0x2F], S(D ++ [0x2F]))], [])`;
  rendering that value yields
  `[0x7B,0x22] ++ C ++ [0x2F,0x22,0x3A,0x22] ++ C ++
  [0x2F,0x22,0x7D]`.
- control: the same eight escapes are present once in the key and once
  in the value; the final raw slash remains a slash octet.
- measured: quote, backslash, slash, and the five short control escapes
  in both key and value positions.
- claimed: the short escapes expand to their specified octets in both
  contexts; raw slash is also accepted.
- gap: this fixture does not test every sequence of escapes.
- why: each expected leaf is independently specified as octets; a key
  branch that differs from the string branch changes the result.

### stdlib/serialization/json-text-unicode-escapes-encode-scalars

- spec: §2.2 and §2.5.
- promise class: normative compatibility vector.
- given: `"\u0000\u007F\u0080\u0800\uD834\uDD1E"` and
  `"\u00AF\u00af"` as separate inputs.
- expect: the first is
  `Ok(S([0x00,0x7F,0xC2,0x80,0xE0,0xA0,0x80,
  0xF0,0x9D,0x84,0x9E]), [])`; the second is
  `Ok(S([0xC2,0xAF,0xC2,0xAF]), [])`.
- measured: one-, two-, three- and four-octet scalar encodings, a valid
  surrogate pair, and both hex letter cases.
- claimed: Unicode escapes produce the shortest UTF-8 sequence for the
  decoded scalar; hex `A`–`F` is case-insensitive.
- gap: these vectors do not enumerate every Unicode scalar.
- why: expected octets are explicit and do not use a `String`, `Char`,
  or the opaque String bijection.

### stdlib/serialization/json-text-surrogate-and-escape-refusals

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: EOF after `"\uD834` and after `"\uD834\uD`;
  then inputs `"\uD834x`, `"\uD834"`, `"\uD834\u0041`,
  `"\uDC00"`, `"\q"`, and `"\u0G00"`.
- expect: the two cuts are `Err(TextIncomplete)`; `x`, the closing
  quote after the unmatched high surrogate, and `q` are reported by
  `TextUnexpected` with their own octets; the non-low `\u0041` and
  isolated-low `\uDC00` report `TextUnexpected 0x31` and
  `TextUnexpected 0x30` (the code unit's fourth hex digit); invalid
  hex reports `TextUnexpected 0x47`.
- control: `"\uD834\uDD1E"` is accepted by the scalar case.
- measured: cut pairs, wrong second introducer, non-low second code
  unit, isolated low surrogate, unknown escape, and invalid hex.
- claimed: no surrogate replacement is emitted; incomplete input and
  present malformed octets remain distinct typed outcomes.
- gap: these cases do not enumerate every malformed escape.
- why: the valid pair and each refusal have different specified
  observations; no diagnostic position or partial value is asserted.

### stdlib/serialization/json-text-unescaped-octets-are-not-utf8-validation

- spec: §2.1–§2.3 and §2.5.
- promise class: durable invariant.
- given: octets `[0x22, 0xFF, 0x22]`.
- expect: `Ok(S([0xFF]), [])`; rendering that leaf yields exactly
  `[0x22, 0xFF, 0x22]`.
- measured: one unescaped non-ASCII octet in a quoted leaf.
- claimed: the byte-plane codec copies unescaped octets; it does not
  validate or repair raw UTF-8.
- gap: this is not a validity claim for arbitrary UTF-8 or a `String`
  bridge, both outside the stated boundary.
- why: it separates raw-octet copying from the escaped-surrogate rule.

## Control octets and canonical rendering

### stdlib/serialization/json-text-raw-control-octets-refuse

- spec: §2.2 and §2.5.
- promise class: durable invariant.
- given: for each `c` in `0x00` through `0x1F`, read both
  `[0x22, c, 0x22]` and
  `[0x7B,0x22,c,0x22,0x3A,0x30,0x7D]`.
- expect: both return `Err(TextUnexpected c)` for every member of the
  range.
- control: the escaped spelling of each same `c` is accepted in both a
  string and an object key by the next case.
- measured: every C0 octet directly inside a quoted string and key.
- claimed: raw controls are not accepted in either quoted context.
- gap: this does not classify non-control octets in every string or key.
- why: the expected error carries the exact raw control; escaped
  positive controls prevent a blanket rejection of control values.

### stdlib/serialization/json-text-escaped-controls-and-writer-forms

- spec: §2.2, §2.3 and §2.5.
- promise class: durable invariant.
- given: for each `c` in `0x00` through `0x1F`, let `escape(c)` be
  `\b` for `0x08`, `\f` for `0x0C`, `\n` for `0x0A`, `\r` for
  `0x0D`, `\t` for `0x09`, and `\u00hh` for every other `c`, where
  `hh` is its two lowercase hex digits. Read
  `wireString(c) = [0x22] ++ escape(c) ++ [0x22]` and
  `wireKey(c) = [0x7B,0x22] ++ escape(c) ++
  [0x22,0x3A,0x30,0x7D]`.
- expect: the string is `Ok(S([c]), [])`; the object is
  `Ok(O[([c], N("0"))], [])`. The writer returns
  `[0x22] ++ escape(c) ++ [0x22]` for the string and
  `[0x7B,0x22] ++ escape(c) ++ [0x22,0x3A,0x30,0x7D]` for the object.
- control: the raw string and key inputs are both refused by the prior
  case, not accepted as leaves containing `c`.
- measured: all 32 escaped controls in both input contexts and the
  writer's output choice in both contexts.
- claimed: the five named controls use short escapes and every other
  C0 byte uses lowercase `\u00hh`.
- gap: no non-control escaping policy beyond §2.3 is inferred.
- why: each accepted escape has an independently specified leaf, and
  each writer form has an exact spelling in both contexts.

### stdlib/serialization/json-text-duplicate-keys-stay-ordered

- spec: §2.1–§2.3 and §2.5.
- promise class: durable invariant.
- given: `{"k":1,"k":2}` and `{"a\u0022b":true}`.
- expect: the first is
  `Ok(O[(b("k"), N("1")), (b("k"), N("2"))], [])`; the second is
  `Ok(O[([0x61,0x22,0x62], TextBool True)], [])`.
- false twins: collapsing the repeated key or retaining the key's
  escape introducer in its leaf is rejected.
- measured: two duplicate members with different values, and an escape
  decoded in a key.
- claimed: objects preserve ordered duplicate members, and key escapes
  use the same rules as string-value escapes.
- gap: these inputs do not enumerate all duplicate-key patterns.
- why: member values differ, so order and retention are observable.

### stdlib/serialization/json-text-render-preserves-order-and-spelling

- spec: §2.3 and §2.5.
- promise class: normative compatibility vector.
- given: `O[(b("k"), N("1")), (b("k"), N("-0"))]`,
  `S([0x41, 0x22, 0x42, 0x2F])`, and
  `A[TextNull, TextBool True, TextBool False]`.
- expect: the object renders exactly `{"k":1,"k":-0}`; the string
  renders exactly `[0x22,0x41,0x5C,0x22,0x42,0x2F,0x22]`; the array
  renders exactly `b("[null,true,false]")`.
- false twins: sorting/dropping a member, normalizing `-0`, escaping
  `/`, leaving the embedded quote unescaped, or uppercasing a literal is
  rejected.
- measured: compact separators, duplicate member order, exact number
  spelling, literal spelling, quote escaping and raw slash output.
- claimed: `render` preserves member order and number spelling, writes
  lowercase literals, and applies the specified canonical escapes.
- gap: these vectors do not establish rendering for every value.
- why: each differing writer behavior changes the expected octets.

## Coverage and trust boundary

This seed covers AC-2's three positive examples and refused twins, plus
§2.5's selected whitespace, literal, number, prefix, escape, control,
surrogate, remainder, fraction and exponent distinctions. The cases do
not prove the generic completion laws or measure the catalog package's
trusted identity set. Raw UTF-8 validation beyond byte preservation,
conversion to `Char` or `String`, number conversion and the §3 bridge to
`Json`, and complete malformed-input classification remain outside this
seed's claims. No seed execution or CI is claimed.
