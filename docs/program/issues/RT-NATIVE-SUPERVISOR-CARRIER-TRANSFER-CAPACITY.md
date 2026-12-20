---
id: RT-NATIVE-SUPERVISOR-CARRIER-TRANSFER-CAPACITY
title: "supervisor's unit u2:99 exceeds the native function entity limit after the emission-root switch, at 1,199 carrier-transfer seams about 6.8k instructions apart. Measure which emission dominates, shrink it structurally under the Architect's arm ruling, then admit the static argument run word and reach close"
status: active
owner: runtime
size: L
tier: T1
gate: architect
depends_on: [RT-NATIVE-FIXED-WIDTH-CONVERSION-PRIMITIVES]
blocks: [RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE]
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
   23 = 23. Done at WIP `dfe7a7ac6` (AC-1b and both mutations red).
5. **Wall 3b, one ABI authority per emitted unit (units.rs:7754), ruled**
   (Architect `evt_316mna6t0xazs`, shape (a), on Research advisory
   `evt_14fw0ezh612yt`; done before arm C). Structural closure of the §1b
   predicate below, not a fourth site fix.
   - **Step 1.** Add
     `StaticTransitionPlan::effective_abi_header(owner, function)` (an
     instance is emission owner plus raw function, `evt_59f7a6rgymf7z` Q2)
     next to `closure_argument_root_of` in continuations.rs. The None arm
     returns the raw `AbiDescriptor` header (abi.rs:516) of the owner's
     function. The Some arm returns the header the planner already builds
     the CA-root worker run from, via `closure_argument_worker_provenance`
     (continuations.rs:7215), reused, not recomputed.
   - **Step 2.** Rename the descriptor field `header` to `raw_header`, typed
     `RawAbiHeader(AbiFrameHeader)` with no Deref and one accessor
     `raw()`, on `AbiDescriptor` and any descriptor whose header a
     CA-rooted unit can read. Each compile error is one census row:
     classify it (i) migrate to `effective_abi_header(owner)` or (ii) raw
     by design, with a one-line comment. Log (file:line, class, reason).
     Must migrate: OwnedContext `raw_parameters`/`raw_captures`
     (units.rs:7843-7925, keyed on the context's emission owner). The
     planner twin at continuations.rs:3512 is (ii) raw by design
     (`evt_59f7a6rgymf7z` Q1: no owner in its signature, :3504 refuses any
     non-raw seed, the remap is downstream). Regex census at `dfe7a7ac6`:
     68 lines in 14 files.
   - **Step 3.** The context-body template site (units.rs:8287) routes
     through `override_specialized_in_func` with
     `root = closure_argument_root_of(<context's emission owner>)`. Narrow
     D5a clause 1 to: "Descriptor, provenance and source-binding authority
     are RETAINED when the context's emission root is not a
     closure-argument specialization; under such a root the context's ABI
     is `effective_abi_header` and its template is the specialized
     worker's."
   - Retained: Wall 1; Wall 2 rule (ii) and
     `validate_run_argument_slot_law`; the Wall 3 accessor, override and
     five-site log; arm-C WIP `6831941e8`, unmeasured, beneath.
   - Measure first, per row: (site, owner, root, header source raw or
     instance, override applied).
   - Done at WIP `7e61c217f`: AC-1c passes on all three rows; M1 red; M2
     red on selected_pending. Two refusals follow past :7754 (inventory
     line 4).
   - **Step 4, measurement return, no repair** (`evt_59f7a6rgymf7z` Q3),
     per row from its own run: (a) selected_pending at the failing `vis`:
     each admitted witness's key, emission owner and matching responses
     (owner, disposition, relocated joins), and the instance key each
     caller holds (units.rs:6104, responses.rs:5277), naming any
     `DeferredResponseRow` field that identifies the producer's emission;
     (b) calls.rs:1879 on line_service and supervisor: fill site, emission
     owner and function, reference origin and symbol, the owner passed to
     `declare_in_func`, and every owner whose edges hold that reference;
     (c) the population: every `StaticTransitionPlan` accessor called from
     `lowering/` keyed on a `StaticOriginId` without an emission owner
     whose result carries an owner field, with file:line and one
     supervisor run's call count. No repair and no arm-C mutations until
     the Architect rules on it; the running arm-C AC-1a/AC-2a measurement
     may finish.
6. **Capacity repair: arm C, ruled** (Architect `evt_5rhk2hg7skec7` on
   D0 `evt_75dwkv3z5zm17`). Outline the per-call residual decode
   (`decode_recursive_residual` under `call_declared_context`, calls.rs:1402)
   by the `emit_outlined_carrier_transfer` mechanism: one helper per static
   (defining emission owner, bound `ContinuationContextId`,
   `residual.slot()`); stack-slot handoff, status 0 or -1 to the same
   refusal exit; AGG's gates, with any decline logged. The design is the
   ruling's. Grep whether `call_declared_context_at_seat` (:1493) reaches
   the decode, and route it through the same helper if it does. The
   close pass follows step 7.
7. **Structural closure: one per-instance plan view for lowering** (recut,
   Architect `evt_5gv5rwp6m516m`, after P6; Research `evt_7we53vgwzx2jg`).
   Entries 2 to 6 share one predicate: a plan table consulted during
   emission is keyed on raw source identity while the code emitted is one
   instance. Close the class rather than re-keying a seventh site.
   Start from the clean WIP `16ea01231`.
   - **AC-0 census (ring).** At `16ea01231`, list every planner table a
     lowering site in core.rs or its callees indexes by a raw identity
     (`StaticOriginId`, `RuntimeSymbol`, or a binder path with no instance
     part). For each, record the key, the instance field at the call site,
     and whether two instances can share a key. That list is the reach; do
     not stop at brackets. Also establish whether each region's
     `k_placement` maps one to one onto a Q3 holder before any holder is
     used as an instance key.
   - **Projection.** Before lowering emission owner P, build P's view from
     each censused table. For brackets: settlement origin to the region
     whose `k_placement` is P. The treatment of regions with
     `row.is_none()` is settled from the census, not assumed. The
     uniqueness refusal moves into the projection and fires only when two
     regions share both origin and placement.
   - **Closure.** The raw-keyed maps become private to the planning module,
     at a visibility no lowering site can reach, so a new raw lookup does
     not compile.
   - **Retain.** Every entry 1 to 5 fix and pin stays, with its regression
     tests unchanged. `BracketRegionKey`, the analysis pass and the
     line-225 sentinel do not change.
8. **Step 7b: owner roles get their own types** (Architect
   `evt_3fdxx73seqpc6`, after Research `evt_750k26vbexjg7`; Steward scope
   `evt_6bddqmehk2thy`, amend in place). Start from WIP `850568a04`. Step 7's
   per-instance view and items A, M-a, M-b and M-c (with AbortExit) do not
   change.
   - **Types.** `SourceBodyOwner`, `DefiningUnit` and `PhysicalOwner`, each
     with one constructor (`source_body_owner(origin)`, the renamed
     `body_raw_owner`; `DefiningUnit::stamp` in planning only;
     `AmbientBodyAuthority::bind_body`). Planner tables are keyed by their
     writer's role, and the `Lowering` fields and row accessors return their
     role's type, as the ruling lists.
   - **Item B.** `EffectAuthority::bind` takes a `DefiningUnit` and installs
     `source_body_owner(effect_origin)`. The base-owner root derivation, the
     debug cross-check and the M4 seam are deleted.
   - **C1.** At the candidate SHA, a grep of `crates/ken-runtime` finds the
     three constructors called only at their ruled sites, each reported by
     file:line, and no call from lowering to `DefiningUnit::stamp`.
   - **C2.** Passing `self.defining_unit` where effects.rs:579 reads
     `self.body_raw_owner` fails `scripts/ken-cargo check -p ken-runtime`
     with E0308 naming both types. Quote the error, then revert.
   - **AC-B.** PX8-F 637, line_service 1442 and supervisor 1091 run with no
     item-3 refusal, then continue to P7.
   - **M4'.** Installing `source_body_owner` of the enclosing body root
     brings the item-3 refusal back on all three fixtures.
   - **Stops.** AC-B still refuses on any fixture;
     `source_body_owner(effect_origin)` differs from the measured
     host_effect_seats writer (P8/P34/P26); an owner-typed field fits no
     role (report it, do not add a fourth role).
   - **AC-B nested scopes** (Architect `evt_2vcj9cka2fdff`, on stop
     `evt_7vmv0e8pdp288` at WIP `6ef14c10f`). `AmbientBodyAuthority::bind`
     takes a required `SourceBodyOwner` and `release` always restores it;
     each of the seven nested bind sites passes the root origin of the body
     it enters, as the ruling lists, never one derived at the reader. The
     eleven `body_raw_owner` readers do not change. Gates, in order: AC-B
     on all three fixtures; AC-B(a) names the bind site per fixture;
     M-seam (enclosing owner at the PX8-F site restores the
     aggregates.rs:2371 refusal, then revert); M-release (physical-only
     restore; a row that does not redden is reported as a GAP); M4' on
     line_service and supervisor. Then P7. Stops: a site has no
     planner-issued root origin; `check_body_raw_owner` disagrees at a
     checked site; a reader refuses; a new first refusal outside aggregate
     ownership.
   - **AC-B inline root entries** (Architect `evt_4v72cbmwtwww2`, on stop
     `evt_4tfrhn0yg53d` at WIP `4121e396d`). A body-only `SourceBodyEntry`
     (enter swaps only `body_raw_owner`; release restores it) wraps every
     inline entry into another body's retained root, starting with
     `lower_bracket_lexical_k` (core.rs:3970), `lower_construct_bracket_entry`
     (:18368) and `drive_response_at_source` (:6637, :6687). Each entry
     must match a planner fact naming that body: the `k_body_origin()`
     guard after `settle_bracket_at_source` (:7797, :18364); the existing
     `worker_body_origin` check at :6687; at :6637, enter only if a fact
     names the body. A test-only census records each occurrence whose
     `source_body_owner` differs from the installed owner. Gates: AC-B on
     all three fixtures; AC-B(b) zero census edges on all three (a further
     retained-root entry with a naming fact is pre-authorized and counted);
     M-K (drop the :3970 enter: P6 -> P4 at O1399 and the :2371 refusal);
     M-decl (flip the guard: "a settled bracket K is not its row's K
     body"); M-release (GAP allowed); M4'. Then P7. Stops: an edge reached
     through `child_occurrence` with no root entry; an edge through a root
     with no naming fact (including :6637); a reader refuses at zero
     edges; a new first refusal.
   - **AC-B instance role** (Architect `evt_2xsb513qyqftt`, on the P7 log
     `evt_hh7w76etsxj3` at WIP `d54aa593a`; a scope note, not a new node).
     `Lowering` carries `body_instance: Option<EffectiveInstance>`, installed
     only by `bind`/`bind_body` from `effective_instance(owner, unit)` and
     restored on release; the header and edge sites refuse when their
     instance disagrees with it. `constructs_capturing_worker` and
     `capturing_worker_of` take an `EffectiveInstance`, and the two splice
     readers (core.rs:14673, :14730) pass `body_instance`. A census
     classifies the 13 other `defining_unit` readers in lowering as raw-role
     or instance-role. Gates: AC-B' (line_service and supervisor past N0003
     at `value_at`; worker CA12/CA101 found); M-inst (raw key on the two
     readers brings N0003 back on both rows); plan-ownership parity; the
     pin at cat_rt_native_closure_argument_plan_ownership.rs:329. Stops:
     the lookup still returns `None`; a first refusal other than the pinned
     N0001 or success (advancing to 13); a nested `bind` instance
     disagreeing with a reader; another instance-role reader in the census.

9. **Step 7d: disposition from all consumers** (Architect
   `evt_3dq05q9v1gc97`, on the 15th stop and Research `evt_1f89aq2j9a6gj`;
   a recut in place, not a new node). Start from WIP `d9fde0cf2`. A body's
   disposition is decided from every consumer first; any consumer outside
   the defining function keeps it executable.
   - **D0 first, no code.** For bracket_rows, line_service and supervisor,
     measure each K body's disposition under the census below, then the
     first refusal or pass. If falling back to executable hits the
     permanent raw-closure refusal, stop and report it to the Steward.
   - **Census.** Replace the consumer reading inside
     `template_only_worker_bodies` (closure.rs:1676) with one census built
     only from planning facts that read no disposition: (i) static worker
     calls from selecting specializations; (ii) carried invocations;
     (iii) `Declaration` edges; (iv) capturing workers whose body is that
     body, with every emission that enters them (response and bracket
     rows whose K names the worker, and emissions that construct it).
   - **Rule.** A body is template-only only if every census entry is
     superseded by a generated context bound through the planner method
     the emission seam calls; otherwise it stays executable.
   - **Agreement check.** At planning, refuse with a named diagnostic any
     template-only body with a census consumer that has no context. The
     core.rs:7151 emission refusal stays as a backstop. The pin must
     redden on the planning check.
   - **Keep.** The 7b `response_k_entry` shape; the 7c contexts, the
     units.rs:7464 retarget and the carried-invocation binding; the D8b
     withdrawal; the AC-0 capacity guard and its seams.
   - **Not authorized.** Keying the disposition on the emitted unit rather
     than the body occurrence. The Architect considers it only if D0 shows
     defining the worker passes no raw closure child across a unit
     boundary.
   - **Stops.** D0 falls back into the raw-closure refusal on any row; the
     census needs a disposition read; a new first refusal after the
     agreement check (the 16th stop; Research re-triggers at the 18th).

10. **Step 7f: the source-body owner rides on the occurrence** (Architect
    `evt_1tdcf6mqp0cw1` on entry 20, Research `evt_3sr4z1v78nwyt`; a recut
    in place, not a new node). Start from WIP `4a77d4c52`.
    - **C first, independent of the recut.** At core.rs:9954, :13398 and
      :13552, `body_raw_owner` reads
      `source_body_owner(operands.body.continuation_origin)`, as the
      standalone definition does (units.rs:7512). Leave the
      `check_body_raw_owner` call unchanged. Report the four
      recursor_fusion tests by name.
    - **D0 (log-only; Runtime runs it, the Architect reads it).** Over the
      WP's rows, log every derivation where `source_body_owner(child
      origin)` differs from the inherited stamp, and every check where
      `body_raw_owner` differs from the stamp. Zero child mismatches lets
      the recut proceed.
    - **Recut B.** `SourceOccurrence` and `OwnedSourceOccurrence` gain
      `body_owner: SourceBodyOwner`. `retained_body_occurrence(origin)`
      (core.rs:15310) is the sole root constructor and stamps
      `source_body_owner(origin)`. `child_occurrence`,
      `case_body_occurrence` and `owned_case_body_occurrence` take the
      parent occurrence and inherit its stamp (about 46 derivation sites;
      the signature change makes the compiler list them, including the
      source machine's deferred work items).
      `source_aggregate_occurrence_in_body` (aggregates.rs:1549, :2371) and
      every `check_body_raw_owner` read the stamp. Delete
      `Lowering::body_raw_owner`, `SourceBodyEntry`, and the body_raw_owner
      installs in AmbientBodyAuthority and EffectAuthority. The emission-owner
      and defining-unit roles stay as step 7b typed them.
    - **D0 result (Architect `evt_3vt29wag8pf85`, D0 commit `2139ca205`,
      non-advancing).** All 831 child mismatches are parent
      LexicalClosure, position 0, and none is lowered (zero foreign
      stamps over 90,323 arrivals). The closure body edge is a structural
      boundary, not a reset point. B proceeds with two changes:
      - **B1.** The five closure-body seats that derive an occurrence only
        to read `.static_origin` call
        `self.static_transition_plan.child_static_origin(parent_origin, 0)?`
        (occurrences.rs:622) instead of `child_occurrence(.., 0, body)`. A
        seat that also passes the occurrence's `expr` to lowering is not
        one of the five: stop and name it.
      - **B2.** `child_occurrence`, `case_body_occurrence` and
        `owned_case_body_occurrence` refuse, after computing the child
        origin, when `source_body_owner(child_origin) != parent.body_owner`,
        with `planner_error("a positional child occurrence crosses a
        source-body owner")`.
      - **Hand-built `SourceOccurrence` sites** (the compiler lists them
        once `body_owner` is a required field): (a) a rebuild of the same
        occurrence carries the field through; (b) a child built by hand
        from `child_static_origin` routes through the derivations so B2
        applies; (c) a body root calls `retained_body_occurrence(origin)`.
        Test-only literals are not production sites. The handoff records
        each B1 seat (file:line) and each site's (a)/(b)/(c).
    - **Keep.** The step 7/7b role types, fix A until the recut subsumes
      it, C, and every AC row.
    - **Not authorized.** Naming the owner change at any further inline
      seat.
    - **Stops.** A recursor_fusion test still refuses at
      `check_body_raw_owner` after C (report the fixture,
      `source_body_owner(continuation_origin)` and `key.consumer_owner`);
      a B1 seat that passes `expr` to lowering; a construction site that
      fits none of (a), (b), (c).
    - **Acceptance added for B.** All population rows green with B2 active
      and zero derivation refusals. M-cross: revert B1 at one seat; that row's
      binary fails with "a positional child occurrence crosses a
      source-body owner" (name the row; no red row is a population GAP to
      report, not a pass). M-stamp: make `child_occurrence` stamp
      `source_body_owner(child_origin)` instead of inheriting; report the
      red rows (all green is an expected result, not a stop).
    - **Value-plane readers (Architect `evt_4xa9a8yspgrjg`, advancing,
      §1b 21).** A Source record's owner and `source_body_owner` are both
      `semantic.function_owner(origin)`, so no stamp source is independent:
      the owner check is removed at the value readers, not re-sourced.
      - **Change 1.** Add `source_aggregate_occurrence_of_value(origin,
        shape)` beside `source_aggregate_occurrence_in_body` (no owner
        check). Use it at lowering/aggregates.rs:1547-1550 (reconcile) and
        in the `None =>` arm at :2370-2373. No stamp on `Lowered` or
        `PendingTransferHelper`.
      - **Change 2.** `check_raw_owner_record`,
        `source_aggregate_occurrence_in_body`, `case_emission_status` and
        `host_effect_seat` take `body_raw_owner: SourceBodyOwner`, not an
        `Option`. Delete the `cfg!(test)` `Ok(())` arm and the `None` case
        of the continuations.rs:9787 unit test. Test aggregate lookups
        that passed `None` use `_of_value`; others pass
        `plan.source_body_owner(origin)?`.
      - **Each production caller the compiler lists:** (a) a source
        aggregate read off a held value uses `_of_value`; (b) an occurrence
        or eliminator frame in scope passes its `body_owner`; (c) neither:
        stop, report file:line and what it holds; never derive a stamp from
        the origin being read. The 8 `_in_body(Some(parent.body_owner), ..)`
        sites stay as they are.
      - **Acceptance.** All population rows green with zero refusals after
        Change 2 (the first run where the ken-runtime rows count). M-sibling: with
        `substitute_sibling_child_producer` active, the sibling-certificate
        control still refuses with "carries producer occurrence ... but the
        planner planned"; name the row. M-cross stands. Then QA.
      - **Population (corrected, Architect `evt_6ayvxekhrtjk`).** The
        "108" was an arithmetic error copied from the D0 report total. The
        population is the 75 rows that report itemizes over the nine D0
        binaries (ken-runtime 21: grafted_spine 17, recursor_fusion 4;
        ken-cli 49 over seven binaries; ken-elaborator PX10 5), plus the
        two CI rows the handoff names. The QA handoff also carries the
        M-stamp result and the per-site (a)/(b)/(c) table for every
        compiler-listed caller.

