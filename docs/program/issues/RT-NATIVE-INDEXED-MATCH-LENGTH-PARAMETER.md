---
id: RT-NATIVE-INDEXED-MATCH-LENGTH-PARAMETER
title: "native-build stops with an internal planner error (N0003, planned node has no function unit owner) on a vector match beside a parameter whose type mentions the vector's length. ken check and ken run accept it"
status: ready
owner: verify
size: S
tier: T1
gate: architect
depends_on: [LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE]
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
- **The cause is known** (Architect `evt_75vyj93bdkrak`, 2027-01-01). The planner
  gives each closure body a return point. Nothing leads there if the body only
  traps, as an arm that can't be reached does, so nothing owns that point.
- **`LANG-NATIVE-DEPENDENT-MOTIVE-ERASED-PREMISE` repairs the common part** in the
  erasure: an arm that only traps and gets values that can be copied freely becomes
  the trap. With its compiler, each against `ken run`
  (`/workspaces/ken/tmp/stw-frames1033/programs/`):

  | Form | Result |
  |---|---|
  | a second vector of that length, read or not (`f_vec`, `q_imp`) | builds, right |
  | `Fin` in its place (`f_fin`) | builds, right |
  | a function `Vec Int n → Int` in its place (`f_fun`) | N0001, "callee is not a closure" |
  | the match answers a function besides (`f_part`) | N0003, no function unit owner |
  | a computed argument, `z n w (rep (Suc n) 3)` | N0003, the same |

If a fixed input is false on the landed base, stop and report the mismatch.
`LANG-CONVOY-PLANNER-SIBLING-REFUSALS` changes which matches take the coupled
plan, so repeat the five builds once it lands.

## Deliverable

The last three rows. AC-0, to the Architect before code: the repair in the
planner for a closure body that never returns, and the cause of `f_fun`, which
nobody has looked at.

## Acceptance

- **AC-1.** `f_part` and the computed argument build natively and equal the
  interpreter with 0 to 3 operands.
- **AC-2.** `f_fun` builds and is right, or its cause is stated and it is refused
  with a text that names it.
- **AC-3.** `with_param` and the four controls are built once and are right. CI is
  green.
- **Mutation.** Reverting the repair brings back `N0003` on each AC-1 row.

## Stop

- The repair gives an unowned node an arbitrary owner.
- A new first refusal after this one. Report it; do not build past it.

Checks: 4 fired: the program is checked Ken source and runs. 9 fired: the
parameter's presence and the length it mentions were varied separately, and
only the shared length fails.
