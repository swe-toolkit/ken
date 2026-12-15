---
id: SPEC-DATA-TEXT-UNEXPAND
title: "The coreutils unexpand client needs blanks converted to tabs at fixed stops over a chunked stream, and no spec chapter contracts it. Contract unexpand, with and without -a, with Completion laws including that expanding its output equals expanding its input"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: [SPEC-DATA-TEXT-EXPAND, SPEC-DATA-TEXT-EXPAND-LAW-PREMISES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: breadth over new laws on completed packages. Next Spec contract after SPEC-DATA-TEXT-EXPAND; it reuses §80's column model. Steward-framed, 2026-12-15."
---

# Converting blanks to tabs at fixed stops

## Objective

Contract the byte operation behind `LC_ALL=C unexpand [-a] [-t N]`, with
a `Completion laws` list. The client is `examples/unexpand`. It reads
through `readRange` in chunks, so the contract carries a state between
chunks. Unlike expand, unexpand must hold pending blanks until it knows
whether they reach a stop, so it needs a finish step as §79 does. Put it
in §80 or in a new chapter; the Architect rules the home in AC-0.

## Settled inputs (main `27aa7b7eb`, plus §80 at `6d7a9941f`)

- **Release.** Release when SPEC-DATA-TEXT-EXPAND AC-1 `6d7a9941f`
  (routed) lands. §80's column rules for BS, CR, LF and other bytes are
  the model, and `expand_list` is the reference in the main law.
- **GNU meaning (measured, coreutils 9.7, `LC_ALL=C`, `/` stands for
  LF, `.` for SP, `T` for HT, `B` for BS).**
  - Without `-a`, only blanks before the first nonblank of a line are
    converted: `....a.......b/` is unchanged; `........x/` becomes
    `Tx/`. `-t N` implies `-a`, and the default N is 8.
  - A run of blanks that reaches a stop becomes one HT; blanks after
    the last stop stay SPs: `.........x/` becomes `T.x/`, and `.......`
    with no stop reached stays as it is, even at EOF.
  - A single SP that reaches a stop stays an SP when a nonblank follows
    it, but becomes HT when another blank follows: at `-t 4`, `abc.d`
    is unchanged, while `abc..x` becomes `abcT.x` and `abc.` HT `x`
    becomes `abcTTx`. At `-t 1`, `a.b` is unchanged and `..x` becomes
    `TTx`.
  - An input HT absorbs the pending blanks before it: `..Tx/` becomes
    `Tx/`, and at `-t 4`, `.......Tx/` becomes `TTx/`.
  - BS steps the column back and ends a run: at `-t 4 -a`, `abB...x`
    becomes `abBTx`. CR advances by one: at `-a`, `a` CR `b......c`
    becomes `a` CR `bT.c`.
  - `-a` with blanks inside a line: `....a.......b/` becomes `....aT....b/`.
- **Scope.** `-a` and a single positive `-t N`. The client rejects tab
  lists, `--first-only` and `-t 0`. This chapter does no parsing or I/O.

## Deliverable

One chapter section with the state, byte step, chunk step, finish step,
whole-input function and the client boundary, plus its Completion laws.
The laws should include:
- **round trip:** `expand_list False N (unexpand_list a N xs)` equals
  `expand_list False N xs`, with whatever hypothesis the measured BS
  rows force, stated in the law;
- **chunked:** the chunk step over `a ++ b` equals the two steps joined,
  carrying the state;
- **bound:** the held bytes are blanks only, and fewer than N + 1 of them;
- the rule that a single blank before a nonblank stays SP, so the
  contract cannot be met by converting every run.

AC-2 adds a `conformance/stdlib/text/seed-text-unexpand.md` seed from the
measured rows above, including one row that crosses a chunk boundary
with blanks held.

## Acceptance

- **AC-0.** Met. The governing rulings are the Architect's latest in
  `thr_27rpdde5wvrfk`: home and law list `evt_5pq16e7zad62m`, the L6
  split `evt_5brh5fwtgqhw8`, and the round-trip premises
  `evt_5xwvgn8mr23ze`. Where these differ from this frame, the rulings
  govern; a later Architect post in that thread governs over them.
  AC-1 starts from main after SPEC-DATA-TEXT-EXPAND-LAW-PREMISES lands,
  since the chapter reuses `expand_sp`.
- **AC-1.** The chapter, with every measured row derivable from its
  rules. Each law has a named refused twin: the single-blank rule
  violated, held blanks dropped at the chunk boundary, and an HT that
  does not absorb pending blanks.
- **AC-2.** The seed, approved by the conformance-validator.

## Stop

Hand back if:
- the round trip fails on a measured GNU row that has no BS;
- the contract needs a change to §80's declarations;
- the held-blank state cannot be bounded.

Checks: 4 fired: §80 at `6d7a9941f` defines `ExpandState`, `expand_list`,
`is_tab`, `is_backspace` and the BS/CR column rules that this chapter
reuses; `is_blank` is at Fold:92 on main. 8 fired: the "convert every
run" mutant passes every row that has two or more blanks before a stop,
so the frame requires the `abc.d` row, which that mutant changes to
`abcTd`.
