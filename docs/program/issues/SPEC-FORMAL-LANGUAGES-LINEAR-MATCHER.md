---
id: SPEC-FORMAL-LANGUAGES-LINEAR-MATCHER
title: "The catalog's only regular-expression matcher cannot search a line of text: one 40-character line takes tens of seconds. Contract a matcher over symbol classes whose state does not grow, proved to decide the same language"
status: merged
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [SPEC-DATA-TEXT-BASIC-REGEX]
github: null
origin: "Operator 2026-12-18: coreutils cycle 7, text slot (csplit), and a search for weaknesses in the language; 2026-12-06: every package driven by a client. Steward measured the landed matcher on 2026-12-23. Steward-framed 2026-12-23."
---

# A regular-expression matcher that can search text

## Objective

One checked package operation that decides whether a finite word belongs to a
regular expression's language, in time proportional to the expression's size
times the word's length. Its atoms are classes of symbols, not single symbols.

## Fixed inputs (measured on `52c2ebdb4`)

- `Algorithm.FormalLanguages.Regex` (`spec/50-stdlib/61-formal-languages.md`
  section 4) has `regex_lang`, `deriv`, `nullable`, `regex_matches` and six
  proved laws. No example or tool uses it.
- **It is too slow.** `deriv` returns `Alt (Cat …) …` with no simplification,
  and section 4.2 promises none, so the expression grows with every symbol.
  `Cat (Star any) (Cat (Sym 5) (Sym 6))`, where `any` is an `Alt` of k symbols,
  against a word of n symbols and the two at the end, whole `ken run`:

  | k | n | time |
  |---|---|---|
  | 8 | 20 | 17 s |
  | 8 | 40 | 31 s |
  | 95 | 10 | 22 s |
  | 95 | 20 | 33 s |

  About 8 to 16 s of each is reading the imports. The rest is the match.
- **It has no classes.** `Sym` holds one symbol, so "any byte" is an `Alt` of
  256 and `[^x]` one of 255.
- Programs: `/workspaces/ken/tmp/regex-search-probe/`.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

- Section 4 of chapter 61, its package or one beside it, its conformance seed,
  and one test with its own `scripts/ci-read-sets.d/<test-stem>.tsv` row.
- Reuse `regex_lang` as the meaning if it can carry classes. If the carrier has
  to change, replace the old form and move its one test; do not keep two.
- Out: any text syntax, captures, back-references, leftmost-longest positions.

## Acceptance

- **AC-0 (Architect).** Rules the carrier, the matcher's state and the law
  list. The state's size must be bounded by the expression, whatever the word.
  Marking the expression's own atoms is one known way.
- **AC-1.** The matcher is proved sound and complete against an independent
  denotation, with no new axiom. Searching inside a word is either its own
  operation with its own law, or stated as an expression. CV and Architect
  review, then a Decision.
- **AC-2 (cost).** Under `ken run`, a search with a class atom over words of
  1000 and 4000 symbols: the time beyond the imports grows by about four, not
  sixteen, and the shorter one takes under 5 s. The test fails on the landed
  `regex_matches`.
- **AC-3.** Two mutants, each red on a named row and then restored: a class
  read as its complement, and a `Star` that stops after one repetition.

## Stop

Hand back if a law needs a new primitive or a kernel change, or if AC-2 fails
because of the interpreter rather than the matcher. Report the measurement.

Checks: 3 fired: grepped `catalog/`, `examples/` and `crates/*/tests` for users
of `Regex`; one test and no client. 8 fired: AC-2 compares two lengths, since a
single fast row would also pass with a growing state.
