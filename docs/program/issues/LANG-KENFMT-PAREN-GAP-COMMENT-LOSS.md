---
id: LANG-KENFMT-PAREN-GAP-COMMENT-LOSS
title: "ken fmt deletes a comment that sits just inside the parentheses of a parenthesized application, because with_source_parens peels the source parens and re-wraps the doc without asking for comments in the two gaps it peels, and the output is not a fixed point. Keep those comments and add a generated, comment-bearing oracle so that no comment position the corpus lacks can lose a comment unseen"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Adversary finding evt_12wtj1s5r8fm9 (pre-existing on main 710a69ba2, not caused by KENFMT-TUPLE-ITEM cf9de0d9f). Violates spec/30-surface/31-lexical.md 'Every comment is retained'. LANG-KENFMT-TRAILING-COMMENT-LOSS (landed c6e712ca3) covers only a comment after a unit's last token, and its corpus oracle runs over a fixed-point corpus that cannot contain this shape. Released to the idle foundation ring while SPEC-DATA-TEXT-TRANSLATE is authored. Steward-filed per COORDINATION section 2."
---

# The formatter keeps a comment inside application parentheses

## Objective

`ken fmt` keeps every comment that sits between `(` and the first inner
token, or between the last inner token and `)`, of a parenthesized
application. Its output is a fixed point. A generated corpus of
comment-bearing inputs fails when any comment is lost or a second
format pass differs.

## Settled inputs (main `710a69ba2`; anchors are perishable)

- **The loss is measured.** `const a : T =\n  wrap (b c {- note -})`
  formats to `const a : T =\n  wrap (b c)\n`; a second pass gives
  `const a : T = wrap (b c)\n`. The same loss occurs with a line comment
  before `)`, `wrap ({- note -} b c)`, `(b c {- note -})` in head
  position, `wrap ((b c) {- note -})`, and the broken over-width form.
  Controls that keep the comment: `(b {- note -})`, `(b, c {- note -})`,
  and a comment between arguments (evt_12wtj1s5r8fm9).
- **The mechanism.** `crates/ken-elaborator/src/layout.rs` ~`:1651`
  `with_source_parens` (callers ~`:505`, ~`:1546`) re-wraps the doc in
  fresh `(` and `)` and never requests comments for the two peeled gaps.
  `print_application` (~`:1552`) emits comments only between arguments.
- **The existing oracle.** TRAILING-COMMENT-LOSS's comment-multiset
  check over the formatter corpus. That corpus is a fixed point, so it
  holds no instance of this shape.

If a settled input is false on the landed base, stop and report the
mismatch rather than building around it.

## Scope

The layout fix for the two paren gaps, a generated comment-bearing
oracle (comment multiset preserved and second pass identical) in the
formatter test suite, and fixture rows for the shapes above. No change to
comment attachment outside the peeled gaps or to the surface grammar.

## Acceptance

- **AC-0 (Architect, before code).** Rule where a gap comment lands
  (inside the parens, on the opening or closing side, and how it forces
  a break per 31-lexical "a comment between tokens forces the surrounding
  group to break"), and the generator's input families and size.
- **AC-1, the comments survive.** Every repro shape above formats with
  its comment present and the output is a fixed point. The three
  controls are unchanged.
- **AC-2, the oracle bites.** Revert the gap fix and the generated
  oracle fails naming an input; restore byte-identically. The oracle also
  reddens under a mutation that drops a between-argument comment.
- **AC-3, catalog.** The capstone formatter fixed-point test stays green.
  List any catalog file that reformats under the fix.

## Stop

Stop and report if keeping a gap comment needs a change to comment
attachment classification in `lossless.rs`, or if the generated oracle
cannot run within the formatter suite's existing CI budget.
