---
id: CAT-COLLECTIONS-CONTAINS-IN-ITS-PLACE
title: "The test whether a list holds an element, and two functions on numbers, stand where they belong"
status: merged
owner: foundation
size: S
tier: T2
gate: architect
depends_on: [APP-COREUTILS-WHOAMI-GROUPS]
blocks: []
github: null
origin: "Architect, review of WHOAMI-GROUPS, evt_6qg9pn0k3gc7x: Groups defines is_in, which the catalog has as contains in the graph package. Steward-framed 2026-12-29. L3."
---

# contains stands with the lists

## Objective

`contains` (is an element in a list, for a type with a decidable equality) moves from
`Algorithm.Graphs.Dependency` to `Data.Collections.Derived`.
`Capability.System.Groups` uses it and no longer defines `is_in`.

`two_to` (a power of two) and `half` move to `Data.Numeric.Nat.Arithmetic`.

## Fixed inputs

- Importing the graph package makes each start of `groups` 0.7 s slower (3.4 s of
  processor time against 2.7 s), which is why `Groups` has its own copy.
- The Architect tried the move: `Derived`, `Dependency`, `Groups`, `ApparentUsage`
  and `NatBox` check, and no proof changes. The files are in
  `/workspaces/ken/.scratch/arch-who/t3/catalog/packages/`; two still need `ken fmt`.
- `Dependency` imports `contains` and exports it again, so its clients stay as they
  are. `cat_graphs_dependency.rs` asserts that the graph package owns it: that
  follows.
- `is_in` becomes `contains Int DecEq_instance_Int`. Its clients today are the laws
  of `Groups` and one test.
- `two_to` and `half` are public in `Data.Collections.OrderedTable`. Private copies
  are `two_pow` in `Data.Numeric.Binary` and `half` in the package of `MergeSort`
  (Architect, `evt_7k1zd00qhkhje`).

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-1.** One definition of the test in the catalog. `is_in` is gone, and so is any
  other copy for a type with a decidable equality that a search of `catalog/` and
  `examples/` finds at no cost to the start of its program; name those that stay.
- **AC-1a.** One definition each of `two_to` and `half`. The laws that use them keep
  their statements but for the name.
- **AC-2.** The laws of `Groups` keep their statements but for the name.
- **AC-3.** A start of `groups` is not slower than before by more than a tenth.
- **AC-4.** `cat_derived_pub_export`, `cat_graphs_dependency`,
  `cat_coreutils_whoami_groups`, `cat_accounts_and_tool_reports` and `rosetta` are
  green. CI is green.

## Stop

- `Derived` would have to import something that it does not import today.

Checks: 4 fired: the Architect's files are the move itself, and they check. 3 did not
get a full answer here: the search for further copies is AC-1.
