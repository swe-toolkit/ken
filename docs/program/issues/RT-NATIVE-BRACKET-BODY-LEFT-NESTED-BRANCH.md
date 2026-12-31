---
id: RT-NATIVE-BRACKET-BODY-LEFT-NESTED-BRANCH
title: "native-build refuses a loop whose bracket body branches in the inner of two left-nested binds (N0003, a claim runs without its return clause)"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET]
blocks: []
github: null
origin: "Adversary evt_76r5ak79pd90e on d7b9b0410; older than that landing. Reproduced by the Steward on d7b9b0410. L1b (operator 2026-11-27). Steward-framed 2026-12-23."
---

# A bracket body keeps its return clause under left-nested binds

## Objective

A checked loop whose bracket body is written with left-nested binds, and
branches in the innermost one, builds natively and equals the interpreter.

## Fixed inputs (measured on main `d7b9b0410`)

The programs are in `/workspaces/ken/tmp/bracket-loop-clause`.

- **The program** is `rw.ken`. Inside `withBuffer`, the body is
  `bind (bind (bind read branch) loop) last`. `ken run` exits 7.
- **The refusal:** `N0003`, "BracketReturnClause: a claim inside region 0's
  body runs without its return clause". It comes from
  `require_bracket_clause_on_stack`
  (`crates/ken-runtime/src/cranelift_backend/lowering/core.rs`).
- **The control** `right.ken` nests the last two binds to the right. It builds
  and exits 7.
- **Also builds, on the older compiler `ken-sw3`:** the branch inside one
  `host_pure` (`c-pure.ken`), no `last` step (`c-nolast.ken`), and no bracket
  (`c-nobracket.ken`).
- The check is right to refuse. `RT-NATIVE-BRACKET-RETURN-CLAUSE` (merged)
  requires every such claim to be lowered with the clause on the stack. Which
  step drops the clause is not known.

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch.

## Deliverable

AC-0, to the Architect before code: the step that drops the clause, and the
repair. If `RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET` already repaired it, add
the acceptance rows and close. Then the repair.

## Acceptance

- **AC-1.** `rw.ken` and a form whose read succeeds, so that the other arm is
  taken, build natively and equal the interpreter on zero, one and two
  arguments.
- **AC-2.** Each buffer is released once, before the bracket's caller goes on.
  A row shows the order. CI is green.
- **Mutation.** Removing the clause from the repaired step brings back the
  refusal on `rw.ken`.

## Stop

- The repair relaxes or bypasses `require_bracket_clause_on_stack`.
- The repair rewrites the source program's bind nesting before checking.

Checks: 4 fired: the shape is checked Ken source, and I built it. 9 fired:
`right.ken` runs the same steps in the same order.
