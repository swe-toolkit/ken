---
id: CAT-DATA-TEXT-LINES
title: "The coreutils `wc` and `head` clients need line records, word and line counts, and a chunked head prefix over bytes, and spec §77 contracts Data.Text.Lines but no package exists. Deliver the package with its operations and the five checked Completion laws, so chunked counting and chunked head provably equal their whole-input forms"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-LINES, LANG-KENFMT-SIGMA-CHAIN-BREAK]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils is the next driving application (wc, head, sort, uniq). Catalog child of SPEC-DATA-TEXT-LINES. Foundation ring (L3) builds the component; the Ergo ring builds the `wc` and `head` clients on it. Steward-framed."
---

# The text-lines package and its laws

## Objective

A new package `Data.Text.Lines`
(`catalog/packages/Data/Text/Lines.ken.md`) exports every declaration of
spec §77, exactly as stated: `Counts` with its accessors, `count_step`,
`count_list`, `count_bytes`, `split_lines`, `lines`, `head_list`,
`head_bytes`, `HeadStep`, `head_step`, `is_newline`, `is_ascii_space`, and
the five Completion laws `lines_concat`, `line_count_newlines`,
`count_chunked`, `head_prefix` and `head_chunked`. Clients: the coreutils
`wc` and `head` tools, and record splitting for `sort` and `uniq`.

## Settled inputs (spec `SPEC-DATA-TEXT-LINES`; release on its landing)

- **The contract.** `spec/50-stdlib/77-text-lines.md` as it lands. The
  candidate at framing is r2 `d595c232b` (CV approved `evt_5sssf2tqpt9c2`,
  Architect review next). If the landed text differs, the landed text
  governs.
- **The design.** The Architect's AC-0 (`evt_13a8hx5cfk8qv`): homes,
  classifiers, count state, records, head and the chunked step.
- **The reuse set (§77.5), all present on `1f8aa0a95`.**
  `Data.Collections.Derived`: `list_concat` `:109`, `take` `:131`,
  `filter` `:605`, `reverse` `:1564`, and `list_append`.
  `Data.Collections.List`: `length` `:26`. `Data.Numeric.Nat.Order`:
  `min` `:62`. `Core.Classes.LawfulClasses`: `IsTrue` `:58`.
  `Data.Binary.BytesPrimitiveContracts`: `bytes_concat_list_view` `:454`.
  `list_bytes_roundtrip` is a registry law (spec §37, `:283`).
- **The seed.** `conformance/stdlib/text/seed-text-lines.md` imports this
  package, including open clients of the five laws.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The package file, with every operation and the five laws proved in Ken,
no `Axiom`, `trusted_base()` unchanged as an identity set, and no
primitive, kernel, surface or host change.

## Acceptance

- **AC-1.** The five laws are kernel-checked at the §77.4 types. A
  mutation of `count_bytes` that clears the in-word flag before its first
  byte leaves `count_chunked` refused. A mutation of `head_step` that
  emits past the LF reaching zero leaves `head_chunked` refused.
- **AC-2.** The seed's cases run as written, including the reset-flag
  negative control, which must evaluate and disagree on the word count
  alone.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs kernel conversion of `bytes_to_list` or
`uint8_to_int`, a new trusted declaration, or a change to `Derived`.

Checks: 4 fired: every reuse enabler is named above at its line on
`1f8aa0a95`; `list_bytes_roundtrip` is a registry law, not a package
export. 3 fired: `catalog/packages/Data/Text/` on `1f8aa0a95` holds
`Codec`, `StringBijection` and `StringKeys`, with no `Lines`; the only
consumer is the spec seed.

## Symptom inventory (Architect, §1a count 1)

1. fence-11 Sigma component arguments at the chain nest under an opener
   packed onto a deeper continuation line; formatter output fails the
   capstone splay rule. Keyed on: the Sigma-chain fill layout.
   (`evt_5st81t10gkzqs`.) Held at `c5e519bf6`; after
   LANG-KENFMT-SIGMA-CHAIN-BREAK lands, run `ken fmt` on `Lines.ken.md`,
   then delta QA.
