---
id: LANG-KENFMT-INTERIOR-COMMENT-LOSS
title: "ken fmt refuses a comment in eleven interior expression gaps and in the declaration-level gaps of fn, const, data, class, instance and theorem forms (PAREN-GAP fail-closed guard). Keep those comments so the guard's inventory empties"
status: merged
owner: foundation
size: L
tier: T2
gate: architect
depends_on: [LANG-KENFMT-PAREN-GAP-COMMENT-LOSS]
blocks: []
github: null
origin: "Architect PAREN-GAP AC-0 ruling evt_6xrnsnf7nj8yv, section 3 inventory and section 4; Steward scope ruling (A) evt_6vzwanz562zb0. Violates spec/30-surface/31-lexical.md 'Every comment is retained'. Declaration-level scope added from Adversary evt_17qn2bsdsfa5q on PAREN-GAP 0359e8c85. Released ahead of CAT-DATA-TEXT-TRANSLATE while its spec contract is authored. Steward-filed per COORDINATION section 2."
---

# The formatter keeps comments inside lambda, let, arrow and match

## Objective

`ken fmt` keeps a comment in every interior gap of a lambda, let, arrow
and match expression, and in every declaration-level gap measured
below, and its output is a fixed point. The allowed inventory of
refused gaps in the PAREN-GAP generated oracle is empty.

## Settled inputs (anchors are perishable)

- **The loss is measured** on a probe of main `710a69ba2` with the
  PAREN-GAP fix applied (evt_6xrnsnf7nj8yv). These ten gaps lose their
  comment, with or without enclosing parens:
  - lambda: `λx.|x`
  - let: `let|y`, `=|b`
  - arrow: `b|→`, `→|c`
  - match: `{|Nil`, `↦|c;`, `c|;`, `c;|Cons`, `↦|x`, `x|}`

  In the match rows the lossy output is itself a fixed point. The
  `c|;` row is the eleventh refused gap, ratified with the PAREN-GAP
  population (Architect evt_47w2js1bfw8ta, item 3).
- **The let printer moves the `in|y` comment.** `let y = b {- c5 -} in
  {- c6 -} y` prints c6 before `in` on pass 1 and after it on pass 2,
  then holds. PAREN-GAP pins these as NOT_FIXED_POINT transition
  sentinels (evt_47w2js1bfw8ta, item 1); this WP retires them.
- **A comment can cross a keyword silently.** `let y = b in {- c6 -} y`
  alone formats to `y = b  {- c6 -}` ahead of `in`, and that output is a
  fixed point. The multiset guard cannot see it (evt_47w2js1bfw8ta,
  item 4).
- **After PAREN-GAP lands**, the fail-closed guard at `format_ken`
  refuses these inputs. The generated oracle pins them as "refused" in an
  allowed inventory, and a row that starts passing fails with "delete
  this row".
- **Rendering** goes through the existing `push_comments_between`, as in
  the PAREN-GAP ruling.
- **Declaration-level gaps are refused too** (Adversary
  `evt_17qn2bsdsfa5q`, measured at `0359e8c85`). One block and one line
  comment inserted at each token gap of eight hand seeds: 60 of 190
  insertions refuse with E0090 `FormatterCommentLoss`, and at
  `0359e8c85^` the same 60 were silently deleted. The 24 gap shapes:
  - fn: `f|(`, `)|:`, `=|g`
  - const: `a|:`, `=|wrap`
  - data: `=|A`, `A||`, `||B`; with `where`: `D|:`, `Type|where`,
    `{|A`, `D|;`, `;|B`, `D|}`
  - class: `C|(`, `{|p`, `Omega|}`
  - instance: `{|eq`, `e|;`, `;|sound`, `Axiom|}`
  - theorem: `t|(`, `)|:`, `=|match`
  - import: none refused.

  Repros: `fn f (x : T) : T =\n  -- c\n  x\n` and an instance body
  with `eq = e ;   -- why`. Unmeasured: module, where, effect, record
  and signature forms; the implementer measures them first with the
  same insertion method and adds any refused gap to this scope.
- **Two tracked files are refused**:
  `conformance/challenge/C1-deceq-noncanonical/unsound-deceq-decimal.ken`
  and `conformance/challenge/C6-lawful-ord-vs-stub/sound-ord-proved.ken`
  (a line comment after an instance field's `;`).

If a settled input is false on the landed base, stop and report the
mismatch rather than building around it.

## Scope

Comment emission for the eleven interior gaps in the four reconstructed
printers, and for the declaration-level gaps in the declaration
printers, in `crates/ken-elaborator/src/layout.rs`; seeds for the
declaration forms in the generated oracle; deletion of the
matching inventory rows, and a token-adjacency check in the generated
oracle. No change to `lossless.rs` attachment
classification or to the surface grammar.

## Acceptance

- **AC-0 (Architect, before code).** Rule where each interior gap
  comment lands and how it breaks the enclosing group.
- **AC-1, the comments stay put.** Every interior and declaration-level
  inventory input
  (block and line comment per gap) formats Ok with the comment multiset
  preserved, each comment still between the same two tokens it sat
  between in the input, and a second pass byte-identical. The REFUSED
  and NOT_FIXED_POINT rows are deleted, and the `in|y` keyword-crossing
  input is a passing row of the positional check.
- **AC-2, the oracle bites.** Revert one printer's change and the
  oracle fails naming that printer's gaps; restore byte-identically.
- **AC-3, catalog and corpus.** The capstone formatter fixed-point test
  stays green, and the two conformance files above format Ok with their
  comments. List any catalog file that reformats.

## Stop

Stop and report if a gap needs a `lossless.rs` attachment change, or if
a printer's comment placement cannot be a fixed point without a surface
grammar change.
