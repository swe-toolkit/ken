---
id: CAT-DATA-TEXT-TRANSLATE
title: "The coreutils tr client needs byte translation, deletion and chunked squeezing, which SPEC-DATA-TEXT-TRANSLATE contracts but no catalog package implements. Add the operations and prove their Completion laws, so chunked squeeze provably equals whole-input squeeze"
status: active
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-DATA-TEXT-TRANSLATE]
blocks: [APP-COREUTILS-TR]
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-DATA-TEXT-TRANSLATE. Foundation ring (L3) builds the component; Ergo builds the tr client. Steward-framed, 2026-12-13."
---

# Byte translation in the catalog

## Objective

Implement every declaration of the landed SPEC-DATA-TEXT-TRANSLATE
contract, in the package its AC-0 names, exactly as stated, and prove
each of its Completion laws at the stated type. Client: `examples/tr`.

## Settled inputs

- **The contract.** The spec section SPEC-DATA-TEXT-TRANSLATE lands,
  with its AC-0 ruling and AC-2 seed. Release on that landing; take
  names, types, private helpers and the state shape from the landed
  text, not from this frame.
- **The model.** `catalog/packages/Data/Text/Lines.ken.md` on main
  `97e986a70`: the chunk fold `tail_step` and its law `tail_chunked`,
  and the `eq_int` byte comparisons of `is_newline` and `is_delim`.
- **Reuse.** `Data.Collections.Derived` (`map`, `filter`,
  `list_append`) as the contract names them. Do not add to `Derived`.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The operations and laws in the package file, proved in Ken, no
`Axiom`, `trusted_base()` unchanged as an identity set, and no
primitive, kernel, surface or host change. One test file under
`crates/ken-elaborator/tests/` in the shape of `cat_data_text_lines.rs`.

## Acceptance

- **AC-1.** Every Completion law is kernel-checked at its stated type.
  A mutation of the squeeze step that resets its state at the end of
  each chunk leaves the chunked law refused. A mutation of the
  translation map that takes the first occurrence in SET1 instead of
  the last leaves the map law refused.
- **AC-2.** The contract's seed evaluates as written, and its refused
  twin fails comparison on bytes, not on import or evaluation.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs kernel conversion of `bytes_to_list` or
`uint8_to_int`, a state larger than the contract states, a new trusted
declaration, or a change to `Derived`.
