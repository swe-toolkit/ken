---
id: LANG-NAT-DECIMAL-LITERAL-KERNEL-MISMATCH
title: "A numeric literal at an expected type that gives it no meaning passes elaboration and is then rejected by the kernel with an internal TypeMismatch. Refuse it as a surface error on the literal"
status: ready
owner: language
size: S
tier: T2
gate: architect
depends_on: []
blocks: []
github: null
origin: "Ergo finding evt_dm4m65tq84dk (APP-COREUTILS-SLEEP), triaged by language-leader evt_4a453rhk8rppw; Steward repro 2026-12-20 with the ken binary at 4a015087a. L1b language queue after LANG-CONVOY-NESTED-INDEX-BINDER-PREMISE. Steward-framed 2026-12-20."
---

# A Nat-typed integer literal reaches the kernel ill-typed

## Objective

A literal in a typed position elaborates at the expected type (`35 §4`,
expected-type override), or it fails with a surface diagnostic. It must not
pass elaboration and fail in the kernel.

## Fixed inputs

Measured with the ken binary built at 4a015087a, on a scratch module:

| source | result |
|---|---|
| `const nine_places : Nat = (9 : Nat)` | `KernelRejected { error: TypeMismatch { expected: Dg70, found: g6 } }` |
| `const nine_places : Nat = 9` | same |
| `fn nine (u : Nat) : Nat = 9` | same |
| `const z : Nat = Zero` | accepted |
| `const i : Int = 9` | accepted |

## Rulings that widened this WP

- **Scope** (Steward `evt_ye32wdfpv8d3`, `evt_1dnre4bpqacq1`): every
  numeric literal at an expected type that does not admit it. String and
  character literals and all non-literal mismatches are out.
- **Outcome** (Architect `evt_53yggrpzsryvm`): refuse, in
  `check_refined_number_literal`. A type that may still reduce inside a
  `let` body or a match branch is left to the kernel (Architect
  `evt_76s01j53eb5xp`).
- **Ascription at a stuck type is out** (Steward `evt_6kv6pye2twtgq`):
  main accepts it for any term, and
  `LANG-ELAB-TYPE-ASCRIPTION-NOT-ENFORCED` owns it.
- The stale `Nat` literal prose in `examples/sleep/sleep.ken.md` and the
  comment in `cat_ds5b_dependent_match_refinement_acceptance.rs` are in
  scope, text only.

## Acceptance

- **AC-1.** Each refused row of `evt_53yggrpzsryvm` section 5 gives a
  surface error whose kind and span, on the literal, a test asserts. The
  accepted controls there are unchanged.
- **AC-2.** Reverting the repair brings `KernelRejected` back on the `Nat`
  row and on one non-`Nat` row.
- **AC-3.** CI green on the exact candidate (publisher path).

## Stop

Stop and report if a program on `main` (catalog, examples or a test) that
is accepted today is refused by the new check. A wrong ascription such as
`((9 : Nat) : Int)` is not such a program: refusing it is what spec 39's
`RAsc` rule requires.

## Hard-stop inventory

§1a count 1: `ee379a252` rejected (`evt_76s01j53eb5xp`).

Checks: 4 fired: re-ran all five rows at 4a015087a in scratch (natlit/),
with the results as tabled. 8 fired: "not `KernelRejected`" passes under
either outcome, so AC-1 names the kind and span.
