---
id: CAT-SORTING-SORTED-COMPARE
title: "The coreutils comm client needs the sorted-input merge walk that SPEC-SORTING-SORTED-COMPARE contracts, and no catalog package implements it. Add the walk and prove its Completion laws, so each input is provably recovered from the output"
status: merged
owner: foundation
size: M
tier: T2
gate: architect
depends_on: [SPEC-SORTING-SORTED-COMPARE]
blocks: []
github: null
origin: "Operator 2026-12-11: verified coreutils. Catalog child of SPEC-SORTING-SORTED-COMPARE. Foundation ring (L3) builds the component; Ergo builds the comm client. Steward-framed, 2026-12-14."
---

# The sorted-input merge walk in the catalog

## Objective

Implement every declaration of the landed SPEC-SORTING-SORTED-COMPARE
contract, in the package its AC-0 names, exactly as stated, and prove
each of its Completion laws at the stated type. Client: `examples/comm`.

## Settled inputs

- **The contract.** The spec section SPEC-SORTING-SORTED-COMPARE lands,
  with its AC-0 ruling and AC-2 seed. Release on that landing; take
  names, types, the row type and the sortedness predicate from the
  landed text, not from this frame.
- **The model.** `catalog/packages/Algorithm/Sorting/MergeSort.ken.md`
  and `Dedup.ken.md` on main `643f07a9a`: a walk generic over a Boolean
  order, and laws proved over it.
- **The order.** `bytes_ord_leq` (`Core.Classes.LawfulClasses`), the
  order the client passes. Use its landed laws; do not add to them.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Deliverable

The walk and its laws in the package file, proved in Ken, no `Axiom`,
`trusted_base()` unchanged as an identity set, and no primitive,
kernel, surface or host change. One test file under
`crates/ken-elaborator/tests/` in the shape of the merge-sort test.

## Acceptance

- **AC-1.** Every Completion law is kernel-checked at its stated type.
  A mutation that keeps the second cursor in place on a common row
  leaves the recovery law refused. A mutation that emits a common row
  as first-only leaves the common-count law refused.
- **AC-2.** The contract's seed evaluates as written, and its refused
  twin fails comparison on rows, not on import or evaluation.
- **AC-3.** `trusted_base()` is the same identity set before and after.

## Stop

Hand back if a law needs a lemma about `leq` that the landed
`LawfulClasses` does not provide, a new trusted declaration, or a
change to `MergeSort` or `Dedup`.
