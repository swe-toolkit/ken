---
id: CAT-DATA-TEXT-FOLD
title: "The coreutils fold client needs the byte-width folding that SPEC-DATA-TEXT-FOLD contracts, and no catalog package implements it. Add Data.Text.Fold and prove its six Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-FOLD]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-FOLD. Foundation ring (L3) builds the component; Ergo builds the fold client. Steward-framed, 2026-12-15."
---

# Byte-width folding in the catalog

## Objective

Implement every declaration of spec/50-stdlib/79-byte-folding.md exactly
as stated, and prove each of its six Completion laws at the stated type.
The client is `examples/fold` (APP-COREUTILS-FOLD).

## Settled inputs

- **Release.** Release when SPEC-DATA-TEXT-FOLD AC-1 `c76bb0f58` (routed)
  lands. Its AC-2 seed may land later; AC-2 below waits for it, and
  nothing else does.
- **The contract.** It is §79 at AC-1. Take the names, types and helper
  shapes from the landed text, not from this frame:
  - `FoldState`, `fold_start`, `FoldStep`, `fold_step`, `fold_finish`,
    `fold_line`, `fold_list`, `fold_bytes` and `is_blank`;
  - the private `fold_cut`, `fold_drop` and `fold_join_steps`;
  - the laws `fold_erase`, `fold_fits`, `fold_maximal`, `fold_chunked`,
    `fold_stream` and `fold_bounded`. The width bound is a corollary, not
    a seventh law.
- **Home.** `catalog/packages/Data/Text/Fold.ken.md`, module
  `Data.Text.Fold`. Import `split_lines` and `is_newline` from
  `Data.Text.Lines`, and the list and order vocabulary that §79 §4 names.
  `Data.Text.Translate` (§78) is the model for a stateful byte step with a
  chunk-join law, and `crates/ken-elaborator/tests/cat_data_text_translate.rs`
  is the model for the test.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()` is
unchanged as an identity set, and there is no primitive, kernel, surface or host
change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-1.** All six laws are kernel-checked at their stated types.
  Mutations, each red and then green on restore:
  - drop `pend` at the chunk boundary (§79 §5's refused twin), and
    `fold_chunked` is refused;
  - cut at the first blank instead of the last, and `fold_maximal` is
    refused;
  - treat VT as a blank, and the HT/VT evaluation row below is red.
- **AC-2.** The §79 seed evaluates as written once it lands: `ab  cdefgh`
  whole and split as `ab  c` + `defgh` at `-s -w 4` give `ab  /cdef/gh`,
  plus the HT/VT pair and SP `abcdefg` at width 5. Until then, the same
  rows are evaluations in the test.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if:
- a law needs a new trusted declaration;
- a law needs a change to `Data.Text.Lines`, `Data.Text.Translate` or
  `Data.Collections.Derived`;
- the bound law cannot be stated with the `(x : P) × Q` form §79 uses.

Checks: 4 fired: `split_lines` (Lines:144), `is_newline` (:375), `take`
(Derived:131), `list_concat` (:109), `lt_nat` (Nat/Order:520) and
`leq_nat` (LawfulClasses:550) exist on main, as the Architect measured
at the AC-1 tip. 8 fired: the boundary-drop mutation changes
`ab  c` + `defgh` to `ab  /defg/h` (§79 §5), so `fold_chunked` must
redden on a named row; the first-blank mutation changes `-s -w 5` on
`abcdefghij klm nopq` only if a segment holds two blanks, so the test
must include `a b cdef` at `-s -w 5`, which GNU folds to `a b /cdef`.
