---
id: RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY
title: "supervisor's unit u2:99 exceeds the native function entity limit after the emission-root switch, at 1,199 carrier-transfer seams about 6.8k instructions apart. Measure which emission dominates, shrink it structurally under the Architect's arm ruling, then admit the static argument run word and reach close"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect classification evt_7xbcfwymjcykg of the CARRIED-CONTEXT-EMISSION-ROOT stop at WIP 326548177 (runtime-leader evt_4cz4zpted5jyx), thr_2j3a5vsbth6sy. Steward-framed 2026-12-15. Supersedes EMISSION-ROOT, whose Wall 1 and VALUE-POSITION-BUILD Changes 1-5 ride on this branch."
---

# Shrink supervisor u2:99 under the native entity limit

## Objective

supervisor and line_service pass `close` and run natively. EMISSION-ROOT's
Wall 1 and VALUE-POSITION-BUILD's Changes 1-5 land with this WP.

## Settled inputs (WIP `326548177`)

- **Base.** Stack on EMISSION-ROOT WIP `326548177` (tree `93fd86366`,
  parent `9ec8da6e9`). It holds Wall 1 as ruled. Rebase onto the
  FIXED-WIDTH respin when that respin is routed.
- **The wall.** supervisor refuses N0002 at `u2:99`: 8,389,717 entities
  against `NATIVE_FUNCTION_ENTITY_LIMIT = 1 << 23` (lowering/mod.rs:8261,
  guard :8276). The limit stays. Register allocation binds lower still
  (`VReg::MAX`), so u2:99 must shrink by a large factor.
- **Prior shape.** `RT-NATIVE-AGGREGATE-DATA-NOT-CODE` outlines only
  templates with a run-time selection (aggregates.rs:7496-7498). Four
  more `Ok(None)` gates follow: no caller, `func.name` differs from
  `caller.function`, no `services_pointer`, and owner or unit `None`.
  Everything else transfers inline through `emit_inline_carrier_transfer`
  (:1910).
- **Wall 2 (units.rs:80), already ruled.** Architect AC-0
  `evt_3bdcx5aeenje2`: `AdmittedCaptureField`, `admitted_fields_collide`,
  the three signature changes, its operand-provenance D0, AC-1, and the
  m-arm, u-coord, u-slot, u-perm and u-mixed rows. line_service reaches
  units.rs:80 at the base, so Wall 2 does not wait on the capacity repair.
- **Carried.** The calls.rs:865 and core.rs:17503 AC-2 caller mutations
  (measured unreached), AC-2b/c/d, the close pass (supervisor 9 keys,
  line_service 22), native parity, and the five old-N0001 re-pins.

## Order of work

1. **D0 (probe only, no committed change),** using
   `KEN_TEST_NATIVE_FUNCTION_ENTITY_CHECK_LOG` plus probe lines:
   - D0-1: u2:99's `defining_emission_owner`, `defining_unit`, source
     definition and body origin, and how many of the 1,211 calls.rs:1185
     readings it contains.
   - D0-2: for every `emit_carrier_transfer` in u2:99, record its origin,
     `Lowered` variant, node count and instructions. Record outlined or
     inline, and for inline, which gate returned `None`. Also record
     instructions per `call_declared_context`. Report a histogram by
     origin.
   - D0-3: at `9ec8da6e9`, u2:99's instruction count when closure.rs:1870
     fired, and which reading fired it.
2. **Wall 2,** while the Architect rules on D0: its operand D0, then
   Changes A-C, then its rows.
3. **AC-0 (Architect),** on the D0 histogram. Arm A: extend AGG outlining
   to selection-free templates above a node threshold. Arm B: key the
   failing gate on emission identity, after sweeping all six conditions
   and the 7 `begin_transfer_helpers` sites. Arm C: rule on the per-call
   context sequence.
4. **Wall 3, CA-rooted worker ABI (core.rs:14825), ruled** (Architect
   `evt_1nggwfd703v4n` on WIP `7dc88873e`; done before arm C). The
   expanded ABI is correct; lowering's descriptor is wrong. Add
   `StaticTransitionPlan::closure_argument_root_of(owner)` over
   `closure_argument_emission_root`, so planner and lowering share one
   resolver. `override_specialized_in_func` takes
   `root: Option<ClosureArgumentSpecializationId>` in place of the
   definition. The ordinary-unit site (units.rs:12076) computes the root
   for `ClosureArgumentSpecialization` and `ContinuationSpecialization`
   units; the :12079 edge check keeps its definition-kind guard. Route the
   four sibling seeding sites (units.rs:6079, :7297, :8015, :8828) through
   the override using the CA root of their emission owner, or `None` with
   the reason in the commit message. Classify the eight lowering readers
   of `AbiUnitDefinition::ClosureArgumentSpecialization` (calls.rs:1643,
   :1901; units.rs:1914, :2038, :2097, :11828, :12079, :12322) as
   definition-kind fact or CA identity, repairing only one that reaches a
   measured row. First measure, at all five sites on the three
   plan-ownership rows, `(site, emission owner, resolved root, override
   applied)`; expected: u0:53 and u0:134 applied, check 5 sees 7 = 7 and
   23 = 23.
