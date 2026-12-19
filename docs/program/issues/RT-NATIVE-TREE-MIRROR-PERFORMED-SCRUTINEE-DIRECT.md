---
id: RT-NATIVE-TREE-MIRROR-PERFORMED-SCRUTINEE-DIRECT
title: "tree_mirror's native build refuses E0079 performed_call_scrutinee_not_direct at execute_actions, a self-recursive host_bind whose recursive call sits in one arm of a match on the bound result. Lower it direct-style or rule the refusal lawful"
status: active
owner: verify
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-RECURSIVE-INVOCATION-TEMPLATE-BINDING]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Measured next first refusal of the tree_mirror sentinel after TEMPLATE-BINDING (Verify QA evt_364afbhnhsg71, Architect evt_4g3xxjj0yvpsp). L1b verify, operator 2026-11-27 and 2026-12-13. Steward-framed, 2026-12-15."
---

# tree_mirror: a performed scrutinee under execute_actions

## Objective

tree_mirror's native build gets past `execute_actions`, or the Architect
rules the refusal lawful and names the repair that does.

## Settled inputs (TEMPLATE-BINDING tip `672308ee6`)

- **The error.** The sentinel
  `tree_mirror_native_refuses_performed_call_scrutinee_not_direct`
  (cat_linux_abi_exit_tree_mirror.rs:195) pins `ExpressionLowering {
  lane: "performed_call_scrutinee_not_direct" }` on
  `native-program::execute_actions`, raised by
  `refuse_performed_call_scrutinees` (erasure.rs:1131).
- **The source.** `execute_actions` (tree_mirror.ken:1236) is
  `host_bind (perform_action …) (λperformed. match performed { Err ↦
  host_pure …; Ok _ ↦ execute_actions cap job remaining })`. Its caller
  `actions_then_cleanup` (:1325) binds it as a host_bind scrutinee.
- **A neighbouring durable refusal.** px10 V-MATCH2 and V-MATCH-MIXED
  (px10_recursive_performed_call_scrutinee.rs:44) pin a recursive
  performed call in a match result as a fail-closed refusal. Whether
  execute_actions is that shape is the AC-0 question, not a premise.
- **Base.** Stack on TEMPLATE-BINDING `672308ee6` (routed), which
  retargeted the same sentinel.

## Acceptance

- **AC-0 (Architect).** Trace the refused scrutinee (D0) and name it.
  Rule whether it is a missed direct-style case or the V-MATCH durable
  refusal. Name the repair layer and a minimal repro.
- **AC-1.** A repro CLI row whose native exit status and stdout equal
  `ken run`. The sentinel retargets to the next measured first refusal,
  or, if tree_mirror builds, is replaced by one native-versus-interpreter
  row over the fresh-tree fixture. V-MATCH2 and V-MATCH-MIXED still
  refuse unless AC-0 rules them in scope.
- **AC-2.** Reverting the repair returns the repro row to
  `performed_call_scrutinee_not_direct`; restoring turns it green.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.d/<test-stem>.tsv` row;
  the named suites pass; CI is green.

## Stop conditions

- The repair needs a kernel, surface or TCB change.
- The next error falls in VALUE-POSITION-BUILD's area (closure-argument
  run words, supervisor or line_service), now
  RT-NATIVE-CLOSURE-ARGUMENT-CARRIED-CONTEXT-EMISSION-ROOT.

## Hard-stop inventory

§1a count 2 (Architect evt_74qnjf2dxtm4a; r1 withdrawal evt_7fb9y76fd5ws6,
Architect evt_w18yhvddt1sn).

1. rule two consulted only on the body route; the host route falls
   through to the data-route ComputationalMatch. Keyed on which lowering
   route reaches the bind, a property invisible in source.
2. rule-two admission mismatched to its lowerer: a refusal one lowerer
   needs was applied to both, and a bracket check read only the
   scrutinee head. Keyed on lowering route and head position.

Checks: 4 fired: the sentinel, the refusal site and both source shapes
were read at 672308ee6. 6 fired: the V-MATCH population is pinned at
px10:44; this frame claims no membership for execute_actions and leaves
it to AC-0.
