---
id: CAT-DATA-TEXT-VISIBLE-BYTES
title: "The coreutils cat client needs the cat -v/-T/-E rendering that SPEC-DATA-TEXT-VISIBLE-BYTES contracts, and no catalog package implements it. Add Data.Text.Visible and prove its thirteen Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-VISIBLE-BYTES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-VISIBLE-BYTES (§85 landed 96ec76af7, tree d11064b24 verified; Architect AC-0 evt_61d0pmyqgfb5x sized this child M). Foundation ring (L3) builds the component; Ergo builds the cat client after it lands. Steward-framed 2026-12-17."
---

# `cat -v/-T/-E` rendering in the catalog

## Objective

Implement every declaration of `spec/50-stdlib/85-visible-bytes.md`
exactly as stated, and prove its thirteen Completion laws at the stated
types. The client is `APP-COREUTILS-CAT`, framed after this lands.

## Settled inputs (origin/main `96ec76af7`)

- **The contract is the landed §85.** Take names, types and helper shapes
  from it, not from this frame: `VisibleMode`, `caret_byte`,
  `visible_byte`, `VisibleState`, `visible_start`, `VisibleStep`,
  `visible_step`, `visible_finish`, `visible_list`, `visible_bytes`, and
  the theorems of §4.1 (seven byte laws) and §4.2 (six stream laws).
- **Home.** `catalog/packages/Data/Text/Visible.ken.md`, module
  `Data.Text.Visible`, beside `Data.Text.Translate`. The Bytes operation
  is the list operation between `bytes_to_list` and `list_to_bytes`.
  `Data.Text.Expand` and its test file are the models.
- **Reuse (§85 §5).** `concat_map`, `list_append`, `list_all` from
  `Data.Collections.Derived`; `IsTrue`, `bool_not`, `bool_or`, `bool_and`
  from `Core.Classes.LawfulClasses`. Make Derived's private
  `concat_map_append` public for `visible_pointwise`'s corollary; do not
  add a third copy (`Core.Classes.EffectfulClasses.concat_map_append_distrib`
  is the second).
- **`visible_chunked` is the `squeeze_chunked` shape** with a private join
  helper (Architect AC-0).
- **Seed.** `conformance/stdlib/text/seed-visible-bytes.md` is on main.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

The package and its laws, proved in Ken, with no `Axiom`. `trusted_base()`
is unchanged as an identity set; no primitive, kernel, surface or host
change. One test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.tsv` rows, and the Derived export with a row that
imports `concat_map_append` from outside Derived.

## Acceptance

- **AC-0.** Before authoring the module, compile a skeleton of the data
  types and operations with all thirteen law statements at the WP base.
  Report each as checked or refused. No postulate. A refused statement is
  a stop.
- **AC-1.** All thirteen laws are kernel-checked at their stated types.
- **AC-2.** The seed rows evaluate byte-for-byte, through the seed if the
  harness reads it, otherwise as evaluations in the test. They include the
  five CR rows under `-E` alone (`a\rb\n`, `a\r\r\n`, `a\r` at EOF,
  `\r\n\r\n`, and `a\r` then `\nb\n` across two steps), and `-E`, `-T` and
  `-ET` without `-v` on `a\tb\x01\x7f\x89\x8a\xff\r\n`. The three refused
  twins each fail their named law: tab literal in the `M-` position (law
  4), subtract 0x40 (law 2), `-E` ignoring the CR rule (law 9).
- **AC-3.** CI is green.

## Stop conditions

- A law refuses at its stated type: stop to the Architect with the
  kernel's message.
- Making `concat_map_append` public breaks a Derived consumer: report the
  consumer list.

## Hard-stop inventory

§1a count 0.

Checks: 3 fired: `Data/Text/Visible` and chapter 85 have no consumers on
main; the one existing `visible` / `visible_text` pair is
`Application.Service.Connection` over `Char`, a different domain. 4 fired:
the reuse names are written from landed §85 §5 at `96ec76af7`.
