---
id: LANG-NATIVE-NONTAIL-IH-RETURNING-CALL
title: "A carried induction hypothesis used in non-tail position (the argument of a fold-rebuilt floor ITree::Vis, px10 argv_pipe origin 1714/1720) is refused closed by LIFTED-IH C at core.rs:16322, because native lowering can only jump back to the loop. Give the recursor a callable target so a non-tail IH use becomes a call that returns, with tail position judged against the recorded entry continuation"
status: active
owner: language
size: M
tier: T1
gate: architect
depends_on: [LANG-NESTED-LIFTED-IH-NATIVE-USE]
blocks: []
github: null
origin: "Architect ruling (c) evt_7mgvdw1dkqjt1 on LIFTED-IH C: the origin-1714 Vis re-entry refuses, px10 acceptance is rescoped, and this follow-on carries inventory entry 8, the §1b predicate and Research's witness row (evt_4ws34d8ghzbmm). Steward-filed per COORDINATION section 2."
---

# Non-tail IH uses lower as a returning call

## Objective

The px10 rows that LIFTED-IH C refuses at `core.rs:16322` native-build
and run with exec = run. A non-tail use of a carried IH becomes a call
to the recursor that returns its value to the local continuation; it is
never a jump back to the loop.

## Settled inputs

- **The refusal.** C keeps a fail-closed refusal at `core.rs:16322` for
  an IH re-entry whose local continuation is not the loop's entry
  continuation. Measured at f8e457181 (Language evt_3vg60n2mxe7rc):
  ten px10 tests and probes P2 and P9 refuse there with the
  CarriedSelfResumption diagnostic and no artifact. The list is in
  `LANG-NESTED-LIFTED-IH-NATIVE-USE` (px10 rescope). Origin 1714 is
  measured only for `px10_g_erasure_argv`; do not assume it for the
  others.
- **Inventory entry 8.** The carried IH is the argument of a
  fold-rebuilt floor `ITree::Vis` (origin 1720). Entry 1714 continues
  with `IHReturn → ConstructArgument(Vis, 1720) → ResumeOuter(14, 15)`,
  not the entry's `Active(13, 14)` (Language evt_3jstypfj2k8xr).
- **§1b predicate.** Entries 6, 7 and 8 judged tail position from the
  local continuation's spelling. The closure is to record the entry
  continuation at active entry and judge tail position against it.
- **Not in scope: morphism fusion.** Treating the Vis op as already
  performed needs a causal link from a carried op to its dispatch, which
  the lowering record does not have (Architect evt_7mgvdw1dkqjt1). Do not
  build it here.
- Base today prints the correct 85 bytes on argv_pipe without proof
  that the jump is lawful. That output is not evidence for this WP.
