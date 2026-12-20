---
id: SPEC-DATA-TEXT-UNEXPAND-TAB-COST
title: "§81 builds the two-field ExpandState that §80 no longer has and tests a stop by walking the column on every byte. Move §81 onto §80's carried stop distance and give its laws a stated link to coherence"
status: closed
owner: spec
size: S
tier: T1
gate: architect
depends_on: [SPEC-DATA-TEXT-EXPAND-TAB-COST]
blocks: [CAT-DATA-TEXT-EXPAND-TAB-COST]
github: null
origin: "Architect review evt_68eg4bc1d1c90 of SPEC-DATA-TEXT-EXPAND-TAB-COST 55cf28c9a: §81 still constructs the 2-field MkExpandState and stops on on_stop (column_after ...) at :256. Steward sequencing: separate follow-up that blocks the CAT frame. Steward-framed 2026-12-20."
---

**Folded (Steward evt_6seszfb0qbjm).** This contract ships inside the
joint cut `CAT-DATA-TEXT-EXPAND-TAB-COST`; it has no separate candidate.
`55cf28c9a` is withdrawn (#6273 red on constructor arity).

# Moving §81 onto the carried stop distance

## Objective

Make spec/50-stdlib/81-tab-unexpansion.md well-typed against §80 as amended
by `SPEC-DATA-TEXT-EXPAND-TAB-COST`, with no per-byte step that walks the
column. Unexpansion output does not change.

## Settled inputs

- **Contract it builds on.** §80 at `SPEC-DATA-TEXT-EXPAND-TAB-COST`'s merge:
  the 3-field `ExpandState`, `expand_start`, the accessors `expand_column`,
  `expand_leading`, `expand_on_stop`, and the private `countdown` and
  `coherent`.
- **Scope, from the Architect's review `evt_68eg4bc1d1c90`.**
  1. Replace §81's per-byte stop test, `on_stop tab_size (column_after ...)`
     (:256 at `55cf28c9a`), with a read of the carried state
     (`expand_on_stop`).
  2. Give §81's laws a way to state coherence: either §80 exports `coherent`,
     or §80 adds the law `coherent tab_size s -> expand_on_stop s = True <->
     Divides (Suc (last_offset tab_size)) (expand_column s)`. The enclave
     picks one; that link is the only §80 change in scope.
  3. Rewrite every 2-field `MkExpandState` use in §81 (:157-159, :191,
     :240-282, :347-354 at `55cf28c9a`) through `expand_start` and the
     accessors.
- **Base.** Main at release, which includes the EXPAND-TAB-COST merge.

## Deliverable

The §81 amendment (plus the one §80 link above) and any
`conformance/stdlib/text/seed-text-unexpand.md` rows the rewrite touches, at
one exact tip. Seeds are the conformance validator's.

## Acceptance

- **AC-1.** §81's Ken blocks typecheck against amended §80, no §81 block
  constructs `MkExpandState` directly, and no per-byte arm calls a function
  of the column. The Architect counts each arm O(1) or O(`tab_size`).
- **AC-2.** Every existing §81 output row still derives from the amended
  rules, and the unexpand seed checks against the amended text (CV approve).

## Stop

Hand back if a §81 law needs a fact about the state beyond coherence and the
stop link, or if any arm's output differs from current §81 on a coherent
state.

Checks: 3 fired: the Architect's `git grep -l MkExpandState` at `8bf11e213`
finds 6 files; five are covered by EXPAND-TAB-COST or CAT-TAB-COST, and §81
is the sixth, this frame. 4 fired: the stop link is written in §80's
vocabulary (`expand_on_stop`, `last_offset`, `expand_column`, `Divides`).
