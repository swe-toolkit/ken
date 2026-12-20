---
id: SPEC-DATA-TEXT-EXPAND-TAB-COST
title: "§80's ExpandState makes every converted tab cost time linear in the column, Theta(k^2) per line of k tabs, and UNEXPAND inherits it on every byte. Carry the distance to the next stop in the state, state its coherence, and restate the laws against it"
status: closed
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: [CAT-DATA-TEXT-EXPAND-TAB-COST]
github: null
origin: "Adversary finding evt_55aax5c5y58ta on CAT-DATA-TEXT-EXPAND f827ccf1e (1000 tabs on one line: 582 s). Architect ruling evt_1qsmq4m2jk0fz, shape (a); pin correction evt_7khq03b87xy18. Steward scope call evt_3ffr47tt61fdn. Steward-framed 2026-12-20."
---

**Folded (Steward evt_6seszfb0qbjm).** This contract ships inside the
joint cut `CAT-DATA-TEXT-EXPAND-TAB-COST`; it has no separate candidate.
`55cf28c9a` is withdrawn (#6273 red on constructor arity).

# Carrying the tab-stop distance in §80's state

## Objective

Amend spec/50-stdlib/80-tab-expansion.md so that no byte transition costs
time proportional to the column. Expansion output does not change.

## Settled inputs

- **Governing ruling.** Architect `evt_1qsmq4m2jk0fz` gives the 3-field
  `ExpandState` (`column`, `to_stop`, `leading`), `expand_start`,
  `last_offset`, `forward_one`, `back_one`, `tab_gap`, the `byte_rule` arms,
  the proof-only `to_stop` and its coherence predicate, the five author
  obligations, and the effect on each of the six laws. Take them from the
  ruling. The enclave spells them in §80's own words.
- **Why not a computed remainder.** `Nat` is unary, so any function of the
  column that depends on `c mod n` walks the column (same ruling).
- **Accessors.** Export `expand_column`, `expand_leading` and
  `expand_on_stop`. The enclave decides whether `MkExpandState` stays
  exported.
- **Base.** Main at release, which includes `f827ccf1e` (EXPAND).

## Deliverable

The §80 amendment and the two seed updates at one exact tip:
`conformance/stdlib/text/seed-text-expand.md` and
`conformance/stdlib/text/seed-text-unexpand.md` (its `MkExpandState` row near
:247 needs the `tab_size`-dependent `to_stop` value). Seeds are the
conformance validator's.

## Acceptance

- **AC-1.** §80 §1–§3 state the new state, coherence, the restated
  `expand_backspace`, `expand_other` and `expand_stops` (coherence premise,
  column form kept), and a new coherence-preservation law. Every byte arm
  is O(1) or O(`tab_size`), as the ruling counts them.
- **AC-2.** Every existing §80 output row still derives from the amended rules,
  and the two seeds check against the amended text (CV approve).

## Stop

Hand back if a law needs a fact that does not follow from coherence, or if
any arm's output differs from the current §80 on a coherent state.

Checks: 4 fired: the Architect wrote every declaration and obligation in
vocabulary Expand imports at f827ccf1e (`leq_nat`, `add`, `stop_gap`,
`gap_spec`). 3 fired: the consumers on main are Expand.ken.md,
cat_data_text_expand.rs, and the two seeds (git ls-tree origin/main). There
is no examples/ consumer.
