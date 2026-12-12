---
id: LANG-KENFMT-SIGMA-CHAIN-BREAK
title: "ken fmt fill-packs a dependent-pair chain that does not fit flat, so a component's opener lands mid-line after the previous component and its arguments nest at the chain indent under a deeper line; the capstone splay detector rejects that output. Break a non-flat Sigma chain at every ×"
status: ready
owner: foundation
size: S
tier: T2
gate: architect
depends_on: []
blocks: [CAT-DATA-TEXT-LINES]
github: null
origin: "CAT-DATA-TEXT-LINES respin c5e519bf6: lieutenant M5 evt_6v6rt9dgdp51t (run 49017109364, shard 7/13); Architect ruling evt_5st81t10gkzqs. Second formatter-against-capstone disagreement after LANG-KENFMT-PAREN-LET-IN-INDENT, the precedent for ownership. Steward-framed."
---

# Break a non-flat dependent-pair chain at every `×`

## Settled inputs (main `aeec0cc34`; anchors perishable)

- **Reproducer.** `catalog/packages/Data/Text/Lines.ken.md` at
  `c5e519bf6`, lines 499-505: `xs) × (lf_count : Equal` packs the
  second component's opener onto the first component's last argument
  line (indent 10). Its arguments nest from the chain at 8 + 2 = 10.
- **Detector.** `splay_violations`
  (`crates/ken-elaborator/tests/cat_kenfmt_c_capstone.rs:211`), through
  `balanced_corpus_rejects_the_known_over_width_splay_shape` (`:53`),
  reports those lines as missing `+2`.
- **Law.** `docs/program/kenfmt-b3-doc-algebra-and-layout.md` §1d: nest is
  relative to the enclosing syntax, never a coincidental visual column.
- **Live corpus.** `git grep -E '\) × \('` over catalog and `*.ken` finds
  one other packed chain: `catalog/packages/Protocol/Http1/Message.ken.md`
  lines 132 and 140.

## Deliverable (ruled, `evt_5st81t10gkzqs`)

In the formatter (`crates/ken-elaborator/src/layout.rs`), a dependent-pair
chain that does not fit flat breaks at every `×`. Each component starts its
own line at the chain's continuation indent, as arrow chains already do in
signatures. A component that still does not fit breaks internally with its
arguments at its own opener + 2. Do not key nesting on the visual line the
opener lands on (the rejected route (a)). Reformat `Message.ken.md` in the
same candidate. Do not change any other shape.

## Acceptance

- **AC-1.** A row holding the TEXT-LINES lines 499-505 shape: the
  formatter's output passes `splay_violations`, and a second `ken fmt` is
  byte-identical.
- **AC-2.** `canonical_live_corpus_is_a_fixed_point` and
  `balanced_corpus_rejects_the_known_over_width_splay_shape` are green
  after the corpus reformat. `ken fmt --check` changes only
  `Message.ken.md`.
- **AC-3 (mutation).** Restoring fill packing reddens AC-1's row with a
  `missing +2` report on the second component's argument lines. Restore
  byte-identically.

## Stop

Stop to the Architect if the rule changes the formatting of any file
other than `Message.ken.md`, or of any shape other than a dependent-pair
chain.

The conformance seed `conformance/stdlib/text/seed-text-lines.md:255`
has the same layout but is not scanned by the capstone. Whether to
reformat it is the conformance-validator's call, not this WP's.

Checks: 4 fired: the reproducer is at `c5e519bf6` lines 499-505; `(lf_count
: Equal` opens at the end of line 502 after `xs) ×`. 6 fired: packed
chains counted by the Architect's grep: 1 other file, 2 lines.