- **Main's parity-green is not evidence either (M2, evt_an4b0n7yjm02).**
  At main `655f66225`, a trap in place of the active self-resumption
  jump never fired on `checked_ih_direct_application_drop_call_refuses_and_restores`
  or `generated_entry_capsule_outer_carried`; both stayed green. So
  whether dropping a pending `Construct` on an executed edge is lawful
  is unproven on main. This WP owns that question, with Research's
  op-logging non-morphism witness `evt_4ws34d8ghzbmm` (routed by the
  Architect's A+C disposition `evt_j1fqn1n8jny0`).
- **The refusal site may move.** If A+C lands under that disposition's
  branch G, C's classifier and refusal are reverted and the px10 rows
  refuse at the downstream backedge-consumer site. Re-anchor at release.

## Acceptance

- **AC-0 (D0, Architect, before code).** Rule the callable target: where
  the entry continuation is recorded, the call and return ABI of the
  recursor, and how a returning call composes with the active frame.
  Before that ruling, Language and Spec build the AC-2 witness and
  measure its discrimination on the pre-NONTAIL base (AC-2 item 3).
- **AC-1.** The ten px10 tests in the rescope list pass as they did
  before C (14/14), and P2 and P9 native-build and print 12, byte-equal
  to `ken run` in stdout, stderr and status.
- **AC-2 (Research's witness; Architect `evt_1qj5r6xg6gk3j`).** The
  checked fold is the fuel form `fold_log_fuel` in that ruling (`ken
  check` rc 0 at `fc2960e97`). It applies `k r` and recurses on the
  `Nat` fuel, so it needs no selector for `k` and no elaborator change.
  1. The witness is the argv_pipe drain recursion over a user effect
     tree `ITree DrainOp drain_response A`, sequenced with `bind` so the
     carried IH sits in a `bind`-rebuilt Vis (origin 1720). A fold of
     that shape consumes it, with fuel of at least the op count plus 1,
     before the host driver.
  2. Pass: native equals `ken run` in stdout, stderr and status, with
     every log line present and in order.
  3. Discrimination (AC-0, unmeasured; Architect `evt_3d410qh2z8bje`).
     The base is A+C `c868d2192`, or the landed main commit once A+C
     lands; not `fc2960e97`, which lacks C's arm. A hit is (a) the
     `CarriedSelfResumption::LiveSuffix` refusal with no artifact, or
     (b) the `BinderField` seal for the witness's own origin, its
     `CarriedLoopBinderFieldSealed` provenance recorded, then a
     downstream refusal or user trap 77. A `bind`-rebuilt Vis field is
     shape (b). A build with neither event, or a failure elsewhere, is a
     miss: change the witness's shape.
  4. A fuel-starved control (fuel below the op count) prints a
     truncated log under both `ken run` and native.
  This row also takes over A+C's partner row and its M-k mutation (A+C
  GAP-3; Steward `evt_5rq42f1j4c7tp`).
- **AC-3 (amended, Steward `evt_7txr90p8fk2yj`; Architect concurs
  `evt_7xyqb5pxvm9ez`, per `evt_wrh0j4nenbcj`).** Reverting the returning
  call puts P2 and P9 back to C's refusal with no artifact, at the
  LiveSuffix site re-anchored on the candidate base. The AC-2 first-order
  `DrainK` row takes the declaration-call path, so it is a control and
  stays green under the revert. Restore byte-identically.
- **AC-4.** All 16 LIFTED-IH probes are at parity; touched package
  targets pass by name; Full CI is green on the exact candidate.
- **AC-5 (replacement BinderField seal pin; Architect
  `evt_4e8h4fqhhetgv`, adopted).** The earlier AC-5 transport census is
  struck: it moves, with tripwire T-b and A+C GAP-2, to
  `LANG-NATIVE-CARRIED-IH-BINDERFIELD-TRANSPORT`. Here:
  1. The `CarriedSelfResumption::BinderField` arm stays byte-identical
     to c868: trap 77, `sealed_binder_field_trap = Some(..)` and
     `CarriedLoopBinderFieldSealed` provenance. No
     `Lowered::DeferredCarriedIh` variant is added.
  2. Clause 4's tail classification and clause 5's call do not touch
     the BinderField arm, whether or not the planner declared a unit for
     that origin.
  3. At G-argv `u3:76` and live alternate `u3:74`, all eight seals still
     record `CarriedLoopBinderFieldSealed` for (1714,1)/(1720,1) and
     (791,1)/(797,1), and both emit byte-equal to c868. Mutation:
     replacing the seal with any stored value reddens, as rc101 at
     `checked_process_object` or as an output delta.
  4. P2 and P9 are unchanged: 12 on the tip, AC-3's refusal on revert.

## Item 3 measured (Architect `evt_13mh864nrpwkf`, adopted)

Item 3 is a MISS for source `e9b5b1f2`: it never reaches the recursive
call. The witness is variant e (`/workspaces/ken/tmp/architect-nontail-item3-e.ken`,
SHA-256 `9303111f...e403`): a monomorphic `DrainScript` with a
first-order fold. It refuses on main and on A+C `c868d2192` alike, at
the recursive call, with N0003 `OrientedSubcontinuationPlanV1: recursive
invocation marker was not consumed by its call` (c868
`lowering/mod.rs:13343`). That is neither C arm. The AC-0 callable-target
ruling targets that consumer. The green AC-2 witness takes variant e's
shape, and EOF must yield a distinct success result that `child_body`
checks, with read/freeze error and fuel exhaustion exiting nonzero.

Pre-existing native gaps on main, upstream of the fold. They are not in
scope and do not block this WP:
- **NONTAIL-GAP-1.** A program-local dependent record (`resp : op →
  Type`): E0075 `stale_field_identity_order`, "pair body has no
  package-owned expected record/Sigma type".
- **NONTAIL-GAP-2.** A type-level `match` response family: E0075
  `unsupported_dependent_motive`.
- **NONTAIL-GAP-3.** A user `ITree` over a host op type: E0079
  `[host_coproduct_identity]`, "HostIO coproduct constructor identity
  changed".
- **NONTAIL-GAP-4.** Procedures passed as values: N0003
  `StaticWorkerBinding`.
- **NONTAIL-GAP-5.** Calling a closure value taken from a data
  constructor field: `Call: callee is not a closure` (c868
  `core.rs:18868`). Owned by B2F's live-domain closure carrier
  (`boundary.rs:1270`), not this WP.

## AC-0 callable-target ruling (Architect `evt_6ys0fkq0httmf`, adopted)

The first-order non-tail recursive call already native-builds and runs
on main and on `c868d2192`. Variant e's marker refusal masks the real
error, which is GAP-5. Variant f
(`/workspaces/ken/tmp/architect-nontail-item3-f.ken`, SHA-256
`54279970...58ad`) changes only the continuation to a first-order
`DrainK` state. It native-builds and prints `read`, `freeze`, `read`
with rc 0 on both. NONTAIL carries two deliverables (Steward
`evt_5ykyeydndv8fn`), based on `c868d2192` and rebased once A+C lands:

1. **Error-masking fix.** At both marker sites (c868 `core.rs:17923`
   `lower_expr` arm and `core.rs:4133` producer arm), a body lowering
   error wins over `leave_checked_recursive_invocation`: take the
   result, leave, then `result?` before `left?`. Fix the stale comment
   at `calls.rs:1566`. Pin: native-build of variant e's shape reports
   `Call: callee is not a closure` and not the marker refusal (red on
   c868, green after).
2. **AC-2 green witness** on variant f's shape with the EOF-distinct
   result checked by `child_body`; read error, freeze error and fuel
   exhaustion exit nonzero, measured with fuel 1.

AC-1 and AC-3 stand (Architect `evt_wrh0j4nenbcj`; AC-5 replaced
above). Variant f
takes the declaration-call path (`calls.rs:1583`) and is no evidence
for them. P2 and P9 still refuse on c868 at `core.rs:16439` with the
`CarriedSelfResumption` LiveSuffix diagnostic (rc 1, no artifact;
`ken run` rc 12). The Architect still owes the callable-recursor ABI
for a carried IH in non-tail position: the LiveSuffix arm at
`core.rs:16439`. The `BinderField` trap at `:16449` stays (AC-5).
Deliverables 1 and 2 do not depend on it.

## Recut A scope (Architect `evt_7ay3g38egjhyp`, binding)

The successor builds on `e82457262`. This section supersedes earlier
acceptance where they conflict. Slice A sequencing is unchanged. NONTAIL
keeps a base-lowering fallback for every key it does not hoist, so it
refuses identity-keyed facts rather than re-homing them (Research
`evt_4q16yb673ek11`); re-homing belongs to slice A and BC.

**AC-0, read-only, before any code.** Language reports:

- (a) the complete inventory of `StaticTransitionPlan` fields whose type
  carries `ContinuationEmissionOwner`, `KCallPlacement`, a `k_placement`
  or an emitter `PredeclaredFunctionId`, each classified as
  census-issued for the unit or refusing eligibility. The seed measured
  at `static_transition.rs:672-766` is not the population.
- (b) for every key in P2, P9, px8j, D2b, the capacity row and all 13
  descriptor rows: declared, ineligible with the first failing (family,
  origin, owner), or not a candidate. If D2b or px8j keys are declared,
  report how their pending differs from their entry pending; item 1
  needs that before code.

**Deliverables.**

1. **One derivation for the route.** At `core.rs:16514`, `16567`, and
   the `entry_pending` choices at `16701` and `16783`, replace
   `carried_recursor_keeps_inline(eliminator)` with
   `self.has_carried_recursor(eliminator)`. An undeclared key lowers
   exactly as on base `ef3574615`. The pending comparison chooses only
   between call and header jump for a declared key. Keep the
   `ineligible && carried_recursor_body.is_some()` invariant. The
   missing-target refusal in `call_carried_recursor` becomes an
   unreachable assertion. Fix the comment at the top of
   `carried_recursor.rs` to say that lowering re-asserts the planner's
   predicate.
2. **Eligibility by identity, an allow-list.** Add the planner accessor
   `owner_keyed_facts_at(origin)`, yielding (`OwnerKeyedFamily`,
   `ContinuationEmissionOwner`) pairs. Every owner-naming table feeds
   it. A key is eligible iff every owner-keyed fact at every origin of
   its hoisted body belongs to a family the census issues for the new
   unit. The new reason `OwnerKeyedFactNotIssuedForUnit { origin,
   family, owner }` subsumes `EmissionOwnerNotPredeclared`.
3. **Inventory pin.** A structural test enumerates the owner-typed
   fields, asserts that each is classified and feeds the accessor, and
   fails on any new unclassified field.
4. **DrainK fixture.** `first_order_drain.ken` and `field_closure.ken`
   take an explicit projected catalog root.

**Acceptance.** Each item names an observation that the e824 failing
configuration does not produce.

- Rows: px8j and D2b 2/2, capacity 1/1, descriptor rows 13/13, and
  DrainK EOF and fuel 2/2 with a truly rootless `KEN_TMPDIR`
  (`/var/tmp/...`).
- Base identity: a row whose keys are all ineligible or undeclared
  emits object bytes equal to base `ef3574615`.
- Planning records: the six settlement rows and the capacity row record
  `OwnerKeyedFactNotIssuedForUnit` naming the bracket family;
  `set_length_confirms_only_exact_trace_and_real_content` records its
  detached-result family.
- P2 and P9 stay declared and eligible, with results and the stop-2
  seal pins unchanged.
- Mutations: restoring `!keeps_inline` at `16567` turns px8j and D2b red
  with the missing-target refusal (M-route). Restoring the kind-only
  test returns the settlement-placement refusal on the descriptor rows
  (M-elig). An unclassified owner-typed field turns the pin red (M-inv).
- Full CI green.

**Residual, recorded rather than fixed.** For an undeclared key whose
pending differs from its entry pending, base's header jump is kept.
Whether it is lawful is a pre-existing base question that this WP does
not answer.

**Stop lines.** If any P2 or P9 key is ineligible under the allow-list,
A leaves no target population. Return to the Architect, who rules B
(rebase onto slice A's `CarriedRecursor(u)` with census remap). That
return is non-advancing. A family the census issues that still strands
under the allow-list is a new advancing stop (inventory entry 4), and B
is the answer.

## AC-0 disposition (Architect `evt_4qxh1jxes0jtj`, binding)

AC-0 is closed on receipt `evt_nkmp6ykzejke`. The stop line was not
reached. The amendments below bind the successor and replace the
population counts above.

- **Base.** Code waits for `RT-NATIVE-LINE-SERVICE-CLOSURE-ARGUMENT` to
  land. The successor builds on that landed SHA.
- **The census-issued class is empty.** `emittable_units`
  (`units.rs:500`) omits `carried_recursor_descriptors`, so every
  `OwnerKeyedFamily` refuses eligibility. A key is eligible iff its
  hoisted body consumes no owner-keyed fact. Do not add carried
  descriptors to `emittable_units`: that is re-homing (slice A or B).
- **One order.** `owner_keyed_facts_at` yields facts in the eligibility
  walk's origin order and, within an origin, in `OwnerKeyedFamily`
  declaration order. The recorded reason is the first tuple.
- **Derived families.** The accessor also feeds the detached-result
  causal edge (`continuation_result_edges_owned_by`) and
  `static_response_deferred` (`deferred_response_handler_owner`). Each
  gets an accessor pin. Key `(4745,1)` on
  `set_length_confirms_only_exact_trace_and_real_content` must yield
  `(DetachedResultEdge, 4918, P16)`. If no row produces a non-empty
  `static_response_deferred` fact, record a residual; do not invent a
  fixture.
- **Population.** Of 61 keys at e824, 12 are declared and 49 refuse.
  Under recut A exactly P2 and P9 stay declared, and 10 newly record
  `OwnerKeyedFactNotIssuedForUnit` at planning: five `(793,1)` at
  966/P3, `(1552,4)` at 1727/P5, `(1821,1)` at 1994/P5, capacity
  `(1536,2)` at 1713/P5, `(3781,9)` (bracket/K at 3958/P16) and
  `(4745,1)` (first tuple under the order above). px8j and D2b are not
  candidates; item 1's route alone fixes them.
- **After the rebase.** The inventory pin names `closure_arguments.workers`
  as refusing eligibility, with its owner taken from the ABI emitter's
  scope context. P2 and P9 are still declared on the landed base.
- **Mutations.** M-route, M-elig and M-inv, plus M-acc: removing the
  detached-result family from the accessor turns its pin red.

## Hard stops

§1a count 3, next trigger at 6 (Architect `evt_1pp6b69bsgjty`; Research
advisory `evt_4q16yb673ek11`; recut A `evt_7ay3g38egjhyp`). Symptom
inventory:

1. the deferred IH value had to cross a constructor transfer into a
   host-effect aggregate; keyed on the IH being stored (BinderField),
   not applied.
2. settlement placement keyed on owner identity: the hoisted body's
   bracket settlement was placed for the enclosing owner (stop 2,
   `evt_2kkk91e06fzfx`, `evt_6tps08m5htzze`).
3. the re-homed body consumed a host-keyed settlement placement, a
   missing detached-result constructor and a second routing decision
   (`core.rs:16567`) that disagreed with the planner (stop 3,
   `evt_1pp6b69bsgjty`).

Shared predicate: the hoist moves a body into a new code identity while
the facts it consumes stay keyed on the enclosing owner. Recut A above
answers it.

## Stop conditions

- The design needs a kernel, surface or durable-format change.
- A row passes only by jumping to the loop. Return to the Architect.
