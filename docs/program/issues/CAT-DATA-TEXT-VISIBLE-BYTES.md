---
id: CAT-DATA-TEXT-VISIBLE-BYTES
title: "The coreutils cat client needs the cat -v/-T/-E rendering that SPEC-DATA-TEXT-VISIBLE-BYTES contracts, and no catalog package implements it. Add Data.Text.Visible and prove its twelve Completion laws"
status: ready
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-VISIBLE-BYTES]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-VISIBLE-BYTES (§85 landed 96ec76af7, tree d11064b24 verified; Architect AC-0 evt_61d0pmyqgfb5x sized this child M). Foundation ring (L3) builds the component; Ergo builds the cat client after it lands. Steward-framed 2026-12-17; amended the same day to the TCB-free §85 (Architect ruling evt_6fjezk0hfcryf, amendment 3dc536eed, Architect constraints evt_2sbehs5cevmww)."
---

# `cat -v/-T/-E` rendering in the catalog

## Objective

Implement every declaration of `spec/50-stdlib/85-visible-bytes.md`
exactly as stated, and prove its twelve Completion laws at the stated
types. The client is `APP-COREUTILS-CAT`, framed after this lands.

## Settled inputs (§85 as amended at `3dc536eed`)

- **The contract is the landed §85.** Take names, types and helper shapes
  from it, not from this frame: `VisibleMode`, `caret_byte`,
  `visible_byte`, `VisibleState`, `visible_start`, `VisibleStep`,
  `visible_step`, `visible_finish`, `visible_list`, `visible_bytes`, and
  the theorems of §4.1 (seven byte laws) and §4.2 (five stream laws).
  Byte tests are `visible_code` Int-code premises. The printable-output
  bound is a tested property (§5), not a law.
- **Home.** `catalog/packages/Data/Text/Visible.ken.md`, module
  `Data.Text.Visible`, beside `Data.Text.Translate`. The Bytes operation
  is the list operation between `bytes_to_list` and `list_to_bytes`.
  `Data.Text.Expand` and its test file are the models.
- **Reuse (§85 §5).** `concat_map`, `list_append` from
  `Data.Collections.Derived`; `IsTrue`, `bool_not`, `bool_or`, `bool_and`
  from `Core.Classes.LawfulClasses`. Make Derived's private
  `concat_map_append` public for `visible_pointwise`'s corollary; do not
  add a third copy (`Core.Classes.EffectfulClasses.concat_map_append_distrib`
  is the second).
- **`visible_chunked` is the `squeeze_chunked` shape** with a private join
  helper (Architect AC-0).
- **Seed.** `conformance/stdlib/text/seed-visible-bytes.md`, as amended.
- **Partial work.** `c868b1368` on `wp/CAT-DATA-TEXT-VISIBLE-BYTES` proves
  L1, L2, L8, L11 and L12, which the amendment did not change. Build on it.

## Output spellings the laws require (Architect `evt_2sbehs5cevmww`)

§85 leaves these spellings open. The kernel cannot relate a UInt8 literal
to `uint8_to_int`, so only these forms make the laws provable. The runtime
bytes are the same either way.

1. Raw CR emission, in rule 1's release and in `visible_finish`, is
   `int_to_uint8_raw visible_cr_code`, never `(13 : UInt8)`. L10's CR case
   closes through `int_eq_sound`, `cong int_to_uint8_raw` and
   `sym (uint8_int_retract x)`.
2. The CRLF branch emits literal `94` and `77` and then
   `visible_byte m l`. It never calls `caret_byte c`.
3. HT and LF outputs emit the input byte `b`, as the law forms do. The
   `-E` form is `Cons (36 : UInt8) (Cons b Nil)`. Low controls use
   `caret_control_form`'s exact term.
4. `caret_byte` is a top-level split on `caret_is_high b`. Its False arm is
   the three-case non-high function, and its True arm applies that same
   function to `caret_low b`, so L4 closes by rewriting with `low`.
5. Exclusion between L1, L2 and L4 uses the catalog axiom `ord_int_trans`
   (LawfulClasses §8) and `leq_int` reduction on literals. This adds no
   identity to `trusted_base()`, but the package's trust closure lists it.
6. Distinct codes are excluded by a Bool case. In the True case,
   `int_eq_sound` gives `Equal Int k j`, which computes to Bottom.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch.

## Deliverable

The package and its laws, proved in Ken, with no new `Axiom` (only the
existing `ord_int_trans` of item 5). `trusted_base()` is unchanged as an
identity set; no primitive, kernel, surface or host change. One test file under `crates/ken-elaborator/tests/` with its
`scripts/ci-read-sets.d/<test-stem>.tsv` rows, and the Derived export with a row that
imports `concat_map_append` from outside Derived.

## Acceptance

- **AC-0.** On the partial branch, state all twelve amended laws and check
  the probe `eq_int (10 : Int) (9 : Int) = False` first. Report each law as
  checked or refused. No postulate. A refused statement is a stop.
- **AC-1.** All twelve laws are kernel-checked at their stated types.
- **AC-2.** The seed rows evaluate byte-for-byte, through the seed if the
  harness reads it, otherwise as evaluations in the test. They include the
  five CR rows under `-E` alone (`a\rb\n`, `a\r\r\n`, `a\r` at EOF,
  `\r\n\r\n`, and `a\r` then `\nb\n` across two steps), and `-E`, `-T` and
  `-ET` without `-v` on `a\tb\x01\x7f\x89\x8a\xff\r\n`. Each of the seed's
  refused twins T01 (law 4), T02 (law 2) and T03 (law 9) fails its law by
  exact bytes. The §5 sweep covers 256 singleton bytes in all 8 modes, with
  exact bytes, and checks the printable bound on every `-v` output.
- **AC-3.** CI is green.

## Stop conditions

- A law refuses at its stated type: stop to the Architect with the
  kernel's message.
- Making `concat_map_append` public breaks a Derived consumer: report the
  consumer list.

## Hard-stop inventory

§1a count 0.

Checks (amendment): 4 fired: the six spellings are the Architect's
obligations written in delivered vocabulary at `3dc536eed`. The
distinctness probe is unmeasured and is AC-0's first act. 3 fired: the
Architect's grep at `3dc536eed` found stale "thirteen" only in this frame,
which this amendment fixes.

Checks (original): 3 fired: `Data/Text/Visible` and chapter 85 have no consumers on
main; the one existing `visible` / `visible_text` pair is
`Application.Service.Connection` over `Char`, a different domain. 4 fired:
the reuse names are written from landed §85 §5 at `96ec76af7`.
