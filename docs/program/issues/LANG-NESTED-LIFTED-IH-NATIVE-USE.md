---
id: LANG-NESTED-LIFTED-IH-NATIVE-USE
title: "A nested-field match inside a computational Tree match elaborates through the lifted IH, which native-build refuses with E0074 nested_lifted_ih_use (rows t0, ta, t2e, tl). Rule between runtime lowering of the lifted IH and direct elimination, and build it"
status: merged
owner: language
size: M
tier: T1
gate: architect
depends_on: [RT-NATIVE-NESTED-INDUCTIVE-RECURSION-TRAP, RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY]
blocks: [LINUX-ABI-EXIT-SERVICE-SUPERVISOR]
github: null
origin: "Architect O2 ruling evt_57jm659428117 on NESTED-INDUCTIVE: the follow-on is framed from tl, not on the refuted chosen-structural-argument premise. tree_mirror's directory tree is a nested inductive. Steward-filed per COORDINATION section 2."
---

# Native use of a lifted IH

## Objective

tl native-builds and exits 12, equal to `ken run`. The other
nested_lifted_ih_use refusal rows either run the same way or stay
refused by a ruled boundary.

## Settled inputs (NESTED-INDUCTIVE landed; anchors re-checked at release)

- **The witness.** tl is ta with `graft` added, and leftmost's recursive
  call is `leftmost f (graft k)`. It refuses E0074 `nested_lifted_ih_use`
  naming leftmost. Source:
  `/workspaces/ken/tmp/language-nested-recut.Z0JZNR/`; the landed
  NESTED-INDUCTIVE rows carry it.
- **Refuted premise.** The elaborator does not pick a "chosen structural
  argument" here. Do not frame the repair on that premise.

Treat anchors as perishable. If a settled input is false on the landed
base, stop and report the mismatch; do not build around it.

## Scope

The ruled route for a lifted IH use, with rows. No kernel or surface
change.

## Acceptance

- **AC-0 (D0, Architect, before code).** Locate where the nested-field
  match inside a computational Tree match elaborates through the lifted
  IH. Rule between runtime lowering of the lifted IH and direct
  elimination, and say which of t0, ta and t2e the ruling admits.
- **AC-1.** tl and each admitted row run with exec = run at the
  interpreter's value. Rows not admitted keep E0074. Reverting the repair
  returns tl to E0074; restore it byte-identically.
- **AC-2.** Each touched package target passes by name, and Full CI is
  green on the exact candidate.

## Stop conditions

- The route needs a kernel, surface or runtime representation change.
  Return to the Architect.

## Adopted rulings (binding over the text above)

- **Acceptance extended** (Architect `evt_z73tz6nyse9c`, Steward
  `evt_52x3t43pwsrt2`). NESTED-INDUCTIVE withdrew its lifted-IH lane and
  refuses every use. This WP owns realization:
  - r3in and r3in-swap run native at 17 and 99 with exec = run;
  - C2 (`r3_c2_source_mixed_branch.rs`) is executed, not only prepared;
  - an input-dependent R2 row runs.
  The named input is the N0001 closure-crossing refusal: a
  constant-motive match whose result type is a function.
- **Rows moved from NESTED-INDUCTIVE** (Architect `evt_2k55hwecqjkss`
  and `evt_6nmff3hqp38y2`; Steward `evt_2t3rfwmk2wev3` and
  `evt_1f8s7w0n08da2`). NESTED-INDUCTIVE pins these as refusals; this WP
  turns them into runs:
  - a8, t0, ta and t2e run native at 12 with exec = run;
  - the four nc14 rows regain their native halves: the checked-erasure
    declaration set, liftrose's plan, emission and forwarding assertions,
    and the D2 transition control, plus a native run at the interpreter's
    value.
  Two more named inputs: a nested-field match elaborated as a Match over
  the auxiliary family with the lifted binder as scrutinee (a8,
  `Tree::Node` lifted=[0]); and t0's deepen locate (`Node` direct=[]
  lifted=[1], `Match(List#1, Var(2))`).
