---
id: CAT-SORTING-MERGE-JOIN
title: "The coreutils join client needs the sorted-input merge-join walk that SPEC-SORTING-MERGE-JOIN contracts, and no catalog package implements it. Add the walk and prove its Completion laws, so equal keys provably pair as a full cross product"
status: active
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-SORTING-MERGE-JOIN]
blocks: [APP-COREUTILS-JOIN]
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-SORTING-MERGE-JOIN. Foundation ring (L3) builds the component; Ergo builds the join client. Steward-framed, 2026-12-14."
---

# The sorted-input merge-join walk in the catalog

## Objective

Implement every declaration of the landed SPEC-SORTING-MERGE-JOIN
contract, in the package its AC-0 names, exactly as stated, and prove
each of its Completion laws at the stated type. Client: `examples/join`.

## Settled inputs

- **The contract.** The spec section SPEC-SORTING-MERGE-JOIN lands, with
  its AC-0 ruling and AC-2 seed. Release on that landing. Take the
  names, types, row type and recursion shape from the landed text, not
  from this frame.
- **The model.** `catalog/packages/Algorithm/Sorting/SortedCompare.ken.md`
  on main `0de91cec2`: a two-input walk generic over a Boolean order,
  with count and sortedness laws proved over it. Reuse its lemmas by
  import where the contract allows; do not edit it.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The walk and its laws in the package file, proved in Ken, with no
`Axiom`, `trusted_base()` unchanged as an identity set, and no
primitive, kernel, surface or host change. One test file under
`crates/ken-elaborator/tests/` in the shape of the sorted-compare test.

## Acceptance

- **AC-1.** Every Completion law is kernel-checked at its stated type. A
  mutation that pairs equal-key runs one for one leaves the count law
  refused. A mutation that drops a first-unpaired row leaves the
  unpaired law refused.
- **AC-2.** The contract's seed evaluates as written, and its refused
  twin fails comparison on rows, not on import or evaluation.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs a lemma about `le` that the landed
`LawfulClasses` or `Derived` does not provide, a new trusted
declaration, or a change to `SortedCompare`, `MergeSort` or `Dedup`.
