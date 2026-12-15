---
id: SPEC-DATA-TEXT-EXPAND
title: "The coreutils expand client needs tab expansion to fixed stops over a chunked stream, and no spec chapter contracts it. Contract tab expansion, with and without -i, with Completion laws including that chunked expansion equals whole-input expansion"
status: ready
owner: spec
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils; 2026-12-06: breadth over new laws on completed packages. Next Spec contract after SPEC-DATA-TEXT-FOLD; its catalog child is the next Foundation component. Steward-framed, 2026-12-15."
---

# Expanding tabs to fixed stops

## Objective

Contract the byte operation behind `LC_ALL=C expand [-i] [-t N]`, with a
`Completion laws` list. The client is `examples/expand`, which reads its
input through `readRange` in chunks, so expansion is contracted over a
carried state. It works on `List UInt8` as §77, §78 and §79 do. The
catalog child goes to Foundation on landing, and the client to Ergo.

## Settled inputs (main `66ff4083d`)

- §78 (byte translation) and §79 (byte folding) are the models: a
  left-fold chunk step, a state with a stated bound, a `_chunked` law,
  and byte classifiers that compare by `eq_int` on `uint8_to_int`.
- **GNU meaning (measured, coreutils 9.7, `LC_ALL=C`, `/` stands for
  LF, `.` for SP).**
  - Every byte other than HT, BS and LF advances the column by one,
    including CR, FF, VT and bytes above 127. LF resets it to 0.
  - HT at column c becomes N − (c mod N) SPs, so at least one:
    `-t 4` turns `ab` HT `c` into `ab..c` and `abcd` HT `e` into
    `abcd....e`. The default N is 8. With `-t 1`, every HT is one SP.
  - BS is copied and steps the column back by one, but not below 0:
    `-t 4` turns `a` BS `b` HT `c` into `a` BS `b...c`, and BS `x` HT
    `c` into BS `x...c`.
  - CR does not reset the column: `-t 4` turns `ab` CR `c` HT `d` into
    `ab` CR `c....d`.
  - With `-i`, only HTs before the first byte on the line that is
    neither SP nor HT are expanded: `-i -t 4` turns HT `a` HT `b` into
    `....a` HT `b`, and SP HT `a` into `....a`.
- Tab lists (`-t 4,8`, `-t /N`, `-t +N`) and `unexpand` are not in
  scope unless the Architect admits them at AC-0 within the same state
  bound.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Completion laws (Architect rules the final list at AC-0)

1. `expand_no_tab`: without `-i`, the output contains no HT.
2. `expand_erase`: replacing each run of SPs that came from one HT by
   that HT gives the input back. Stated so that an inserted SP is
   distinguishable from an input SP, for example as segments.
3. `expand_stops`: an HT at column c produces N − (c mod N) SPs, where c
   counts as stated above, for N at least 1.
4. `expand_chunked`: a state fed `a` then `b` emits, in total, the
   expansion of `a ++ b`. The state is one column count and the `-i`
   leading-blank flag; it holds no bytes.

## Acceptance

- **AC-0 (Architect).** Rules the home (a new chapter and package
  beside §79, or a §79 subsection), the names, the column type (BS needs
  the true column, not the column mod N), and the scope of tab lists.
- **AC-1.** The section states every operation and law by public type.
  The CV and the Architect review it, with a Decision.
- **AC-2.** A seed where `-t 4` turns `a` BS `b` HT `c` into `a` BS
  `b...c`, fed whole or split after the `b` (column 1, so a reset gives
  four SPs), and turns `ab` CR `c` HT `d` into `ab` CR `c....d`. Refused
  twins: a state that resets the column at a chunk boundary, and one
  that resets it at CR (`c...d`).

## Stop

Hand back if law 4 needs the state to hold bytes, or if the BS rule
needs a change to a primitive byte operation.

Checks: 1 fired: each GNU example above was run on coreutils 9.7 under
`LC_ALL=C` and read back with `sed -n l`; the CR and BS rows contradict
the common assumption that expand resets at CR. 6 fired: the column is
unbounded under long lines, so the bound claimed is on bytes held, not
on the column's size.