- **Rows moved by the six-row disposition** (Architect
  `evt_42z3f6haqcgc3`, adopted by the Steward). NESTED-INDUCTIVE's CI
  repair pins these as refusals or partial controls; this WP completes
  them:
  - d1b role-b on the liftSize target, with the executable set exactly
    {liftAdd, liftSize}, plus its halves 2 and 3;
  - the D5 functions run natively at `ken run`'s value on trees from input
    (reworded by the Architect, `evt_ssv0kmw9hzvz`: the joins are boundary words
    now, so no scalar arrival is expected);
  - the D4 ABI vector [(1,2,true),(1,2,true)], with the D5
    SourceMachineSelector / ComputationalRecursorClosure refusal and
    the Match "scrutinee is not a constructor value" emission refusal
    turned into runs or ruled boundaries;
  - C1 relation 6 and the IH-marker sentinel, under both selections.
- **B/D pins boundaries; seating positives move** (Architect
  `evt_4hemp5zhfbh8w`, adopted by the Steward; supersedes the two items
  above where they conflict). B/D keeps lifted-host seating closed:
  every `LiftedHost` slot refuses with `LiftedHostReentry`, "native
  lifted-host seating is not enabled". So B/D's six nc14 rows each pin
  the positive half B/D delivers plus the exact boundary it reaches:
  - liftrose: planned slots exactly (One = LiftedHost at 0; Join =
    SameFrame at 0 and 1; three slots, three calls) and the seating
    refusal with no artifact; deleting that early return reddens it;
  - D4 and D5 rows: the checked-erasure declaration set and the exact
    `ComputationalMatch` in-flight-activation stop with no artifact; D5's
    0 arrivals are explained by its own traced stop;
  - the three fold rows: interpreter value and declaration set, measured
    on the `ken native-build` object path; a refusal pins its construct
    and reason, a run pins parity with the interpreter.
  A wrong value, an artifact with 0 arrivals, or another stop goes back
  to the Architect. The seating increment, after
  `RT-NATIVE-SOURCE-SELECTOR-BORROWED-PARITY`, takes as acceptance the D4
  ABI vector [(1,2,true),(1,2,true)], liftrose emission and forwarding,
  the D5 functions run natively on trees from input, and the nc14 native runs at the
  interpreter's value. Its D0 must first measure whether r3in's plan
  carries a LiftedHost slot. If it does, BORROWED-PARITY's AC-1 (r3in at
  17 and 99) cannot pass on selector parity alone.
- **Route and increments** (Architect D0 `evt_2gcxmqj3nztbc`, D1
  `evt_n1m9r9ca7rx2`, D2 `evt_616x9e343ec1k`; adopted by the Steward).
  Direct elimination; mixed constructors admitted (Adversary repro at
  12). Increment A: rules 1, 1b and 2, per-binder slot retention, the
  mixed-constructor row; a reached rule-3 leaf still refuses E0074.
  Increment B: the lifted-host re-entry slot carrier, with r3in at 17,
  r3in-swap at 99, and C2, R2 and tl where they reach a rule-3 leaf,
  plus the leaf, wrong-frame and wrong-element mutation controls.
- **r3in acceptance moves to increment B** (Architect
  `evt_3bq1ngbb0hw8k`; Steward `evt_2y82mfhgyqf4v`; supersedes every
  "r3in at 17, r3in-swap at 99" above). r3in's plan carries a
  LiftedHost slot, so BORROWED-PARITY pins only the transition to
  `LiftedHostReentry`. Increment B takes:
  - r3in and r3in-swap native at `ken run`'s value for argv none,
    `alpha` and `alpha beta`: 99, 33 and 17, both fixtures (interpreter,
    `b123622bb`);
  - the end-to-end wrong-element (fixed-case) mutation on r3in
    `-- alpha beta`, predicted 33 against 17.
- **Increment B carry** (Architect `evt_255sps7ckmm8a`, on SOURCE-SELECTOR
  `95215f6cf`): the borrowed ABI decode is duplicated in `joins.rs` and
  `source.rs`. Increment B factors it into one site.
