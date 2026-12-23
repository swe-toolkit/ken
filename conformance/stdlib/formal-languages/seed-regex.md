# Regex denotation, whole-word matching, and infix search

Format: `../../README.md`.
Spec: `spec/50-stdlib/61-formal-languages.md` §4.

All cases are durable invariants, pinned by
`cat_formal_languages_regex::class_matching_and_search_agree_with_the_denotation`.
Their oracles follow §4's denotation on closed words, not a second matcher.
The carrier and operations follow `SPEC-FORMAL-LANGUAGES-LINEAR-MATCHER`
and Architect ruling `evt_3h2s05gd8ebfv`; this seed uses no external source.

## Fixture convention

Unless specified otherwise, `a = c = Bool` and `has = bool_eq` from
`Core.Classes.LawfulClasses`. `T` abbreviates `True`, `F` abbreviates
`False`, and the constructor spellings below omit the type argument.
The first seven cases use `regex_matches`. Positive evidence can be
constructed from the public denotation; a negative decision has no such
witness. These finite cases supplement, not replace, the general laws.

### stdlib/formal-languages/regex-fail-and-eps

- spec: §4.1–§4.3.
- given: `Fail` and `Eps`, each on `[]` and `[T]`.
- expect: `Fail` returns `False` on both; `Eps` returns `True` on `[]` and
  `False` on `[T]`. The `Eps` evidence is reflexive list equality at `[]`.
- why: the empty language and the language of the empty word differ.

### stdlib/formal-languages/regex-literal-singleton

- spec: §4.1–§4.3.
- given: `Sym T` on `[]`, `[T]`, `[F]`, and `[T,T]`.
- expect: only `[T]` returns `True`. Its independent `And` witness has
  both a true `has T T` and an empty tail.
- why: membership alone cannot check that the input has exactly one symbol.

### stdlib/formal-languages/regex-alt-both-arms

- spec: §4.1–§4.3.
- given: `Alt (Sym T) (Sym F)` on `[T]`, `[F]`, `[]`, and `[T,T]`.
- expect: `True`, `True`, `False`, `False`, respectively. The positive
  denotation witnesses enter different `Or` arms.
- why: either dropped arm loses a different word; neither arm admits a
  word of a different length.

### stdlib/formal-languages/regex-cat-split-order-and-empty-suffix

- spec: §4.1–§4.3.
- given: `Cat (Sym F) (Alt Eps (Sym T))` on `[F]`, `[F,T]`, `[T,F]`,
  `[T]`, and `[]`.
- expect: `True` only on the first two words. The corresponding splits are
  `([F], [])` and `([F], [T])`.
- why: reversing the words or requiring a nonempty right piece changes
  different results.

### stdlib/formal-languages/regex-cat-empty-left

- spec: §4.1–§4.3.
- given: `Cat (Alt Eps (Sym F)) (Sym T)` on `[T]`.
- expect: `True`, with a witness from `Split` with left `[]` and right
  `[T]`.
- why: the nonempty left branch cannot advance on `T`.

### stdlib/formal-languages/regex-star-zero-and-repeat

- spec: §4.1–§4.3.
- given: `Star Fail` on `[]` and `[T]`; `Star (Sym T)` on `[]`, `[T]`,
  `[T,T]`, and `[T,F]`.
- expect: `True`, `False` for the first expression; `True`, `True`, `True`,
  `False` for the second. The empty piece list and the two-piece list
  `[[T],[T]]` witness zero and two repetitions.
- why: a star that stops after one repetition still passes `star_once`,
  but returns `False` at `star_twice`.

### stdlib/formal-languages/regex-star-leading-empty-piece

- spec: §4.1–§4.3.
- given: `Star (Alt Eps (Sym T))` on `[T]`, with pieces `[[],[T]]`.
- expect: `True`. `MkPieces` with the given pieces inhabits the denotation.
  Apply completion to that witness and soundness to an independently
  checked `True` result.
- why: the public witness may include empty pieces even though the matcher
  can also accept `[T]` via one nonempty piece.

### stdlib/formal-languages/regex-class-and-complement

- spec: §4.1–§4.3.
- given: `has T x = True` and `has F x = x`. Match `Sym T` with `has`,
  and match `Sym F` with `complement s x = bool_not (has s x)`.
- expect: the first atom accepts `[T]` and `[F]`, not `[T,T]`. The second
  accepts `[F]` and rejects `[T]`.
- why: `class_contains_false` distinguishes a class atom from a literal
  `T` or an atom that negates its classifier. The complement uses the
  same atom for opposite symbol verdicts.

### stdlib/formal-languages/regex-infix-search

- spec: §4.1–§4.3.
- given: `Cat (Sym T) (Sym F)` and the following words.

  | Word | `regex_search` | Reason |
  |---|---|---|
  | `[T,F,F]` | `True` | At the start only |
  | `[F,T,F,F]` | `True` | In the middle only |
  | `[F,T,F]` | `True` | At the end only |
  | `[F,T,T,F]` | `True` | Second start succeeds after the first fails |
  | `[F,F,F]` | `False` | No occurrence |
  | `[]` | `False` | No nonempty occurrence |

- expect: the whole-word decision on `[F,T,F]` is `False`. `MkInfix` on
  `[F,T,F,F]` with prefix `[F]`, match `[T,F]`, and suffix `[F]`
  witnesses the premise of `regex_search_complete`. The independently
  checked `True` at the same input supplies `regex_search_sound`.
- why: a full-word or prefix-only decision misses the middle and end;
  deleting an in-progress match whenever a new attempt starts also fails.

### stdlib/formal-languages/regex-search-empty-match

- spec: §4.1–§4.3.
- given: `Eps` on `[]` and `[F,F,F]`.
- expect: `regex_search` returns `True` on both; the empty infix is a
  witness with an empty prefix and the whole word as suffix.
- why: search must allow an empty match even without a first input symbol.
