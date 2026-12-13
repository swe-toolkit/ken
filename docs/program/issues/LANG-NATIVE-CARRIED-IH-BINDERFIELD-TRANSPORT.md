---
id: LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT
title: "Carried-loop IH transport, recut R2-prime: with one planner route authority per carried key, lower carried non-tail resumption inside the host function with defunctionalized heap continuations, retiring the separate carried-recursor unit, so consumers at keys 1704 and 791 resolve to host-issued rows"
status: merged
owner: language
size: L
tier: T1
gate: architect
depends_on: [LANG-NATIVE-NONTAIL-IH-RETURNING-CALL, LANG-NATIVE-CARRIED-SCRUTINEE-PENDING-EXEC-EQ-RUN]
blocks: [LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC]
github: null
origin: "Architect ruling evt_4e8h4fqhhetgv on the NONTAIL AC-5 transport stop, split by evt_18r0xfexzb9b6. Slice A and A-prime withdrawn (evt_11t613h4c7gq9); owner-kind representation retired by the lookup D0 ruling evt_6jqfef5fd0zt2; R2 chosen by the enabler D0 ruling evt_7twtmf7pprdwz (D0 table evt_71fmvsdhmcm20, summary evt_57mdwz7cs8zze). AC-0 approved with binding amendment evt_54mdhggxff3e5 (items 1-2, G3 site column); eligibility retirement and G2b evt_3fttgg17c95sf; constructor storage withdrawn for an activation control stack evt_2wth8tnym22yr (Steward-authorized scope change); services-record handle and capacity fault evt_76jwhjvssehmj; G2b corrected and A/D witness rule evt_6e0j1b43mvtpd; G3 stop evt_6tqtc7fqwfasy (px_live, key 1216 over reader 1022) held for research, inventory entries 1-3 and predicate evt_1m9kfe86qsyy9; research advisory evt_7ztdth4m35623; recut R2-prime evt_5bq4s5fgwgafk, widened by evt_78w2c3vypmgqd, restated evt_2awxhzz81qq94. Steward-filed per COORDINATION section 2."
---

# Carried-loop IH transport, recut R2-prime: in-host lowering under one route authority

## Objective

A carried recursor stops being a separate unit. Carried non-tail
resumption lowers inside the host function (S12 for key 1704, S13 for
key 791 on px10 argv_pipe), so every owner-keyed lookup in the carried
body resolves to rows the host already issues. No owner kind, issuance
path or discovery seed is added. One native-runtime primitive is added:
an activation-scoped control stack (Deliverable 3). R2-prime
(`evt_2awxhzz81qq94`): the planner fixes each carried key's route once,
and a key whose nested facts cannot be issued for the carried route
stays inline with a named reason (Deliverable 6).

**Start from WIP `ae2a67766`** (tree a15592a0, base bb1ba71cf), which
completes Deliverables 1-4 and the retirement as R2 framed them. Keep
it and `/workspaces/ken/tmp/fi-r2.1027/` unchanged; R2-prime commits
on top.

## Settled inputs (anchors at `bb1ba71cf`, perishable)

- **Why not a new unit.** Of the 12 non-emission families, 8 resolve by
  the current owner and none by seat only (`evt_6jqfef5fd0zt2`). Every
  family's row source is edge-seeded, wholly (8) or in part (4)
  (`evt_7twtmf7pprdwz`). A separate unit would need 12 new issuance
  paths or 12 new discovery seeds. Both are ruled out.
- **What survives from NONTAIL and AGG.** The route decision (the
  `returns` computation at `core.rs:16667-16668` and the comparison at
  `:16885-16886`), the
  pending-eliminator sets, AGG's generated-entry access shape, and the
  791 and 1704 targets.
- **What is retired.** The recursor unit's function definition, the
  `carried_recursor_calls` target, the direct call in
  `call_carried_recursor` (`core.rs:16746`) and
  `delegated_carried_recursors` (consumer `joins.rs:2726`). The A-prime
  owner kind `CarriedRecursor(k)` and the C6a re-destined access copies
  are not built.
