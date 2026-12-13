---
id: LANG-KENFMT-TUPLE-ITEM-APPLICATION-LAYOUT
title: "ken fmt lays out each comma-tuple item with raw token grouping, so an application inside a tuple item packs its arguments onto shared lines with no +2 per-argument ladder; ken fmt --check accepts that output while the capstone splay row and the corpus width row reject it. Lay out tuple items with the application break structure"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "CAT-ALGORITHM-SORTING-DEDUP respin stop evt_4e5myegjryy76 (fence 5). Architect carry evt_4szjvht7r9822; DEDUP itself took a package-local form (evt_62235twnkma6s) and is not held. Third formatter-against-capstone disagreement after LANG-KENFMT-PAREN-LET-IN-INDENT and LANG-KENFMT-SIGMA-CHAIN-BREAK, the precedents for ownership. Steward-framed."
---

# Break applications inside tuple items like ordinary applications

## Settled inputs (main `4f277678c`; anchors perishable)

- **Mechanism.** `comma_separated_token_slice`
  (`crates/ken-elaborator/src/layout.rs:945`) builds each item with
  `raw_grouped_token_slice`, which joins parenthesized arguments with a
  plain space and never a line break. The same application outside a
  tuple breaks one argument per line through `consistent_token_slice`.
- **Reproducer.** This term, formatted, packs `and_intro`'s arguments
  onto the lines where the previous argument closes, nested at the item
  indent:

  ```text
  const tuple_item_packing : T =
    trunc_intro (witness_first, and_intro (list_elem a witness_first (Cons a p ys)) (Equal Bool (eq x witness_first) True) (list_elem_later a witness_first p ys (and_fst (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second)) (and_snd (list_elem a witness_first ys) (Equal Bool (eq x witness_first) True) witness_second))
  ```

  Dropping the `witness_first, ` tuple wrapper gives the correct
  one-argument-per-line control.
- **Detectors.** `balanced_corpus_rejects_the_known_over_width_splay_shape`
  (`cat_kenfmt_c_capstone`) reports the argument lines as missing `+2`.
  `cat_kenfmt_corpus` reports the head line over width.
- **Law.** `docs/program/kenfmt-b3-doc-algebra-and-layout.md` §1d: nest
  is relative to the enclosing syntax.

## Deliverable

In `layout.rs`, a tuple item that does not fit flat lays out an
application with the same break structure as an ordinary application:
one argument per line at the head's indent + 2. Regenerate, in the same
candidate, every catalog unit and tracked `*.ken` file whose `ken fmt`
fixed point changes. The census is the whole formatter corpus. Do not
change any other shape.

## Acceptance

- **AC-1.** A row holding the reproducer: the output passes
  `splay_violations` and the corpus width check, and a second `ken fmt`
  is byte-identical.
- **AC-2.** `canonical_live_corpus_is_a_fixed_point`, the capstone and
  `cat_kenfmt_corpus --features catalog-unit-tests` are green after the
  regeneration. The handoff lists every file `ken fmt` changed, and
  shows each change is a tuple-item application.
- **AC-3 (mutation).** Restoring `raw_grouped_token_slice` for tuple
  items reddens AC-1's row with a `missing +2` report. Restore
  byte-identically.

## Stop

Stop to the Architect if the rule changes any shape other than an
application inside a tuple item, or if a regenerated catalog unit
fails to elaborate.
