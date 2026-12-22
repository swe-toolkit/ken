---
id: RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER
title: "native-build stops with an internal planner error (N0003, planned node has no function unit owner) on a vector match beside a parameter whose type mentions the vector's length. ken check and ken run accept it"
status: ready
owner: verify
size: M
tier: T1
gate: architect
depends_on: []
blocks: []
github: null
origin: "Architect evt_2ja3b3a4cqrxr, found on main while ruling on LANG-CONVOY-PLANNER-SIBLING-REFUSALS. Reproduced by the Steward with four controls. L1b native-build. Steward-framed 2026-12-22."
---

# A vector match beside a parameter of the same length builds

## Objective

A function that matches a vector while another parameter's type mentions the
vector's length builds natively and gives the interpreter's result.

## Fixed inputs (built and run by the Steward on the `e60f526ca` compiler)

- **The program** is
  `/workspaces/ken/tmp/vector-sibling-probe/with_param.ken`. Its core:

  ```ken
  fn t (n : Nat) (w : V Nat n) (xs : V Nat (Suc n)) : Nat = match xs { VC k x rest ↦ x }
  fn go (k : Nat) (n : Nat) (w : V Nat n) (v : V Nat (Suc n)) : Nat = match k { Zero ↦ t n w v; Suc j ↦ go j n w v }
  ```

  `ken run` prints the answer. `native-build` stops with `N0003`, "planned
  node has no function unit owner".
- **Four controls in the same directory build and equal `ken run`:**

  | Program | Difference |
  |---|---|
  | `no_param` | no `w` |
  | `plain_param` | `w : Nat` |
  | `other_length` | `w : V Nat m`, another length |
  | `zip` | two vectors of length `n`, matched one inside the other |

- The same error comes with `i : Fin n` or `g : V Nat n → Nat` in place of
  `w`, whether or not the arm uses it (Architect, not rerun).
- **Not known:** the cause. Two sites raise the text, `semantic_ir.rs` and
  `closure.rs`, both under `cranelift_backend/planning/static_transition/`.

If a fixed input is false on the landed base, stop and report the mismatch.
`LANG-CONVOY-PLANNER-SIBLING-REFUSALS` changes which matches take the coupled
plan, so repeat the five builds once it lands.

## Deliverable

AC-0, to the Architect before code: which node has no owner, why, and the
repair. Then the repair.

## Acceptance

- **AC-1.** `with_param` and its forms with `Fin n` and with a function
  parameter build natively and equal the interpreter, with the arm using the
  parameter in at least one row.
- **AC-2.** The four controls keep their output. CI is green.
- **Mutation.** Reverting the repair brings back `N0003` on each AC-1 row.

## Stop

- The repair gives an unowned node an arbitrary owner instead of explaining
  why it had none.
- A new first refusal after this one. Report it; do not build past it.

Checks: 4 fired: the program is checked Ken source and runs. 9 fired: the
parameter's presence and the length it mentions were varied separately, and
only the shared length fails.