- **Also retired: the eligibility gate** (`evt_3fttgg17c95sf`). Its one
  reason, `OwnerKeyedFactNotIssuedForUnit`, assumes a separate unit, so
  it is vacuous under R2. Delete: the eligibility pass and unit-id
  issuance in `install_carried_recursors` (`carried_recursor.rs:37-49`);
  `carried_recursor_ineligibility` (`:63`), `CarriedRecursorIneligibility`
  (`:23`), `carried_recursor_is_ineligible` (`:88`); the field
  `ineligible_carried_recursors` (`static_transition.rs:587`), its
  initialiser (`construction.rs:280`) and destructure arm
  (`owner_keyed.rs:87`); `assert_carried_recursor_body_eligible`
  (`core.rs:16722`); `owner_keyed_facts_at` (`owner_keyed.rs:47`) and
  `closure_argument_owner_facts_at` (`closure_arguments.rs:1047`); the
  `owner_keyed/observe.rs` submodule. A surviving test consumer of
  `with_carried_owner_observations` is a residual, not a stop;
  `with_carried_bracket_owner_observations` stays. These are readers,
  not row sources or issuers, so deleting them is within G2.
- **Why the gate's job comes back in another form.** The retirement
  premise checked the gate's stated reason and not everything that
  depends on the route it pinned. At `ae2a67766` three base-running
  consumers fail because a fact nested in a carried body was issued for
  the inline route: 1022's residual slot under 1216 (px_live, exit 1 at
  `residual.rs:199`), a bracket return clause (region_capacity,
  `BracketReturnClause`, claim 1730), and four fs_descriptor rows
  (`UnclassifiedRuntimeTrap -1`, unlocated). Deliverable 6 keys the
  inline decision on whether the nested fact can be issued, not on
  `OwnerKeyedFactNotIssuedForUnit`.

## Deliverable

1. **Replace the recursor call at each site** (amended
   `evt_54mdhggxff3e5`).
   - **A `:16696` and D `:16888`: push, then jump.** Both sit inside
     `if let Some(active)`, so `header = active.header` exists. Push a
     record (resume-point tag, live words) with `cstack_push`, then
     jump to `active.header` with E's padded form (`core.rs:16883-16897`:
     `[scrutinee.word, route_control]` padded with `iconst 0` to
     `header_width`), not B's two-word form.
   - **C `:16714` and F `:16900`: no push.** They run only after the
     active lookup misses, so no header exists and no activation of
     this header is live. Read `base` with `cstack_top` and keep it as
     an SSA value (other carried eliminators share the activation's
     stack, so base need not be zero). Then lower the header in-host as
     today's recursor body does at `:16865`
     (`lower_carried_computational_header(builder, *scrutinee,
     route.word, eliminator, &[EliminatorFrame::InvocationReturn(boundary)],
     &[], CarriedRetSinkAuthority::Assessed)`).
   - **Live words** are exactly the SSA values live across today's
     call: at D, what `resume_carried_recursor_result` reads; at A, also
     what `continue_composed_value` reads at `:4952` when
     `returned_from_unit && !remaining.is_empty()`. C and F push
     nothing and need no live words.
