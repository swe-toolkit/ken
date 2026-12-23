---
id: CAT-DATA-TEXT-EXPAND-TAB-COST
title: "Data.Text.Expand converts a tab in time linear in its column and Data.Text.Unexpand tests a stop in time linear in the column on every byte. Carry the stop distance in §80, move §81 onto it, implement both packages, and land spec and catalog as one cut"
status: merged
owner: foundation
size: L
tier: T1
gate: architect
depends_on: [CAT-DATA-TEXT-UNEXPAND]
blocks: []
github: null
origin: "Adversary finding evt_55aax5c5y58ta (Expand, 1000 tabs: 582 s). Architect ruling evt_1qsmq4m2jk0fz (also finds UNEXPAND Theta(c) per byte at Unexpand:298); pin form evt_7khq03b87xy18, evt_6zjcccjfsvec4; timed-window caution evt_5ee24ks4nt9s2. Joint cut after #6273 (spec-author evt_490hwgng9bct0, Steward evt_6seszfb0qbjm); bridge ruling evt_nrptjnqvpny3. Steward-framed 2026-12-20."
---

# Linear-cost tab expansion and unexpansion

## Objective

Make `Data.Text.Expand` and `Data.Text.Unexpand` cost time linear in their
input, with output unchanged. Spec §80/§81, both seeds and both packages
land as **one exact SHA**: the seeds that the landed `cat_data_text_expand`
test selects must elaborate against the package at the same SHA, so no
intermediate with the old providers is published (#6273, `55cf28c9a`).

## Settled inputs

- **§80 content.** `55cf28c9a` (CV-approved) as the starting text: the
  3-field `ExpandState`, accessors, byte rules and cost ruling
  (`evt_1qsmq4m2jk0fz`). Not reopened.
- **Bridge and §81 premises.** Architect `evt_nrptjnqvpny3`, items 1-5, as
  written: §81 dispatches on `expand_on_stop` of the returned state; §80
  exports `expand_width`, `coherent`, `expand_start_coherent`,
  `expand_on_stop_divides` and `expand_divides_on_stop`; `valid` drops from
  `expand_backspace` and `expand_other`; L1-L8 premises and L5 exactly as
  given; §81 deletes `on_stop`, `column_after` and `effective_spacing`.
- **Package obligations.** `evt_1qsmq4m2jk0fz` five obligations; keep
  `stop_gap`, `GapSpec` and `gap_spec` as the proof-side spec.
- **Base.** Main at the CAT-DATA-TEXT-UNEXPAND landing (#6274), named at
  kickoff.

## Order and owners

1. **Spec (spec-author, private candidate).** `spec/50-stdlib/80-tab-expansion.md`,
   `spec/50-stdlib/81-tab-unexpansion.md`,
   `conformance/stdlib/text/seed-text-expand.md`,
   `conformance/stdlib/text/seed-text-unexpand.md`. CV approves the chapters
   and seeds on the private tip; spec-leader hands the tip to foundation.
2. **Catalog (foundation, same branch).**
   `catalog/packages/Data/Text/{Expand,Unexpand}.ken.md` and
   `crates/ken-elaborator/tests/cat_data_text_{expand,unexpand}.rs`
   including the existing performance pins. Change read-set rows only if
   actual readers change. Re-sweep consumers at the base; no example or
   shared TSV change by default.
3. **Gates on the assembled exact SHA.** Foundation QA, then Architect
   review of spec and catalog together, then the Steward routes.

## Acceptance

- **AC-1.** Both packages check with every §80 law and coherence law proved
  and no new trusted declaration. Existing value rows are unchanged.
- **AC-2.** A doubling-ratio pin per package, in the package test. Time
  `k` and `2k` HT bytes on one line (Expand) and `k` and `2k` SP bytes on one
  line (Unexpand; its cost is per byte, so a tab-free line exposes it). Use
  `k` from 200 to 400, the minimum of 3 runs per size, in one process. Assert
  `t(2k)/t(k) < 3`. Linear gives about 2 and the current quadratic build
  about 4. The timed region is evaluation only: load and elaborate the
  package once, before either clock starts. A fixed cost inside the window
  dilutes the old build's ratio below 3 (about 13 s of fixed cost per `ken
  run` gives about 2.85 at k = 200). Show once, by hand and not in CI, on the
  pin's own path and window, that each pin reddens at the old package: Expand at
  f827ccf1e, Unexpand at the merged CAT-DATA-TEXT-UNEXPAND (36e4a48ae unless a
  respin lands; named at release). The old Expand takes about 6 minutes for
  this.
- **AC-3.** Foundation QA on the assembled SHA runs the real
  `cat_data_text_expand` suite, naming `seed_cases_selected_by_heading_evaluate`,
  and the Unexpand suite and seed consumer against the same providers, with
  every law body checked and both refused twins evaluated.
- **AC-4.** §81's Ken blocks typecheck against amended §80; no §81 block
  constructs `MkExpandState`; no byte arm in §80 or §81 calls a function of
  the column. Every existing §80 and §81 output row still derives (CV).
- **AC-5.** Whole-workspace CI green on the exact candidate (publisher path).
- **AC-6 (Steward `evt_52dv6bs8hmk79`).** Unexpand matches GNU at width one.
  GNU 9.7 starts each line, and restarts after LF, as if the previous byte
  were a blank; the landed §81 and package start with it false (Adversary
  `evt_p2vrjp83ejqt`: 280 of 776 differ at `-t 1`, none at 2, 3, 4 or 8).
  §81, seed and package start it true, and spec seed and package test carry
  `.x` at `-t 1` giving `Tx` in both modes, plus `LF SP` at end of input
  giving `LF HT`. If the proofs make this disproportionate, §81's client
  refuses `-t 1` instead, with CV approval; no silent divergence.

## Stop

Stop and report if an obligation or §81 law needs a premise beyond
coherence and the bridge, or if the pin's ratio on the repaired build is
not clearly below 3.

Checks: 4 fired: ken-interp `eval_checked` has no step or fuel counter at
origin/main f827ccf1e, so the pin uses a ratio of wall times. Machine speed
cancels out of the ratio. 8 fired: the quadratic build gives a ratio of
about 4, which the pin refuses; the old and new builds give identical
output, so an output row cannot be the pin.
