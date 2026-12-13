---
id: CAT-DATA-TEXT-TAIL-FIELDS
title: "The coreutils `tail -n` and `cut -d -f` clients need the last n records of a chunked stream and delimiter field selection, and spec §77.2.2-2.4 contracts them but Data.Text.Lines does not implement them. Add the operations and the five checked laws, so chunked tail provably equals whole-input tail within its record bound"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-TAIL-FIELDS, CAT-DATA-TEXT-LINES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-TAIL-FIELDS (AC-1 22ab8e741, AC-2 b1610ccd6). Foundation ring (L3) builds the component; Ergo builds the `tail` and `cut` clients after its `wc` and `head` clients. Steward-framed."
---

# Last records and fields in the text-lines package

## Objective

Extend `Data.Text.Lines` (`catalog/packages/Data/Text/Lines.ken.md`)
with every declaration of spec §77.2.2-2.4, exactly as stated:
`tail_list`, `tail_bytes`, `TailState` with `MkTailState`, `tail_start`,
`tail_step`, `tail_finish`, `split_fields`, `join_fields` and `fields`.
Prove the five §77.4 laws `tail_suffix`, `tail_chunked`, `tail_bounded`,
`fields_join` and `fields_select` at their stated types. Clients: the
coreutils `tail -n` and `cut -d -f` tools.

## Settled inputs (main `b1610ccd6`)

- **The contract.** `spec/50-stdlib/77-text-lines.md` §2.2-2.4 and §4 as
  landed. The private helpers there (`keep_last`, `is_delim`,
  `tail_boundary`, `tail_held`, `tail_pending`, `keep_field`,
  `select_from`) are part of the statement. `is_delim` uses `eq_int` on
  `uint8_to_int`, never `uint8_deceq_eq`.
- **The base package.** `CAT-DATA-TEXT-LINES` (`a3ff42a86`, routed, not
  yet on main) creates the file and its test
  `crates/ken-elaborator/tests/cat_data_text_lines.rs`. Release on its
  landing and build on the landed file; do not start from the candidate.
- **The reuse set (§77.5), on `b1610ccd6`.** `Data.Collections.Derived`:
  `list_append` `:103`, `list_concat` `:109`, `take` `:131`, `map` `:560`,
  `filter` `:605`, `reverse` `:1564`. `Data.Collections.List`: `length`.
  `Data.Numeric.Nat.Order`: `min` `:62`. `Core.Classes.LawfulClasses`:
  `leq_nat` `:550`, `IsTrue`.
- **The seed.** `conformance/stdlib/text/seed-text-lines.md`
  `## stdlib/text/lines-tail-chunked` (AC-2, `b1610ccd6`).

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The added operations and laws in the package file, proved in Ken, no
`Axiom`, `trusted_base()` unchanged as an identity set, and no primitive,
kernel, surface or host change.

## Acceptance

- **AC-1.** The five laws are kernel-checked at the §77.4 types. A
  mutation of `tail_step` that clears the pending field at the end of each
  chunk leaves `tail_chunked` refused. A mutation of `split_fields` that
  drops empty fields leaves `fields_join` refused.
- **AC-2.** The seed's `lines-tail-chunked` block evaluates as written:
  `whole_tail` and `split_tail` both evaluate to `b"b\nc"`, and the
  refused twin evaluates to `b"\nc"` and fails
  comparison on bytes, not on import or evaluation.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs kernel conversion of `bytes_to_list` or
`uint8_to_int`, a state outside n records plus one LF-free partial, a new
trusted declaration, or a change to `Derived`.

Checks: 4 fired: every reuse enabler is named above at its line on
`b1610ccd6`; `leq_nat` is at `LawfulClasses.ken.md:550`. 3 fired: on
`b1610ccd6` `catalog/packages/Data/Text/` has no `Lines`; the package and
its one test come from `a3ff42a86`, and the only other consumer is the
spec seed.