- **Ownership of increment B** (Steward, on D2). Language builds both
  increments on this WP, native lowering half included. Runtime QA
  reviews the ken-runtime native lowering half (the guard and the
  lifted-host seating) at the exact tip, in addition to Language QA. No
  Runtime child.
- **Protocol-only child propagation** (Architect evt_5gegr0d0kd024;
  Steward evt_676401fapk23e). The tl stop is a pre-existing ken-runtime
  defect. A strict consumer materializes a protocol-only child operand
  (Trap or backedge) instead of propagating it. The fix is a single
  `protocol_only_child` helper, keyed on `boundary_disposition() ==
  ProtocolOnly` and applied at every strict consumer before transfer.
  It lands as the separate first commit of increment A, under the same
  split: Language builds it, and Runtime QA reads it at A's tip. New
  rows:
  - D3 and D5 each reach native 12, matching the interpreter. Both are
    shown red at f076261ed.
  - Removing the helper at the Call site reddens D3; removing it at the
    Construct site reddens D5.
  - A named no-mask control still traps natively.
  - `abort_borrowed_match` is unchanged.
  - All 18 `transfer_into_carrier` sites are classified in the handoff.

  The §1a count stays at 1.
- **N0003 is a correct refusal; fail closed on the invocation leak**
  (Architect evt_342jen8fjrskt). A source machine that exits through a
  `Complete` path with a recursive invocation it entered still open
  leaks it onto `active_recursive_invocations`. The same leak makes
  checkpoint b861b0b8f miscompile M4 (native 10, interpreter 12), so
  b861b0b8f is not handed off as is. The withdrawn transport candidate
  (make the IH layer copy the frame tuple) is not applied. Increment A
  adds the ruled depth guard at both machine entries
  (`lower_source_machine` and the direct entry near source.rs:3625; not
  the re-entry near 2505). Acceptance for A:
  - Each of the 16 probes is refused or gives native equal to the
    interpreter. M4 is among them, with native 12 or a refusal.
  - Removing the guard brings M4 back to native 10.

  The positive fix is the next increment and is ruled from the M4 trace
  of the leaking `Complete` exit. It must not change either invocation
  stamp. The §1a count goes from 1 to 2.
- **§1b inventory** (Architect D2; fires at the third entry):
  1. Rule 3 leaf cannot be seated: slot identity is keyed on
     (own-frame case, position), and the leaf needs element-from-G with
     target-frame-F.
  2. Host-member attempt mutated shared native plans, then fell back
     without them. Keyed on attempt-path plan state
     (evt_342jen8fjrskt).
  3. Source machine exits through a `Complete` path with an entered
     recursive invocation still open, so its return continuation is
     never walked and the invocation stack stays polluted. Keyed on
     which exit the machine takes, not on the invocation's dynamic
     extent (evt_342jen8fjrskt).
  4. Non-tail recursive call under a lifted-constructor arm, reached
     through a resumed direct call, emitted as a tail backedge. Keyed on
     the producer's tail classification, not the consumer's position
     (P2/P9; Architect evt_3p1c2gjysvda8).
  5. Plans-path first-unfolding inline of a callee that owns no
     template leaves a recursive self-call whose closure argument cannot
     be resolved (t2e N0001, onset b861b0b8f). Keyed on whether plans are
     present, not on whether the member owns a template (Architect
     evt_1hpms4130qjdp).
  6.-7. Recorded by the Architect in `thr_5x40nrgng4et7`.
  8. Carried IH used as the argument of a fold-rebuilt floor
     `ITree::Vis` (origin 1720) in px10 argv_pipe. Refused by C's
     ConstructArgument discriminator; px10 acceptance is rescoped (see
     the px10 rescope below). Keyed on source-frame class, not on the
     relation between the IH's pending frames and the loop's entry
     continuation
     (Architect evt_28v9vwwqfhe2w, amended evt_48hyc2mfaf0f5; §1a count
     6).
  9. r3in native: the source-machine selector refuses a borrowed native
     List scrutinee that the generic Match emitter admits. Keyed on
     which lowering seat the Match reaches, not on the operand's
     lowered variant.

  §1a advances from 6 to 7 (Architect evt_1926189q92qg5); the next
  trigger remains the ninth stop.

  §1b predicate named early (evt_48hyc2mfaf0f5): entries 6, 7 and 8
  decide tail position from the local source continuation's spelling,
  never from the relation between the IH's pending frames and the
  continuation the loop was entered with. Closure: record the entry
  continuation at active entry and judge tail position against it.
  Measurement first (owner, entry continuation, frames between, op
  emitted, at origin 1714), with a pre-registered disposition: (b)
  morphism-fold fusion keyed on checked identity, witnessed by an
  op-logging non-morphism fold row, or (c) the row refuses and px10
  acceptance is rescoped to the callable-recursor follow-on. Ruled (c)
  (evt_7mgvdw1dkqjt1). Next §1a trigger at the 9th stop.