## Acceptance

- **AC-1.** u2:99 builds under the limit, and its instructions at the
  dominant origin are bounded independently of template node count. r19
  still runs natively. **Narrowed 2026-12-16** (7e D0 arm E2, Architect
  `evt_2jvpf0acxg0pw`; Steward `evt_1381jqhdqyzt7`): bracket_rows,
  line_service and supervisor reach their present first boundary, the
  bracket settlement (brackets.rs:478, bracket_emission.rs:152), as named
  residuals. `close`, native runs and parity for these rows move to
  `RT-NATIVE-BRACKET-SETTLEMENT-WORKER-ROUTE`, together with the carried
  close pass and native parity. This WP closes on steps 7b-7d plus item B
  (the C4 row's two-arm retarget, WIP `0b3c5e8c0`).
- **AC-1b (Wall 3).** selected_pending and line_service move past
  core.rs:14825.
- **AC-1c (Wall 3b).** selected_pending, line_service and supervisor pass
  units.rs:7754, and the step-2 census has zero unclassified readers.
- **AC-1d (step 7).** line_service and supervisor pass the settlement
  refusal, each placement lowering its own region. selected_pending keeps
  0 multi-id settlements and its sentinel output. Mutation: a projection
  that ignores placement and returns every region for the origin
  reproduces the multi-instance refusal on line_service, and region 4's
  continuation is lowered for no placement other than Specialization(2).
  The AC-0 census table is in the handoff, every row closed or projected.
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
  (if no sibling is CA-rooted, a measured GAP, not a pass). Wall 3b's: M1,
  `effective_abi_header` returns the raw header for a Some root, and
  selected_pending goes red at :7754 on the verbatim operand-count text
  (8 operands against 1 parameters plus 5 captures); M2 bypasses the
  continuations.rs:3512 twin and goes red on a row (met: selected_pending,
  `evt_59f7a6rgymf7z`).
- **AC-2a.** Helper keys are logged. Their count equals the distinct
  (owner, context, slot) identities, at most 11, and no two keys differ
  only by an SSA value. Measure it from a per-row, supervisor-only
  helper-key log; the mixed three-row log cannot.
- **Item-5 respin on `aa03eae78`** (four edits, Architect
  `evt_7d0tsczk05azx`). Its AC-1 to AC-3 stand as ruled there. **AC-4,
  amended 2026-12-17** (Architect `evt_5g9c3sbtxddf4`): M2 reddens at
  least one of the five rows through the Exact-mode terminal assertion.
  Each of the five item-5 rows wraps its unchanged compile call in
  `with_grafted_spine_validation_mutation(Exact, ..)`, asserts zero
  applications, and asserts that no terminal member is observed at more
  than one effect. Order: log (member, bodies) on the green candidate
  first, and stop to the Architect if any member shows two effects; then
  the five rows pass; then M2 (drop the effect filter on the
  `body_response_row()` arm only) reddens at least one row with "observed
  at more than one effect", naming each red row and its member/body pair,
  or it is a stop to the Architect; then M1 (restore the `aa03eae78`
  owner-presence block) reddens all five with the item-5 message. The AC-2
  handoff records as a GAP that the 75 `licensed=false` entries cover only
  in-process compiles, naming each AC-1 target with no log line.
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
- Wall 3b: a CA-rooted reader with no emission owner; a fourth ABI plane
  (for example a call site keyed on the callee's raw descriptor) that step
  2 cannot classify; any (ii) reason other than "not emitted under any
  owner"; a new N0002, or u2:99 not moving toward 2^23.
- Step 7: a censused table whose consumer has no instance at the call
  site; a projection collision (two regions sharing origin and
  placement); a lowering site that needs a raw-keyed map after closure.

Arm D (why source coordinate 2222/1 is emitted 1,211 times across 11
contexts) is a question, not scope: record it as a measured GAP at close.

## Hard-stop inventory

§1a count 19; next Research trigger at 21. Entry 21 (step-7f B value-plane
readers, Architect `evt_4xa9a8yspgrjg`) is advancing. The step-7f D0 return
(Architect `evt_3vt29wag8pf85`) is non-advancing, no §1b entry. Entry 20 (step-7 B/C at WIP
4a77d4c52, Architect `evt_1tdcf6mqp0cw1`, the held ruling resumed on
Research `evt_3sr4z1v78nwyt`) is within this count: it is not a new
stop. Count 18 (entry 18 at the PX8-F O1 build on candidate
878944dbc, Architect `evt_2r24qe3a50n0k`, advancing; Research advisory
`evt_675t9ggmtrqa5`; ruling `evt_42pp63ymp7m5x`: O1 stands, the
seed-relative law goes to RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY;
next Research trigger at 21). Count 17 (entry 17 at the PX8-F can_exit
refusal, Architect `evt_4m1w2vgkvh4qh`, advancing; M-x measured before the
entry-kind ruling `evt_crkg9y08a4g0`). Count 16 was unchanged by the
non-advancing 7e D0 return (arm E2, E3 not fired, Architect
`evt_2jvpf0acxg0pw`; the route split out).
Count 16 (entry 16 at step-7d WIP 98dc46f44, Architect
`evt_7wj1gq3jm7v0n`, advancing; both bracket boundaries are one entry; 7d
kept as built; 7e worker route waits on a log-only D0, and the Steward
placed it in `evt_1381jqhdqyzt7`: E1 stays here as 7e, any other arm
narrows AC-1 for the three rows and splits the route out; next Research
trigger at 18). Count 15 (entry 15 at step-7c WIP d9fde0cf2, Architect
`evt_6yracnpbet98c`, advancing; P10 returned arm (N) on all three rows;
Research called, Architect ruling held; entries 13-15 share one predicate,
so the recut is one disposition-versus-consumer agreement check). Count 14 (entry 14 at step-7b WIP d9fde0cf2, Architect
`evt_3h01gwsr6aakp`, advancing; P9 log-only runs; the 15th advancing
stop holds for Research before a ruling). Count 13 (entry 13 at WIP
100db66e8, Architect `evt_1ddb6p5b09kyx`; fixed by the response_k_entry
ruling `evt_182n74qc05pzk`). Count 12 (entry 12 at step-7b WIP d54aa593a, Architect
`evt_1ykm8e396bb93`, advancing under the `evt_3b2xv38rzjz1w` item 4
pre-commit; ruling held for Research; P7 log-only measurement runs; next
Research trigger at 15). Count 11 (entry 11 at step-7b WIP 4121e396d,
Architect `evt_4v72cbmwtwww2`). Count 10 (entry 10 at step-7b WIP
6ef14c10f, Architect `evt_2vcj9cka2fdff`). Count 9
(entry 9 at step-7 WIP 850568a04, Architect `evt_73mfbbk8x0p28`; answered
by step 7b, `evt_3fdxx73seqpc6`). Count 8 (entries 7 and 8 at step-7 WIP 6dfd15765, Architect
`evt_3bk86vbbxn4vw`). Count 6 (entry 6 at 16ea01231; second Research
trigger). Architect
`evt_4e3v7jnm8b0zc`; Research advisory `evt_14fw0ezh612yt`; ruled
`evt_316mna6t0xazs`, amend in place as Wall 3b, no recut; entry 4
`evt_59f7a6rgymf7z`; entry 5 `evt_570vg9fnkbq4k`; entry 6
`evt_18et697vk0k0r`; P6 classified it in the class (`evt_5gv5rwp6m516m`,
non-advancing), so §1b-ii applies and step 7 closes the class; next
Research trigger at 9. §1b:
entries 2 and 3 share the predicate "the ABI of a unit emitted under a
closure-argument specialization is read from the raw owner's authority, not
from its emission root"; Wall 3b is its answer. Entry 4 is the same
predicate with "ABI" removed: non-ABI members of the class, ruled only
after the step-4 population measurement. Entry 1 is independent.

1. Wall 2 field identity: run-word identity included slot, a per-argument
   attribute (slot = argument.position), so words of one run collided;
   keyed on a derived attribute treated as identity.
2. lowering's worker template/call override keyed on the function's
   AbiUnitDefinition, not the unit's emission-owner root, so a CA-rooted
   continuation unit checked W's captures against the raw descriptor;
   keyed on definition kind read as CA identity.
3. generated execution contexts took raw_parameters/raw_captures from the raw
   owner's ABI descriptor (units.rs:7843-7925, OwnedContext; planner twin
   continuations.rs:3512 reads descriptor.header the same way) while the
   planner gave the context a CA-root worker run (8=1+7, 24=1+23, 37=1+36);
   keyed on the raw owner's descriptor read as the context's ABI.
4. after Wall 3b, two plan lookups consulted while emitting under a CA root
   are keyed on raw source identity: selected_pending_response_at_vis(vis)
   (one Vis body under two CA specializations; each witness carries its
   emission owner, the query drops it) and function_local.declaration_calls
   at calls.rs:1879 (keyed on the reference origin; edges declared from the
   raw owner); keyed on raw source origin read as instance identity.
5. after the instance resolver, a declaration call lowered in a context
   body emitted as instance W: the planned static closure argument (from
   `call_closure_argument_specialization(reference)`, derived from the
   instance's declared edge, so its callee is a
   ClosureArgumentSpecialization unit) does not match the lowered closure
   binding at calls.rs:1744; keyed on pending Q4, which tells whether the
   binding is a raw-identity closure or a capturing-worker closure.
6. after the entry-5 static-formal rebuild, lowering a context body emitted as
   instance W reaches BracketSettlementView::settlement_at(origin, placement)
   (brackets.rs:386-401), which looks up by_settlement: BTreeMap<StaticOriginId,
   Vec<BracketSettlementId>> and refuses when more than one region shares the
   origin, BEFORE consulting the placement argument the regions carry as
   k_placement; keyed on the raw settlement origin, membership in the raw-vs-
   instance class pending probe P6 (two instances of one source bracket, or two
   distinct source brackets).
7. EffectAuthority::bind (core.rs:6906) got the inside-body raw-owner
   authority set/restore: a fifth bind site outside the five ruled
   candidates; keyed on which bind site installed the authority.
8. Specialized validation seed source moved from row.producer_call_origin
   (lowered in Sp(k)) to the owner's selected-caller construct origin; keyed
   on which emitted call enters the dispatching Function.
9. step-7 item B: `EffectAuthority::bind` (core.rs:6906, the Some arm
   reached from bracket_emission.rs:131) derived the authority from
   body_raw_owner(base_owner's continuation root). That resolves to the
   base's specialization consumer (P6/P30/P25), while the effect and its
   host_effect_seats record belong to effect_source_owner (P8/P34/P26), and
   the physical body is a third owner (Sp(2)/Sp(25)/Sp(99)). Keyed on the
   continuation base's consumer, read as the effect's defining unit.
10. nested non-physical ambient scopes lowered a foreign body under the
    enclosing body's SourceBodyOwner — keyed on the physical-body flag
    (only bind_body and EffectAuthority installed body_raw_owner)
11. The bracket lexical K root is entered inline (core.rs:3970, via
    ProducerTrampolineWork::LexicalK) and installs no source-body owner.
    Keyed on: inline entry into another body's retained root.
12. The static-capture splice looks up the capturing worker by the raw
    defining unit (P40/P37). The StaticWorker binding, the ABI header and
    the call edges of the same body were built from the effective instance
    (CA13/CA102). Keyed on instance identity.
13. The handler-owned response consumer (core.rs:6960,
    StaticResponseDeferred) accepts K only as
    Specialized(Lowered::Closure { worker: None, .. }); once the
    instance-keyed splice runs, a K that captures a static closure argument
    lowers with worker: Some(..) (core.rs:19228 returns the splice's
    worker). Keyed on worker presence, that is, whether the K's capture run
    was spliced.
14. response K Worker entry realized through capturing_worker_calls, the
    table of EXECUTABLE non-Declaration capturing workers only; K's worker
    absent on all three rows — keyed on the worker's executability (worker
    body disposition), unmeasured.
15. response-K consumer in a CA/specialization emission has no
    generated-context call entry for a template-only body (`units.rs:7464`
    retarget runs only in the defining function), keyed on the
    generated-context entry's presence in the consuming emission.
16. Bracket settlement planning assumes K's body, and the body containing
    S, are lowered only at the K call's emission placement, through the
    generated context. It places one region per row at
    k_emission_placement (brackets.rs:314), builds K-transfer claims only
    for a template-only K body (brackets.rs:330), and has no Worker entry
    at the settlement (bracket_emission.rs:152). Keyed on the
    template-only disposition, which the 7d census no longer grants:
    bracket_rows enters K as a worker; line_service and supervisor lower S
    inside W's function (P10/P81/P169), where no region is placed.
17. Seed law requires no exit, but a value-returning P3 entry returns by
    design; keyed on the owner's entry kind (tail versus transport), which
    GraftedSpineCall does not record.
18. Nested activation's terminal charged to the outer seed: keyed on
    terminal-node membership in one global absorbing set, not on the seed's
    member or activation.
19. item-5 terminal-member selection refuses a response-owner body lowering a
    second specialized effect whose rows belong to other owners — keyed on
    owner presence rather than on the effect the owner's row is keyed at
20. B: the handler-owned drive (owner 3) lowers owner 4's eliminator case bodies through drive_response_at_source -> lower_host_carried_recursor with body_raw_owner still owner 3; no planner-named entry covers the descent. C: three fusion-local seats (core.rs:9954, 13398, 13552) root the entered body's owner at worker_body_origin while the standalone definition (units.rs:7512) roots it at continuation_origin. Keyed on which seat entered the foreign body, and which root that seat chose.
21. B: the aggregate preflight's reconcile and aggregate_carrier_authority's no-producer arm compared a record's owner with the installed body owner; with that owner removed, no occurrence is in scope. Keyed on the emitting Function's ambient owner, read at a value with no occurrence.

Predicate note (Architect `evt_3bk86vbbxn4vw`): entries 6, 7 and 8 all read
a fact keyed where the source was written, at a site chosen by where the
code was emitted. Entry 9 is in that class. Its predicate
(`evt_73mfbbk8x0p28`): owner identities with different roles share one type,
so a reader can consult a fact by the wrong role and still compile. Step 7b
closes it.
Entry 10 is in entry 9's class: two SourceBodyOwner roles are live at
once, the emitting root and the entered body. Step 7b typed the roles but
left one binder switching emission authority without body provenance; the
required-argument bind closes it (`evt_2vcj9cka2fdff`).
Entries 10 and 11 are one defect (`evt_4v72cbmwtwww2`): an inline entry
into another source body's retained root does not install that body's
owner. The census-measured `SourceBodyEntry` closes the class.
Entry 21 shares that predicate (`evt_4xa9a8yspgrjg`): it is the last set
of ambient readers, closed by deleting the comparison; B is the structural
fix, no recut.
Entries 10, 11 and 20 share one predicate (`evt_1tdcf6mqp0cw1`): the
source-body owner is an ambient moved by hand at enumerated inline-entry
seats, so `SourceBodyEntry` could not close the class. Step 7f writes the
owner once, where the occurrence is created, and derivation inherits it.
Entry 12 shares the predicate of entries 7 to 11 (`evt_2xsb513qyqftt`): 7b
typed three roles but left the emitted instance uncarried, so an
instance-role reader falls back to the raw defining unit. Carrying the
instance and typing its queries closes it.
Entry 13 (`evt_1ddb6p5b09kyx`): its predicate question is due at entry 15.
Provisionally a consumer that assumes "closure code = its own body's unit",
a different kind from 7 to 12. P8 (the K variant and worker at :6960, plus
a census of every `Lowered::Closure` consumer) decides it before the fix
is ruled.
Entries 17 and 18 and the O3 abort carry share one predicate (Architect
`evt_2r24qe3a50n0k`): a per-seed verdict read off one member-blind,
kind-blind reachability summary, while the property judged belongs to the
seed's activation. O1 (the recorded entry kind) closes 17 here. The
structural closure is RT-NATIVE-GRAFTED-SPINE-SEED-RELATIVE-REACHABILITY.

GAP at close: PX8-F owner 1 (member 1634) refuses under the global
absorbing summary, because the nested Response(0) L378 terminal is charged
to its seed. No row asserts owner 1 and no build refuses on it (query()
has one test-support caller). Its closure is the instrument node.

Predecessor EMISSION-ROOT closed at 1; its line 1 is this WP's wall.
VALUE-POSITION-BUILD closed at 3.

Checks: 2 fired: the capacity guard has 10 call sites, and this refusal
fires at the carrier-transfer seam. The outlining gate's five `Ok(None)`
returns are named. 8 fired: "Wall 1 causes it" and "Wall 1 exposes it"
give the same N0002, so D0-3 separates them. AC-1 requires execution and
parity, not only the absence of a refusal.
