---
id: LANG-KENFMT-STACKED-COMMENT-FIXED-POINT
title: "ken fmt is not a fixed point when a trailing comment is followed by a second comment on the same line ({- a -} {- b -}, {- a -} -- b): pass 1 indents the second comment two columns deep, pass 2 moves it back, and ken fmt --check rejects the formatter's own output. Make that output a fixed point"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [LANG-KENFMT-INTERIOR-COMMENT-LOSS]
blocks: []
github: null
origin: "Adversary evt_81qpafgsqzjt on LANG-KENFMT-INTERIOR-COMMENT-LOSS 72bd10d26. Violates spec/30-surface/31-lexical.md section 1d 'one deterministic canonical form' and section Comments 'at that node's indentation'. The landing turned prior E0090 refusals into non-canonical output. Foundation successor to CAT-DATA-TEXT-TRANSLATE. Steward-filed per COORDINATION section 2."
---

# Two comments on one line format to a fixed point

## Objective

When a gap holds a comment that ends a code line and a second comment
follows it on the same line, `ken fmt` output is a fixed point: a
second pass is byte-identical and `ken fmt --check` accepts it.

## Settled inputs (anchors are perishable)

- **Repro on main `66e502565`** (Adversary `evt_81qpafgsqzjt`):

  ```
  fn f (x : T) : T = {- c1 -} {- c2 -}
    x
  ```

  Pass 1 prints `{- c2 -}` on its own line at column 6; pass 2 moves it
  to column 2, in line with `x`, and holds. `wrap (λx. {- c1 -} -- c2`
  then `x)` does the same (column 8, then 6).
- **Mechanism.** In the input, c2 shares a line with code, so
  attachment classifies it `Trailing`. The `Trailing` arm of
  `push_comments_where` (`crates/ken-elaborator/src/layout.rs:2181`)
  pushes two spaces, the text and a hard line. Run straight after c1's
  hard line, the two spaces open a fresh line. On pass 2, c2 stands
  alone and reclassifies `Interstitial`, which prints at the node's
  indentation (`:2186`).
- **Population** (Adversary census, landed binary): 23 seeds beyond the
  INTERIOR oracle, every gap, with block, line, doc-block, block+block
  and line+block comments and every pair of gaps: 3416 inputs, 266 not
  a fixed point, which is all 266 block+block inputs. No refusal, lost
  or moved comment. The tracked corpus (591 files) has no failure.
- **Pre-existing at `6b12cce6f`**: `wrap ( {- cz -} {- cy -} b c)` and
  `const {- cz -} {- cy -} a : T = b` already fail. This WP covers them.

If a settled input is false on the landed base, stop and report the
mismatch rather than building around it.

## Scope

Comment emission in `crates/ken-elaborator/src/layout.rs`, plus rows in
the generated formatter oracle that put two same-line comments in one
gap. No change to `lossless.rs` attachment or the surface grammar.

## Acceptance

- **AC-0 (Architect, before code).** Rule where the second comment lands
  (kept on c1's line, or moved to its own line at the node's
  indentation) so pass 1 already prints the canonical form.
- **AC-1, fixed point.** In the generated oracle, every gap of the
  INTERIOR and declaration seeds, with block+block and block+line in
  one gap, formats Ok with the comment multiset kept, each comment
  between the same two tokens, and pass 2 byte-identical. Include the
  two `6b12cce6f` repros and the fn repro above.
- **AC-2, the oracle bites.** Revert the `layout.rs` change and AC-1
  fails on the block+block rows; restore byte-identically.
- **AC-3, corpus.** The capstone formatter fixed-point test stays green;
  list any tracked file that reformats.

## Stop

Stop and report if the fix needs an attachment-classification change or
a surface grammar change.

Checks: 7 fired: the Adversary ran INTERIOR's single-comment criterion
on two comments per gap; 266 of 266 block+block inputs fail, so AC-1
measures pairs, not singles. 8 fired: a one-comment fixed-point row
passes on the failing binary, so AC-1 and AC-2 key on block+block rows.