- **px10 rescope** (Architect (c) evt_7mgvdw1dkqjt1; measured list
  Language evt_3vg60n2mxe7rc at f8e457181). These ten px10 tests refuse
  at `core.rs:16322`: live_child and null_stdout
  `..._carried_return_clause_drop_under_b1a`,
  `px10_alternative_seats_pass_carried_words_without_assertion`,
  `px10_argv_alternative_writer_keeps_foreign_members_raw`,
  `px10_argv_and_live_emit_below_process_gate`,
  `px10_g_erasure_{argv,live,null}_has_unowned_self_transports_and_routed_relays`,
  `px10_live_alternative_writer_keeps_foreign_members_raw` and
  `px10_relays_are_numbered_protocol_members`. For each, acceptance is
  now: native-build refuses with C's exact CarriedSelfResumption
  diagnostic and produces no object, stub or starter. The other four
  px10 tests compile and pass as before. Probes P2 and P9 refuse with
  the same diagnostic and no artifact; the other 14 probes stay at
  parity. A's guard at `source.rs:1831` stays silent. Compiling these
  rows is `LANG-NATIVE-NONTAIL-IH-RETURNING-CALL`.

  §1b fired at three entries (Architect evt_5py00sv9b5xf5). Entries 2
  and 3 share one predicate: lowering state that is shared across a
  lowering attempt is changed on a path, and restoring it is tied to one
  exit of that path instead of the path's whole extent. Entry 1 is
  independent (static code identity) and stays with increment B,
  unchanged.
- **Increment A recut: one closure over every `Complete` exit**
  (Architect evt_5py00sv9b5xf5). A source machine leaves
  `active_recursive_invocations` exactly as it found it on every exit.
  The guard at `1544d8906` stays as written. The positive fix sends all
  `SourceMachineExit::Complete` returns through one helper. When the
  pending continuation holds a `CheckedRecursiveInvocationReturn`, the
  helper either lowers through that frame or refuses; the class trace
  chooses which. A scope-guard pop or truncate back to the entry depth
  is forbidden. Acceptance adds two rows to the A rows above:
  - Every `Complete` site the trace shows leaking has a probe that
    reaches it and gives native equal to the interpreter, or a refusal.
  - Reverting the helper at any one of those sites brings back the guard
    refusal or a wrong value.

  Everything already proved stays: the protocol-only child helper, the
  transactional fallback, the guard and the moved rows. A later stop on
  another `Complete` exit falls under this closure and is not a fourth
  inventory entry; a stop on a different mechanism is. The §1a count
  stays at 2.
- **Increment A positive fix ruled** (Architect evt_3p1c2gjysvda8), on
  `1544d8906`, `source.rs` only, guard kept:
  - `SourceCallOutcome::resume_with_value` replaces the three
    call-outcome `Complete(called)` returns in `source_call_state`. The
    transport arms are unchanged.
  - A `RecursiveBackedge` that reaches `ConstructArgument` refuses
    (PlannerInvariant) instead of being forwarded.

  Acceptance: M0, M4, M5, P1 and P3 give native 12; P2 and P9 refuse
  with the new diagnostic and produce no artifact; the other nine rows
  are byte-identical. Reverting the helper at 5211 brings M4 back to the
  N0003 refusal. Restoring the forward brings back P2 11 and P9 10. The
  scoped lowering unit tests run, and a test that reaches the new
  refusal is a stop for the Architect, not a reason to relax it.