2. **The carried return** is where today's `InvocationReturn` frame is
   reached (the recursor unit's return).
   - **Depth > `base`:** pop and dispatch on the tag to the A or D
     resume block, which runs today's resume lowering over the popped
     words. A's resume block ends in the `:4952` continuation.
   - **Depth = `base`:** continue with what followed the retired call at
     the C or F site that started the activation: at F,
     `resume_carried_recursor_result(builder, returned,
     remaining_eliminators)`; at C, the `:4952` path
     (`continue_composed_value(RoutedAnswer::direct(result), remaining)`
     when `returned_from_unit && !remaining.is_empty()`).
3. **Storage: an activation-scoped control stack** in
   `ken-runtime-support` (`evt_2wth8tnym22yr`; the boundary arena is a
   value store with monotonic counters and producer-gated authority, so
   constructor-path storage is withdrawn). `KenActivationV1` owns the
   stack as a typed services-record field (`evt_76jwhjvssehmj`): a
   fourth field `control_stack` on `GeneratedActivationServicesV1`
   (`ActivationServiceField::ControlStack`, offset pinned in
   `the_record_fields_sit_at_the_offsets_emitted_code_loads`;
   `is_published` requires it non-null), owned as
   `Box<ControlStackV1>` beside `call_events` in `BoundaryActivationV1`,
   allocated in `begin`, dropped with the activation in both linked and
   JIT modes. It is not a root set and nothing scans it; the arena never
   moves or frees within an activation, so parked boundary words stay
   valid. No collector change, no launcher change. Exports, shaped like
   `ken_selected_call_v1_issue`:
   - `ken_activation_v1_cstack_push(services, tag: u64, words: *const
     u64, n: u64) -> i64` appends `[words.., n, tag]`;
   - `ken_activation_v1_cstack_top(services, out_depth: *mut u64,
     out_tag: *mut u64) -> i64` reports depth in records and top tag;
   - `ken_activation_v1_cstack_pop(services, tag: u64, out: *mut u64,
     n: u64) -> i64` fails closed unless the top tag and n match, then
     copies out and truncates.
   Null services, field or out-pointer returns `KEN_ACTIVATION_ERR_NULL`;
   an empty or mismatched pop returns a distinct negative error (the -1
   trap in generated code). Growth uses `Vec::try_reserve`, never a
   bare push. On failure, record the issuer terminal fault
   `Capacity(CapacityExhaustedV1 { scope: Invocation, resource:
   ControlStackWords, .. })` and return `CAPACITY_EXHAUSTED_STATUS_V1`,
   checking an existing `terminal_fault()` first, as
   `ken_selected_call_v1_issue` does. Generated code branches on the
   status as `branch_on_selected_call_status` does. Imports are declared
   beside `ken_selected_call_v1_issue` and the three symbols registered
   in `new_jit_module`. Add the additive `CapacityResourceV1::
   ControlStackWords`, wire code 7, in the encoder and decoder
   (`effect_wire.rs`); a test pinning 7 as invalid moves to 8. No spec
   text changes. Tags are keyed on the static resume point (origin,
   checked frame id, site), never dynamic contents.
4. **Reclamation:** pop truncates, so live capacity is bounded by peak
   live depth; destroy frees the rest.
5. **The other five census keys** (1935, 1022, 1216, 1883, 970): record
   what each does under R2 (native, inline with its named reason, or the
   named refusal). Not gated; it sizes
   `LANG-NATIVE-CARRIED-IH-BINDERFIELD-BC`.
6. **Route authority (R2-prime, `evt_2awxhzz81qq94`).**
   - **D0 before any build, on `ae2a67766`; post it in the WP thread.**
     (i) file:line of every issuance site that reads the enclosing
     active set or activation nesting: the bracket return-clause and
     k-placement facts behind `BracketReturnClause`, the residual-slot
     rows and the transport-reader rows. (ii) file:line where the
     host-carried set is computed today, planner or lowering. (iii) For
     px_live, region_capacity and each of the four fs_descriptor rows,
     the key or keys whose single removal from the host-carried set
     restores base behaviour (counted, as was done for 1216). The
     prediction for px_live is exactly 1216, with 791, 970 and 1022
     still at C.
   - **One route authority.** The planner fixes each carried key's
     route (host-carried or inline) once, before it issues any fact
     nested in that key's body. Lowering reads the route and never
     decides it. If (ii) finds the set computed in lowering, this moves
     it.
   - **Degrade, don't refuse.** A key is host-carried only if every fact
     nested in its body that reads the enclosing activation's nesting
     can be issued for the carried route. Otherwise it stays inline with
     a recorded named reason. This is not a refusal. None of the retired
     names returns.
   - **Closed check.** After issuance, a validator confirms every nested
     fact was issued for its enclosing key's planner route, and refuses
     by name before lowering on a mismatch.
   - **Kept from R2:** the control stack and `ControlStackWords`; A's
     push/pop path and its executed witness; the C/F in-host entry; the
     recursor-unit retirement; the fail-closed refusal for a header with
     no carried result; 791 and 1704 at C.

## Acceptance

- **G1.** Consumers in the carried body at 791 and 1704 resolve with
  zero `OwnerKeyedFactNotIssuedForUnit` refusals.
- **G2 (negative scope).** The diff touches no row source or issuer in
  the D0 table (`evt_71fmvsdhmcm20` file:line set). G1 alone does not
  discriminate; additive issuance would also pass it. Readers retired
  above are in scope even where the D0 table cites their lines.
- **G2b (negative scope).** On the exact candidate, `git grep -n -e
  OwnerKeyedFactNotIssuedForUnit -e carried_recursor_ineligibility -e
  closure_argument_owner_facts_at -e ineligible_carried_recursors <sha>
  -- crates` is empty, and at 791 and 1704 the site column shows the
  in-host R2 entry (C or F) reached, with zero recursor-unit calls, and
  the existing BinderField seal assertions pass unchanged. If a production consumer of `owner_keyed_facts_at`
  not listed above exists, instead add a control where a real
  `ClosureArgumentWorker` or `ClosureArgumentTarget` fact under a
  carried key reaches it and the `Ok(Vec::new())` mutant reddens it;
  report that as a return, not a stop.
- **G3.** NONTAIL rows P2, P9, px and DrainK, and SCRUTINEE-PENDING's
  unchanged controls: native output equals `ken run`. Its 16 F1 and F2
  probes and its moved controls `v1_nowrap`, `v3_fresh_leaf` and
  `n14_pair` refuse with the SCRUTINEE-PENDING text. **Site column:**
  for each row, record which of A, C, D and F it reaches under the
  candidate (a scratch counter suffices). **A/D witness:** an executed
  observation, never an emitter count: a scratch runtime counter with
  push > 0 and pop == push on a row whose native output equals
  `ken run`, or a row that passes natively past base's overflow depth.
  Look first at G4; an additive fixture reaching A or D is allowed, not
  a gate. G5 does not substitute. If no G3 row and not G4 reaches A, or
  none reaches D, list that site as an unexercised residual in the
  handoff; not a stop.
- **G3b (R2-prime).** px_live matches base (rc 124 on both), with
  1216 inline and its named reason; px_argv and px_null are still C at
  1704. `region_capacity_persistent_nodes_are_owner_attributed` is green
  with its capacity assertion and no removed observer, and the four
  fs_descriptor rows (`set_length_confirms_only_exact_trace_and_real_content`,
  `sync_after_write_confirms_full_mode_and_requires_observation`,
  `write_at_end_past_host_width_refuses_at_dispatch`,
  `write_at_one_past_host_width_refuses_before_dispatch`) pass.
- **Mutation (R2-prime).** Force 1216 host-carried: the Deliverable 6
  validator turns red by name before lowering. With the validator also
  disabled, px_live's exit 1 at `residual.rs:199` comes back. Restore
  byte-identically.
- **G4 (measured, not gated).** One deep non-tail probe at a depth that
  overflows the machine stack at base: record pass or fail, allocation
  behaviour and its site column. Provision no thread stack
  (stated-stacks).
- **G5 (measured).** A depth-one push/pop loop of 10^5 iterations
  finishes with peak stack depth 1 and no capacity failure; a forced
  `try_reserve` failure yields `CAPACITY_EXHAUSTED_STATUS_V1` with
  resource `ControlStackWords` through the issuer, not a process abort.
- Revert restores the base behaviour at one G1 consumer; restore
  byte-identically. Named targets pass; Full CI green on the exact
  candidate.

## Sequencing

SCRUTINEE-PENDING lands first: it adds the planner refusal in
`carried_recursor.rs` that R2's carried path must keep. Build may start
on `bb1ba71cf`; the candidate rebases onto SCRUTINEE-PENDING's landing
before QA.

## Stop conditions

- Reclamation needs a collector change, or a runtime primitive beyond
  the three control-stack exports (the first stop fired and was
  discharged by `evt_2wth8tnym22yr`).
- Any G3 row would have to refuse where it runs today.
- G1 requires touching a D0-table row source or issuer (G2 fails).
- **Returns to the Architect, from D0 (iii) or the build:** a restoring
  key that Deliverable 6 would not degrade; a failure that no
  single-key removal restores; 791 or 1704 degrading; an issuance site
  from D0 (i) that runs after lowering has started.

## Residuals

- **Successor (strategy (a) in `evt_7ztdth4m35623`).** Make nested data
  facts (slot rows, residual dispositions for a recursive field)
  route-independent, with one standard representation at the carried
  return. Not this WP: it changes D0 row sources.
- D stays an unexercised residual, as measured on `ae2a67766`.
- **The transport arm (T) is a shape predicate.** The route authority
  (`install_host_carried_recursors`, `carried_recursor.rs`) keeps a
  key inline with `HostRouteNeedsOuterTransportOwner` when a wrapped
  checked-IH transport reader sits in its case bodies, its source is
  an enclosing eliminator E with the key in E's scrutinee, and
  `source_result_origin != destination_body_origin`. The last
  conjunct was fitted to 17 measured readers: 6 that fail on the host
  route and 11 that run carried. Its successor is the strategy (a)
  item above. Measured mechanism: on the host route the key's case
  bodies lower under `[InvocationReturn]` (`core.rs:16830-16840`), the
  reader (`checked_ih_transport_child`, `lowering/mod.rs:9778`)
  executes, and `decode_residual_child`'s class check at
  `residual.rs:199` receives a word whose class is not Record (m1
  status -2019901). Inline, the same reader is lowered with the same
  owner but not executed. That a result origin other than the
  destination body is what routes the reader through the carried
  return is inferred, not traced.
- **A reader the arm misses fails closed.** In
  `decode_residual_child` (`residual.rs:197-201`), the class check
  (Record) and the tag check (1) run before any field read, and each
  `require_i64` returns -1 from the emitting function. Source
  constructors carry class Constructor, and source records keep tag id
  0 from allocation (`boundary_value_clif.rs:1801`). Only a residual
  record passes both checks. In every measured row the -1 reached the
  process status. Propagation of that -1 from a callee function to
  the process status is not traced in general.
- **The residual arm (R) is absent.** No measured row fails at a
  residual comparand. Residual store and slot selection key on
  `defining_emission_owner`, which the host route does not change:
  `lower_host_carried_recursor` replaces only the eliminators slice.
  `missing_context_ordinals` is non-empty on keys that must stay
  carried (region_capacity 1536 and 1730), so an arm keyed on it would
  degrade them.
- **The bracket arm (B) over-approximates.** It is the plan image of
  `require_bracket_clause_on_stack` without that check's
  `bracket_clause_body` and `clauses_inside` gating, so it can keep a
  key inline that the lowering would accept. Across the 49 measured
  rows it fires only on region_capacity key 1718.
- **The keys degraded beyond the measured restoring sets have dead
  readers.** sync_after_write and the two write_at rows degrade key
  1248 (reader 1425), and set_length degrades keys 3309 (reader 3490)
  and 4289 (reader 4466). Each reader is lowered on the host route but
  not executed in those fixtures. Inline is the sound side.
- **The validator shares its derivation with the route authority.**
  `validate_host_carried_routes` (`core.rs:2962`) recomputes the (B)
  and (T) comparands over the final host set and refuses with
  `HostCarriedRouteMismatch`. It catches a route that changes after
  the decision. It does not catch a comparand the authority misses;
  the G3b consumer rows do.
- **`origin_subtree` fails open on a missing occurrence.** The route
  authority's subtree walk (`carried_recursor.rs`) follows semantic
  children as `occurrence_subtree_contains` does and, like it, skips an
  origin whose child lookup errs. A missing occurrence record shrinks
  the body or scrutinee set, which can hide a (B) or (T) fact and
  leave a key host-carried. The G3b consumer rows are the backstop.
- **Evidence directory side effect.** During the build one run of the
  px_live binary inside
  `/workspaces/ken/tmp/fi-r2.1027/runroot/nontail/px_live` rewrote
  that fixture's `PX10_READY_FILE`, and a scratch `art-d` directory
  was created and removed there during D0. The directory is kept in
  that disclosed state; later runs used copies.

## Symptom inventory (CARRIED-IH-A, §1a count 3)

Ruled at entry 3 after the research advisory: recut R2-prime
(`evt_2awxhzz81qq94`). Repairs (a) re-issuing rows and (c) refusing the
key stay refused; (b) keeping a key inline returns as Deliverable 6's
degrade rule. The region_capacity and fs_descriptor failures are
members of entry 3's predicate, not new entries (`evt_78w2c3vypmgqd`).
The next re-trigger is the 6th stop.

1. The generated-entry facts at 1704 and 791 (Governed
   CheckedIhGeneratedEntry) were issued to the inline owners, not to
   CarriedRecursor(k). Keyed on emission owner.
2. Control records were placed on the value store. Keyed on value-store
   authority (`evt_2wth8tnym22yr`).
3. Nested reader 1022's slot rows and residual-disposition rows were
   issued for the inline route. R2's C route for 1216 moves 1022's match
   outside 1216's activation (active set [1022] instead of [1216,
   1022]), so `require_i64(class == Record)` fails at residual.rs:199
   (stop `evt_6tqtc7fqwfasy`). Keyed on the enclosing key's lowering
   route, that is, its activation nesting.

**Predicate.** Entries 1 and 3 share one: carried lowering puts a body
into a different emission context from the one the planner issued that
body's facts for. Entry 2 is independent; the control stack that
resolved it is retained. The closure: each carried key's lowering route
is decided once, by the planner, before issuance, and every fact for a
body nested inside that key is issued against that route. The recut
keeps the control stack, the A push/pop, the C/F in-host entry, the
recursor-unit retirement and the fail-closed refusal, and replaces
lowering-time route choice with a per-key route issued by the planner.
