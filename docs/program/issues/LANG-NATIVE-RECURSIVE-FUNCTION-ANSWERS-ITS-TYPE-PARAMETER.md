---
id: LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-ITS-TYPE-PARAMETER
title: "Ordinary code is refused natively: a recursive function whose result type is a type parameter, such as foldl of the catalog"
status: active
owner: foundation
size: S
tier: T1
gate: architect
depends_on: []
blocks: [LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION]
github: null
origin: "runtime-implementer 2026-12-29, evt_22p4cx9hb67kj, beside LANG-NATIVE-LIBRARY-GENERIC-AND-HIGHER-ORDER-EXPORTS. Reproduced by the Steward on the compiler of 4289ada48. L1b."
---

# A recursive function that answers its own type parameter

## Objective

This function builds natively and answers as `ken run` does:

```ken
fn myfold (a : Type) (b : Type) (f : b → a → b) (z : b) (xs : List a) : b =
  match xs { Nil ↦ z; Cons h t ↦ myfold a b f (f z h) t }
```

## Fixed inputs

- **The refusal:** `E0075`, lane `unreadable_match_motive_sort`, "motive result sort
  is not readable from delivered declarations", for `myfold`, its right-fold twin,
  and `Data.Collections.List.foldl` used at `Int`. `ken run` answers all three.
  Programs: `/workspaces/ken/tmp/libgen/w/fold/`, copies and logs in
  `/workspaces/ken/tmp/stw-foldt.1XTB/`.
- **What builds today (reported, not rerun):** a recursive generic function with
  another result type (`Int`, `List b`, `Tree a`), and a function without recursion
  that answers its type parameter.
- **Where it is refused:** `validate_supported_match_motive` in
  `crates/ken-elaborator/src/checked_core.rs` (`:5728`), when
  `inspect_non_dependent_motive` cannot tell the sort of the result type. The refusal
  for a sort that really cannot be read is right and stays; it is there so that a
  match on a proof is not taken for a match on data.
- **Not the same:** `LANG-NATIVE-TYPE-HEAD-DECODER-DESYNC` corrects a wrong message
  for other programs and builds none.

If a fixed input is false on the landed base, stop and report the mismatch.

## Acceptance

- **AC-0 (Architect), before the repair.** Where the reader loses the sort of the
  type parameter, and why a function without recursion does not reach that place.
- **AC-1.** Rows in both lanes: `myfold`; its right-fold twin; the catalog's `foldl`
  at `Int` and at a record that the program declares; a fold over a tree with two
  recursive calls; a recursive function that answers its parameter and has a
  parameter of a function type that keeps a local value.
- **AC-2.** A result whose type is a type parameter of sort `Prop`, or a value that
  the checker cannot place, is still refused, with the lane it has today.
- **AC-3.** A mutation that takes every variable for a type reddens AC-2.
- **AC-4.** The handoff says which public functions of the catalog have this form and
  now build. CI is green.

## Stop

- It needs a change to the kernel or to the form of the saved checks.

Checks: 3 fired: `docs/program/issues/` was searched for the lane and for the
message; the one hit is named above. 4 fired: the three programs were built and run:
refused natively, 7 in `ken run`.