- **Increment C (Steward, entry 4).** Built by Language with Runtime QA
  reading the native half. Re-sequenced 12-08: C rides with A as one
  atomic A+C candidate, then B, then D (Steward evt_57sjwvjpw2ps6, on
  the Architect's px10 probe evt_zgzqjja8g5z6: px10 is at parity on main
  and on A's base, so A's refusal and C's repair land together). C does
  not ride with B, because B seats entry 1's slot identity and entry 4
  is a producer tail classification. Pair acceptance: px10 and the 16
  probes as set by the px10 rescope, with A's refusal. C opened with a
  trace of the emission that mints the `RecursiveBackedge` arriving at
  `Suc` origins 16 and 17, and the Architect ruled from that trace. P2
  and P9 refuse closed after C; they compile in the follow-on.
- **t2e stop** (Architect evt_1hpms4130qjdp): onset b861b0b8f, not the A
  positive fix `33f9ad64a`, which is kept as is. The Architect measures a
  candidate (fallback uses the plans path only when the member owns a
  computational-IH template) before ruling. The §1a count goes from 2
  to 3. The third-stop research read goes to the Research seat, which is
  required (operator 2026-12-08); it is not discharged by the
  Architect's own read.
- **t2e ruled** (Architect evt_2vfae9ws8n9t8, with Research advisory
  evt_5a9rvfevq2njj): one hunk on `33f9ad64a` in `erasure.rs`
  `lower_host_closure`, fallback arm. The plans walk runs only when
  `plans.owner_has_computational_ih(&symbol)`; every other member takes
  `lower_symbol`, as before b861b0b8f. The trial copy, its commit-on-Ok
  and `source.rs` are unchanged. Acceptance: t2e native 12; the 16 A
  rows and the named rows unchanged (P2 and P9 refuse with the ConstructArgument
  N0003); dropping the guard brings back the t2e N0001. The §1a count
  stays at 3; the next re-trigger is at 6.

  §1b reading adopted from Research: three predicates, not one.
  P-attempt (entry 2) is closed by the transaction. P-route (entry 5)
  is independent: the inline-or-call choice is keyed on which walk
  runs, not on the callee. P-terminal (entries 3 and 4) is plausibly one
  predicate; C's opening trace decides whether the `RecursiveBackedge`
  mint reads the composed continuation, and if not, C's fix is one
  terminal-decision seam with the ConstructArgument refusal kept as the
  guard.
- **Increment D (Steward, probe X3, P-route on the plans walk).** Its
  own increment after B, built by Language with Runtime QA reading the
  native half. X3 (`/workspaces/ken/tmp/architect-x1/X3.ken`) is a
  template-owning member that reaches the plans walk's first-unfolding
  inline of the recursive, template-less `bumpm`; the interpreter gives
  12, native refuses with the `ClosureArgument` N0001. It is not a
  regression and A does not own it. The fix makes inline-or-call a
  property of the callee, decided the same way on every walk: a
  recursive callee is never first-unfolded. Acceptance: X3 native 12;
  t2e and the A rows unchanged. It stays out of C because C is
  P-terminal and D is P-route; one candidate would carry two mechanisms.

## A+C observer residuals

- GAP-1: TailAdmitted pairing is unpinned; the five leg arms and the
  coemission arm are pinned on constructed rows only, with no emitted paired
  route. They are re-subjected to a measured paired live route when one exists
  (NONTAIL or the GAP-1 owner).
- GAP-2: The activation partition of call-free floor-Vis appliers remains
  unmeasured. NONTAIL AC-5 owns it; A+C never constructs the sealed field.
- GAP-3: A+C has no behavioural witness for pending fold work across driver
  resumption. The partner moves to NONTAIL with Research's AC-2 witness;
  first establish a checked source spelling for the resuming logging fold.
  The partner's r5 read is unavailable in A+C.

The BinderField seal stays unconditional; these residuals do not authorize
an application or a deferred value in A+C. The §1a count remains 12
(Steward evt_5rq42f1j4c7tp; Architect evt_78rkdhrw0pqhe).
