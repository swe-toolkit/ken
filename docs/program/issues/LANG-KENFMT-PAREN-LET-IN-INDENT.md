---
id: LANG-KENFMT-PAREN-LET-IN-INDENT
title: "Formatter and capstone disagree on a parenthesized let: ken fmt puts the `in` of a `(let … in …)` argument at the column of the opening parenthesis, and the capstone splay detector rejects that line as missing its +2 continuation indentation, so no layout of this shape passes both capstone rows"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "STREAM-SERVICE respin. Lieutenant M5 evt_25wrammjyb5kv (run 48221789097, test shard 9/13); ergo-implementer measurement on 91082fd88 (evt_hpv1zr6x66hr); Architect follow-up evt_1ks7xggfyxhd4: the inconsistency needs an owner. The respin avoids the shape by hoisting a lemma. kenfmt is a language-ring crate (crates/ken-elaborator/src/layout.rs). The Language ring is on the Linux ABI lane, so this goes to Foundation, as LANG-KENFMT-AXIOM-CLOSING-PAREN did. Steward-framed."
---

# `ken fmt` output fails the capstone splay detector

## Fixed inputs (main `c9fb897c3`; anchors perishable)

- **Reproducer.** The file
  `catalog/packages/Application/Service/Connection.ken.md` at commit
  `537d63051`, lines 824-834. It contains a parenthesized argument whose
  first token is `let`, at column 38. `ken fmt` prints the matching `in` at
  column 38 as well.
- **Detector.** `splay_violations` in
  `crates/ken-elaborator/tests/cat_kenfmt_c_capstone.rs:116` rejects every
  line inside a parenthesized group that starts below the opener line and
  is indented less than the opener line's indent plus `INDENT_WIDTH`.
  Lines that hold only closing tokens are exempt. On the reproducer it
  reports `missing +2` for the `in` line.
- **Conflict (measured on `91082fd88`).** With `in` moved to column 40, the
  row `balanced_corpus_rejects_the_known_over_width_splay_shape` passes, but
  `canonical_live_corpus_is_a_fixed_point` fails because `ken fmt` moves it
  back to column 38. The two rows disagree on this shape.
- **Printer.** `layout.rs:1564` emits a hard line before `KwIn` in let
  layout.

## AC-0 (Architect, before building)

Rule which side is wrong: the printer's `in` column, or the detector's
rule for a `let` keyword pair inside a group. The ruling names the
canonical layout for `(let … in …)` as an argument.

## Deliverable

`ken fmt` output for a parenthesized `let … in …` passes the splay
detector, and formatting it again leaves it byte-identical. Repair only the
side the Architect rules wrong. Do not change the formatting of any other
shape.

## Acceptance

- **AC-1 (red first).** Add a fixture row holding the reproducer shape. At
  base, the formatter's output fails the detector. On the candidate it
  passes, and a second `ken fmt` is a no-op.
- **AC-2 (no drift).** Both capstone rows are green on the whole live
  corpus. If the repair is in the printer, `ken fmt --check` reports every
  catalog file it would now change, and that list is limited to files
  containing this shape. Reformat those files in the same candidate.

## Stop conditions

Stop and report if the ruled repair would change the formatting of any
shape other than a `let` inside a parenthesized group, or if the corpus
holds no other instance and the Architect rules the shape should be
refused outright.

Checks: 4 fired: the defect is reproduced from the cited blob; lines
824-834 at `537d63051` show `(let` and `in` both at column 38.
