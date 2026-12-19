---
id: CAT-DATA-TEXT-UNEXPAND
title: "The coreutils unexpand client needs the fixed-stop blank-to-tab conversion that SPEC-DATA-TEXT-UNEXPAND contracts, and no catalog package implements it. Add Data.Text.Unexpand and prove its eight Completion laws"
status: ready
owner: foundation
size: L
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-UNEXPAND, CAT-DATA-TEXT-EXPAND]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-UNEXPAND (§81 landed 409e473be, seed a88ae2220). Foundation ring (L3) builds the component; Ergo builds the unexpand client after it lands. Steward-framed, 2026-12-15."
---

# Fixed-stop blank-to-tab conversion in the catalog

## Objective

Implement every declaration of spec/50-stdlib/81-tab-unexpansion.md
exactly as stated, and prove each of its eight Completion laws (L1-L8) at
the stated type. The client is `examples/unexpand`, framed after this
lands.

## Settled inputs

- **Release.** Release when CAT-DATA-TEXT-EXPAND (`a5ee4e773`, routed)
  lands on main. §81 imports `Data.Text.Expand`; there is nothing to
  build before it lands.
- **The contract.** It is §81 on main. Take the names, types and helper
  shapes from the landed text, not from this frame:
  - `unexpand_ht`, `UnexpandState`, `unexpand_start`, `UnexpandStep`,
    `unexpand_byte`, `unexpand_step` (its recursive shape is normative),
    `unexpand_finish`, `unexpand_list` and `unexpand_bytes`;
  - the private helpers of §81 §3, and the private lemma
    `first_space_preserves`, whose proof §81 §3 outlines;
  - the eight theorems `unexpand_round_trip`,
    `unexpand_column_agreement`, `unexpand_chunked`, `unexpand_bounded`,
    `unexpand_single_blank`, `unexpand_converts`, `unexpand_tab_absorbs`
    and `unexpand_leading_scope`.
- **Home.** `catalog/packages/Data/Text/Unexpand.ken.md`, module
  `Data.Text.Unexpand`. Reuse §80's `ExpandState`, `expand_start`,
  `expand_sp`, `is_tab`, `expand_byte`, `expand_step` and
  `expand_other` from `Data.Text.Expand`; there is no second SP constant
  and no change to §80. The imports §81 §5 names exist on main
  `a88ae2220` (`Core.Logic.Conjunction` exports `And` as an alias of
  `and`). `Data.Text.Expand` and its test
  `crates/ken-elaborator/tests/cat_data_text_expand.rs` are the models.
- **Proof route.** §81 §3 gives the round-trip invariant (expansion of
  emitted bytes plus the held SPs against expansion of the consumed
  input, with L2 supplying the input-side state). Use it; L1's ten
  classifier premises stay hypotheses, never package facts.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()` is
unchanged as an identity set, and there is no primitive, kernel, surface or host
change. Add one test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows.

## Acceptance

- **AC-0.** Before module authoring, compile a skeleton of
  `unexpand_byte` and `unexpand_step` with all eight law statements at
  the WP base, and report each law as checked or refused. No postulate.
  A refused law statement is a stop, not a workaround.
- **AC-1.** All eight laws are kernel-checked at their stated types.
- **AC-2.** The §81 §4 rows evaluate as written, through the
  conformance seed `conformance/stdlib/text/seed-text-unexpand.md` if
  the harness reads it, else as evaluations in the test: at least
  `.........x/` (default), `abc..x`, `abc.Tx` and `abcdB.....x` (`-t 4`),
  `..x` (`-t 1`), `aRb......c` (`-a`), and `abc.` (`-t 4`, EOF flush),
  whole and split at one interior chunk boundary that falls inside a
  held run.
- **AC-3.** Mutations, each red on its named twin and green on restore:
  - `drop_held_at_split` (clear the held count at a chunk boundary): the
    split `abc.` / `d` row is red;
  - `convert_single_before_nonblank`: `abc.d` at `-t 4` is red;
  - `omit_held_single_ht`: the `..x` step at `-t 1` is red.
- **AC-4.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if:
- a law needs a new trusted declaration or a change to §80's package;
- a law needs a change to `Data.Text.Lines`, `Data.Text.Fold`,
  `Core.Classes.LawfulClasses` or `Data.Collections.Derived`;
- L1's round-trip invariant as §81 §3 states it is not provable without
  strengthening a hypothesis: report the counterexample state to the
  Architect, with the step and held count where it fails.

Checks: 4 fired: on main `a88ae2220`, `uint8_deceq_eq` and
`uint8_deceq_sound` (LawfulClasses:2378/2381), `leq_nat` (:550),
`bool_or` (:107), `is_blank` (Fold:92), `is_newline` (Lines:375) and
`list_append` (Derived:103) exist; `list_to_bytes`/`bytes_to_list` are
elaborator built-ins (`bytes.rs:25-28`, §37.2.6);
`Core.Logic.Conjunction` exports `And` (Conjunction:32). At Foundation
tip `a5ee4e773`, `expand_sp` (:89), `is_tab` (:91), `expand_byte`
(:106) and `expand_other` (:372)
exist. 8 fired: the held-count reset mutant passes every whole-input row,
so AC-2 and AC-3 require a split inside a held run.

## SYMPTOM INVENTORY (append one line per hard-stop; never rewrite history)
