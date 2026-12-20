---
id: CAT-DATA-TEXT-EXPAND-TAB-COST
title: "Data.Text.Expand converts a tab in time linear in its column and Data.Text.Unexpand tests a stop in time linear in the column on every byte. Implement §80's to_stop state in Expand, read it in Unexpand, and pin linear cost"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-EXPAND-TAB-COST, CAT-DATA-TEXT-UNEXPAND, SPEC-DATA-TEXT-UNEXPAND-TAB-COST]
blocks: []
github: null
origin: "Adversary finding evt_55aax5c5y58ta (Expand, 1000 tabs: 582 s). Architect ruling evt_1qsmq4m2jk0fz (also finds UNEXPAND Theta(c) per byte at Unexpand:298); pin form evt_7khq03b87xy18, evt_6zjcccjfsvec4; timed-window caution evt_5ee24ks4nt9s2. Steward-framed 2026-12-20."
---

# Linear-cost tab expansion and unexpansion

## Objective

Make `Data.Text.Expand` and `Data.Text.Unexpand` cost time linear in their
input, with output unchanged. One WP covers both because the state change
breaks Unexpand's construction of `ExpandState`.

## Settled inputs

- §80 as amended by `SPEC-DATA-TEXT-EXPAND-TAB-COST`, and §81 as amended by
  `SPEC-DATA-TEXT-UNEXPAND-TAB-COST`. They are the contract.
- Architect `evt_1qsmq4m2jk0fz`: the declarations, the five obligations (each
  an induction on `c` or `k`, checked by hand), and the instruction to keep
  `stop_gap`, `GapSpec` and `gap_spec` as the proof-side spec. Obligation 1
  connects them.
- Unexpand reads `expand_on_stop` on the next state and deletes
  `stop_distance`, `distance_after` and `effective_spacing`.
- Consumers: `catalog/packages/Data/Text/Expand.ken.md`,
  `catalog/packages/Data/Text/Unexpand.ken.md`,
  `crates/ken-elaborator/tests/cat_data_text_expand.rs` (law strings at
  :174-184), `crates/ken-elaborator/tests/cat_data_text_unexpand.rs`, and
  `examples/expand/expand.ken.md` if it has landed and matches the
  constructor.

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
- **AC-3.** Whole-workspace CI green on the exact candidate (publisher path).

## Stop

Stop and report if an obligation needs a premise that §80 does not
provide, or if the pin's ratio on the repaired build is not clearly below 3.

Checks: 4 fired: ken-interp `eval_checked` has no step or fuel counter at
origin/main f827ccf1e, so the pin uses a ratio of wall times. Machine speed
cancels out of the ratio. 8 fired: the quadratic build gives a ratio of
about 4, which the pin refuses; the old and new builds give identical
output, so an output row cannot be the pin.