5. **Capacity repair: arm C, ruled** (Architect `evt_5rhk2hg7skec7` on
   D0 `evt_75dwkv3z5zm17`). Outline the per-call residual decode
   (`decode_recursive_residual` under `call_declared_context`, calls.rs:1402)
   by the `emit_outlined_carrier_transfer` mechanism: one helper per static
   (defining emission owner, bound `ContinuationContextId`,
   `residual.slot()`); stack-slot handoff, status 0 or -1 to the same
   refusal exit; AGG's gates, with any decline logged. The design is the
   ruling's. Grep whether `call_declared_context_at_seat` (:1493) reaches
   the decode, and route it through the same helper if it does. Then the
   close pass.

## Acceptance

- **AC-1.** u2:99 builds under the limit, and its instructions at the
  dominant origin are bounded independently of template node count.
  supervisor and line_service pass `close` and run natively, with output
  equal to the interpreter's. r19 still runs natively.
- **AC-1b (Wall 3).** selected_pending and line_service move past
  core.rs:14825.
- **AC-1a (arm C).** u2:99's measured instruction count is recorded below
  the limit; the Architect predicts about 0.3M.
- **AC-2.** Each mutation goes red on a named row, then green on restore:
  the helper skips the variant assert (a mis-tagged carrier must still
  refuse); the call site ignores the helper status; the key drops the
  slot. Plus Wall 2's rows as corrected in `evt_6tb401ywdjc5r`: u-coord,
  u-perm, u-mixed, u-slot-shared, u-slot-split and the positive u-run, with
  its three named mutations. Wall 3's mutations: `closure_argument_root_of`
  returns `None` for `Specialization` owners, and selected_pending goes red
  on the verbatim "declares 5 captures but 7" text; dropping the override
  at a sibling site the measurement shows CA-rooted goes red on that row
  (if no sibling is CA-rooted, a measured GAP, not a pass).
- **AC-2a.** Helper keys are logged. Their count equals the distinct
  (owner, context, slot) identities, at most 11, and no two keys differ
  only by an SSA value.
- **Carried items,** owned here once `close` is reached.
- **AC-3.** Every new test file has its `scripts/ci-read-sets.tsv` row,
  and CI is green.

## Stop conditions

- D0 lands in arm D: u2:99 really holds ~1,200 distinct call sites from
  source recursion unrolled over fixed data. That is a duplication-budget
  scope question for the Steward.
- D0-3 shows Wall 1 causes the growth rather than exposing it.
- Any Wall 2 stop from `evt_3bdcx5aeenje2`.
- Another wall before `close`, including a second N0002 in supervisor.
- Arm C: a gate declines on the supervisor path; the stack-slot handoff
  cannot carry `Carried` words; u2:99 is still above 2^22 after outlining.
- Wall 3: a CA-rooted body is reached at a site with no emission owner;
  after the override, check 4 (parameter count) or check 6 (slots and
  offsets) disagrees; a ninth reader.

Arm D (why source coordinate 2222/1 is emitted 1,211 times across 11
contexts) is a question, not scope: record it as a measured GAP at close.

## Hard-stop inventory

§1a count 2 (Architect `evt_1nggwfd703v4n`; continue under the Wall 3
ruling, no recut; Research fires at 3).

1. Wall 2 field identity: run-word identity included slot, a per-argument
   attribute (slot = argument.position), so words of one run collided;
   keyed on a derived attribute treated as identity.
2. lowering's worker template/call override keyed on the function's
   AbiUnitDefinition, not the unit's emission-owner root, so a CA-rooted
   continuation unit checked W's captures against the raw descriptor;
   keyed on definition kind read as CA identity.

Predecessor EMISSION-ROOT closed at 1; its line 1 is this WP's wall.
VALUE-POSITION-BUILD closed at 3.

Checks: 2 fired: the capacity guard has 10 call sites, and this refusal
fires at the carrier-transfer seam. The outlining gate's five `Ok(None)`
returns are named. 8 fired: "Wall 1 causes it" and "Wall 1 exposes it"
give the same N0002, so D0-3 separates them. AC-1 requires execution and
parity, not only the absence of a refusal.
