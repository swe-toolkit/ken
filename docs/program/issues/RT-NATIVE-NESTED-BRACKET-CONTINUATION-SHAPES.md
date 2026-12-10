---
id: RT-NATIVE-NESTED-BRACKET-CONTINUATION-SHAPES
title: "Two continuation shapes of a bracket in nested bind position are refused natively though the interpreter runs them: a continuation that binds and then matches (N0003 PlannerInvariant, no runtime binding for index 1), and a further bracket inside the continuation (N0001 root Deferred settlement inside a pending-Vis frame). Lower both with exec = run"
status: merged
owner: runtime
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-BRACKET-NESTED-OUTCOME-MATCH]
blocks: []
github: null
origin: "Adversary report evt_5j5aadanxd2ba on e03658ac0 (G1, G2): both shapes are inside the NESTED Objective and absent from its Residuals. Steward-filed per steward.md section 6 (act through product work)."
---

# Nested-bracket continuations that bind, match, or open a bracket

## Objective

A bracket bound in nested position (the left operand of an enclosing
bind) native-builds and matches `ken run` when its continuation (G1)
runs a bind and then matches on a value, or (G2) itself binds a further
bracket, in tail or nested position.

## Fixed inputs (measured at `e03658ac0`)

- **G1.** The continuation
  `λo. host_bind (say "one") (λ_. match o { Err _ ↦ ...; Ok _ ↦ ... })`
  under a nested `withDirectory` is refused with N0003 "Var: no runtime
  binding for index 1", a `LoweringCause::PlannerInvariant` raised at
  `lowering/core.rs` 18011 (Var in value position). Matching a variable
  captured from outside the bracket fails the same way. With extra outer
  captures the index is still 1, so the inner lambda's environment holds
  only its own binder. Controls that build and match: the same
  continuation with the bracket as main's tail; `say (btag o)` in place
  of the match.
- **Fixed-input mismatch.** At `daaf063a1` a plain `read_bytes` in place
  of the bracket refuses with N0001 `PendingCallAdmission:
  UnsupportedRouteEdge` (`g1_ctl_read.ken`); out of scope, owned by
  RT-NATIVE-PENDING-CALL-ROUTE-EDGE (Architect `evt_3mcy7a6ac9bqg`,
  runtime-leader `evt_3jjc1zb8tq1kf`).
- **G2.** A `withDirectory` bound inside a nested bracket's continuation
  is refused with N0001 "a root Deferred bracket settlement cannot
  settle locally inside a pending-Vis frame"
  (`require_root_deferred_local_settlement`, `lowering/bracket_emission.rs`
  38-51). Control: both brackets with the outer one as main's tail
  builds and matches.
- **Repros.** The Adversary report gives both programs in full; they
  reuse the `passed` and `say` helpers of the NESTED rows in
  `crates/ken-cli/tests/rt_native_nested_outcome_order.rs`.
- **Not regressions.** The pre-NESTED tree refused both (G2 with the
  older "Vis without a pending-Vis member" message).

Treat anchors as perishable. If a fixed input is false on the landed base,
stop and report the mismatch; do not build around it.

## Scope

`crates/ken-runtime/src/cranelift_backend/` planning and lowering, and
new rows beside the NESTED rows in `crates/ken-cli/tests/`. No kernel,
surface, catalog or example change.

## Deliverable

Branch from main. **AC-0 (Architect):** rule the repair boundary for
each gap. For G1, say which plan builds the inner lambda's environment
without the captured binder. For G2, say whether the pending-Vis
refusal is lifted for a bracket owned by a nested continuation or that
bracket is planned as nested. Also say whether `examples/line_service`
or `examples/supervisor` reach either shape, which decides whether
LINUX-ABI-EXIT-SERVICE-SUPERVISOR depends on this node. Then implement
both under that ruling.

## Acceptance

- **A1.** The G1 and G2 programs, and the outer-capture variant of G1,
  each native-build and match `ken run` on stdout, stderr and exit code,
  as named rows.
- **A2.** Reverting the G1 repair alone reddens the G1 rows at the
  N0003 refusal. Reverting the G2 repair alone reddens the G2 rows at
  the N0001 refusal. Restore each byte-identically.
- **A3.** The NESTED rows in `rt_native_nested_outcome_order.rs` and the
  existing bracket rows that AC-0 names stay green at the exact tip, by
  test binary.

## Stop condition

A repair that needs the pending-Vis refusal removed for root brackets,
or a G1 repair that resolves the Var to a different binder than the
interpreter does. Hand back to the Architect.

Checks: 4 fired: the reported refusal sites were read at e03658ac0
(core.rs 18011 PlannerInvariant on env.get; bracket_emission.rs 38-51
root Deferred plus pending_vis_frame guard). 6 fired: the exit programs
are not claimed to reach either shape; AC-0 measures it.
