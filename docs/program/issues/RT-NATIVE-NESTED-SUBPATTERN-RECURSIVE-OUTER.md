---
id: RT-NATIVE-NESTED-SUBPATTERN-RECURSIVE-OUTER
title: "A match arm that nests a constructor sub-pattern inside a recursive constructor, such as Cons (Some v) _ on List (Option Int), checks and runs on the interpreter but refuses native-build with E0074 (missing checked computational IH runtime match census metadata). The one-level spelling builds. Lower it natively, so both spellings build and exec equals run"
status: ready
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NESTED-CONSTRUCTOR-SUBPATTERN]
blocks: []
github: null
origin: "Architect RT-NATIVE-NESTED-CONSTRUCTOR-SUBPATTERN AC-0 evt_788yvcwngqpym points 4 and 6: the recursive-outer case is that WP's residual, with a recommended follow-up node. Native admission must not depend on how a client spells a pattern. Steward-filed per COORDINATION section 2."
---

# Nested sub-patterns under a recursive constructor lower natively

## Objective

`firsts`, matching `Cons (Some v) _ ↦ v; Cons None _ ↦ 5; Nil ↦ 9` on a
runtime `List (Option Int)`, native-builds and its exec equals `ken run`.

## Settled inputs (main `0140f8dab`; anchors re-checked at release)

- **The refusal.** `r6_list.ken` in
  `/workspaces/ken/.scratch/architect-rulings/nested-d0/fx/` gives E0074
  "target closure is missing required checked computational IH
  authoritative runtime match census metadata" on main and on the NESTED
  D0. `r6c_list.ken`, the one-level spelling, builds on both.
- **Why.** The outer constructor is recursive, so the elaborator's
  nested split puts the outer IH into the deferred tail with the later
  fields. checked_core's census predicate
  (`checked_match_uses_computational_recursive_hypothesis`,
  `checked_core.rs:1611`) refuses that method shape before erasure.
- **What NESTED leaves.** NESTED's `enter_match_branch` refuses a short
  method under a constructor with recursive positions
  (`match_branch_arity_mismatch`), and a deferred tail into a
  computational or convoy nested match (`match_deferred_tail_unsupported`).
  This WP lifts the first for the shape above.
- **The touched seams.** The census predicate (`checked_core.rs:1611`),
  the computational-IH method telescope (`prepare_method`,
  `compiler_driver.rs:1822`), and the deferred-tail alias slots, which an
  erased IH may leave without a runtime slot.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

Native lowering of a nested constructor sub-pattern under a recursive
outer constructor, in checked_core, compiler_driver and erasure, with
rows. No elaborator pattern-compilation, kernel or surface change.

## Acceptance

- **AC-0 (design, Architect, on NESTED's landed squash).** A D0 rules the
  census and telescope change, how an erased or runtime IH sits in the
  deferred tail, and which shapes keep refusing. It sweeps the consumers
  of the touched seams.
- **AC-1.** r6_list (runtime `pick` scrutinee, never a literal
  constructor) builds with exec = run on inputs giving each arm. Its base
  twin gives the E0074 above. A computational row whose arm consumes the
  outer IH under the nested sub-pattern builds with exec = run, or AC-0
  rules it out of scope with a measured refusal. A mutation that restores
  the recursive-constructor refusal makes each row refuse; restore it
  byte-identically.
- **AC-2.** NESTED's rows, r6c_list, and the erasure and checked_core
  unit rows pass by name.
- **AC-3.** Each touched package test target passes on the exact
  candidate by name. Full-workspace CI is green on the exact candidate.

## Stop conditions

- The design needs an elaborator pattern-compilation, kernel or surface
  change.
- The census change alters the outcome of any existing recursive match
  row.
- r6_list's base twin does not give E0074 on the landed base.

Checks: 4 fired. r6_list and r6c_list, and their outcomes, are read from
the Architect's D0 batch (`batch-NESTD0.out:29`, `:45`). 8 fired. The
one-level control builds on base, so a row that passes only by respelling
the pattern does not satisfy AC-1.
