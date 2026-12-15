---
id: SPEC-DATA-TEXT-EXPAND-LAW-PREMISES
title: "Three of §80's tab-expansion laws depend on byte-value facts the kernel cannot reduce, so CAT-DATA-TEXT-EXPAND cannot prove them without new trust. Restate them against a public expand_sp constant, and give the class laws their disjointness premises"
status: ready
owner: spec
size: S
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-EXPAND]
blocks: [CAT-DATA-TEXT-EXPAND, SPEC-DATA-TEXT-UNEXPAND]
github: null
origin: "CAT-DATA-TEXT-EXPAND hard stop at base 98b60754c (thr_3fw9fthbvy36v): the SP literal-value fact is unprovable without new trust. Architect ruling evt_5hdf1zak1eqjd, route (1), needs no trust. Steward-framed, 2026-12-15."
---

# Stating §80's laws without literal byte facts

## Objective

Amend spec/50-stdlib/80-tab-expansion.md so that each of its six
Completion laws can be proved in the catalog with no trusted declaration.
Nothing else in §80 changes.

## Settled inputs

- **Governing ruling.** Architect `evt_5hdf1zak1eqjd` in
  `thr_3fw9fthbvy36v`, parts A and B. It names the constant, the two
  predicates, the two restated laws, the prose required for the weaker
  `expand_no_tab`, and the six disjointness premises. Take them from the
  ruling; if a later Architect post in that thread refines it, the later
  post governs.
- **Base.** Main `98b60754c`, where §80 AC-1 landed.

## Deliverable

The §80 amendment, as ruled, at one exact tip.

## Acceptance

- **AC-1.** §80 carries ruling parts A and B exactly, and no law
  mentions `not_space` or applies a byte test to a literal.
- **AC-2.** Every existing §80 row still derives from the amended rules,
  and the AC-2 seed `conformance/stdlib/text/seed-text-expand.md` needs
  no change.

## Stop

Hand back if:
- any law still needs a fact about the value of a literal byte;
- the amendment changes the behaviour of any declaration rather than the
  statement of a law.

Checks: 4 fired: `not_space`, `expand_no_tab`, `expand_stops`,
`expand_newline` and `expand_backspace` are in §80 on main `98b60754c`.
