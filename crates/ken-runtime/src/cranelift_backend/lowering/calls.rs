//! The calls and returns emitter -- declared-call emission, residual and
//! recursor call lowering, return emission, and the callee-side checks.
//!
//! `RT-EMITTER-CALLS-RETURNS-SPLIT` `D1`. Extends the `boundary.rs`/`source.rs`
//! seam (items 11/12): the owner traced in this item's D0 ledger (15 addenda,
//! `docs/program/issues/RT-EMITTER-CALLS-RETURNS-SPLIT.md`) relocates here from
//! `core.rs` and `mod.rs`, moved verbatim -- each moved method now sits in its
//! own small `impl<'a> Lowering<'a>` block, matching `source.rs`'s own shape,
//! since Rust does not require a type's inherent methods to share one `impl`
//! block or one file. Every other type the moving methods merely manipulate
//! (`Lowering`, `Lowered`, `LoweringOperand`, `FunctionLocalRefs`, and
//! siblings) stays declared at the `mod.rs` hub -- hub-stays/methods-move,
//! the same shape item 10/12 established.
//!
//! Eleven widenings from private to `pub(super)`, all load-bearing rather
//! than cosmetic (named in the `D1` ledger addendum, not silent): `call_static_
//! worker`, `validate_retained_callable_capture_contract`, `call_declared_
//! unit_target`, `call_declared_declaration_unit`, `decode_direct_callee`,
//! `unwrap_terminal_ret`, `emit_process_exit_status`, the `RECURSIVE_POSITION_
//! UNIT_CALLS` static, `recursive_position_unit_calls`, `TrapCallerProtocol
//! Mutation`, and `set_trap_caller_protocol_mutation` each had a RETAINED
//! caller (`lower_expr`, `lower_declaration_ref`, `merge_scalar_operand`,
//! `dispatch_fusion_owned_outer_realization`, `claim_and_call_resolved_
//! continuation_inner`, `dispatch_fused_consuming_call`, `carried_join_arm`,
//! `construct_static_worker_binding`, or the test-glob chain reaching
//! `core/tests/control.rs`) that was previously reached only because the
//! callee sat in an ANCESTOR module (`lowering` or `lowering::core`); as a
//! SIBLING module the same reachable set requires the visibility spelled out
//! rather than inherited. The reachable population is unchanged from before
//! the move -- this is the ordinary sibling-module recompute item 11/12 also
//! needed, not new scaffolding, so it carries no `AC-5` ledger entry.

use crate::cranelift_backend::surface::LoweringCause;
use super::*;
use super::core::ContinuationDirectEmissionSeat;
use super::source::SelectedCheckedIhTransportExit;
use super::units::DeclaredUnitCall;

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static PLACEHOLDER_NONOWNER_TARGET_MUTATION: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PLACEHOLDER_NONOWNER_TARGET_APPLICATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_placeholder_nonowner_target_mutation<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    PLACEHOLDER_NONOWNER_TARGET_MUTATION.with(|flag| {
        assert!(!flag.replace(true), "placeholder target mutation windows cannot nest");
    });
    PLACEHOLDER_NONOWNER_TARGET_APPLICATIONS.with(|count| count.set(0));
    let result = operation();
    PLACEHOLDER_NONOWNER_TARGET_MUTATION.with(|flag| flag.set(false));
    let applications = PLACEHOLDER_NONOWNER_TARGET_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(in crate::cranelift_backend) struct RtSeedCaptureWord {
    pub(in crate::cranelift_backend) worker_body_origin: StaticOriginId,
    pub(in crate::cranelift_backend) source_owner: PredeclaredFunctionId,
    pub(in crate::cranelift_backend) ordinal: u32,
    pub(in crate::cranelift_backend) word: cranelift_codegen::ir::Value,
}

#[cfg(test)]
thread_local! {
    static RT_SEED_CAPTURE_WORDS: std::cell::RefCell<Vec<RtSeedCaptureWord>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn rt_seed_capture_words_take()
-> Vec<RtSeedCaptureWord> {
    RT_SEED_CAPTURE_WORDS.with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TrapCallerProtocolMutation {
    Exact,
    LeaveStaleTrap,
    ReadResultBeforeTrap,
    LoadResultBeforeTrapGuard,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum D5CloseoutMutation {
    Exact,
    /// Emit the lawful call, then suppress its ledger entry.
    SuppressLedgerEntry,
    /// Record the entry twice under one template.
    DuplicateLedgerEntry,
    /// Record an entry under a template the plan never issued.
    ExtraLedgerEntry,
    /// Record a callee that is not the one the instruction actually calls.
    SubstituteEmittedCallee,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectedTicketGateMutation {
    Exact,
    WrongTarget,
    DuplicateConsume,
}

#[cfg(test)]
thread_local! {
    static SELECTED_TICKET_GATE_MUTATION: std::cell::Cell<SelectedTicketGateMutation> =
        const { std::cell::Cell::new(SelectedTicketGateMutation::Exact) };
    static SELECTED_TICKET_GATE_MUTATION_APPLIED: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn with_selected_ticket_gate_mutation<T>(
    mutation: SelectedTicketGateMutation,
    run: impl FnOnce() -> T,
) -> (T, usize) {
    SELECTED_TICKET_GATE_MUTATION.with(|cell| {
        assert_eq!(cell.replace(mutation), SelectedTicketGateMutation::Exact);
    });
    SELECTED_TICKET_GATE_MUTATION_APPLIED.with(|cell| cell.set(0));
    let result = run();
    SELECTED_TICKET_GATE_MUTATION.with(|cell| cell.set(SelectedTicketGateMutation::Exact));
    let count = SELECTED_TICKET_GATE_MUTATION_APPLIED.with(std::cell::Cell::get);
    (result, count)
}

#[cfg(test)]
thread_local! {
    pub(super) static RECURSIVE_POSITION_UNIT_CALLS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static TRAP_CALLER_PROTOCOL_MUTATION: std::cell::Cell<TrapCallerProtocolMutation> =
        const { std::cell::Cell::new(TrapCallerProtocolMutation::Exact) };
}

#[cfg(test)]
thread_local! {
    /// **`RT-DECL-CLOSURE-PORT` `D5` — every declaration-owned unit call this
    /// thread actually emitted**, as `(reference occurrence, target origin,
    /// emitted callee)`.
    ///
    /// ⛔ Appended at the emission site from the emitted `Inst` itself. Its
    /// point is to be an authority *independent of* `declaration_calls`, so a
    /// control can compare the planner-resolved target against what was really
    /// called. ⚠ It accumulates across a thread, so read it through
    /// [`d5_emitted_declaration_calls`] after
    /// [`reset_d5_emitted_declaration_calls`] — a bare read attributes an
    /// earlier compile's calls to the current one.
    /// **`RT-DECL-CLOSURE-PORT` `D5`** — the causal controls on the checked-call
    /// closeout. Each defeats exactly one of the three things the closeout
    /// claims: that every lawful emission is recorded, that no template records
    /// twice, and that the recorded callee is the one actually emitted.
    static D5_CLOSEOUT_MUTATION: std::cell::Cell<D5CloseoutMutation> =
        const { std::cell::Cell::new(D5CloseoutMutation::Exact) };
    static D5_EMITTED_DECLARATION_CALLS: std::cell::RefCell<
        Vec<(StaticOriginId, StaticOriginId, cranelift_codegen::ir::FuncRef)>,
    > = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
pub(super) fn recursive_position_unit_calls() -> usize {
    RECURSIVE_POSITION_UNIT_CALLS.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn with_d5_closeout_mutation<T>(
    mutation: D5CloseoutMutation,
    body: impl FnOnce() -> T,
) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            D5_CLOSEOUT_MUTATION.with(|cell| cell.set(D5CloseoutMutation::Exact));
        }
    }
    D5_CLOSEOUT_MUTATION.with(|cell| cell.set(mutation));
    let _restore = Restore;
    body()
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn reset_d5_emitted_declaration_calls() {
    D5_EMITTED_DECLARATION_CALLS.with(|calls| calls.borrow_mut().clear());
}

#[cfg(test)]
pub(in crate::cranelift_backend) fn d5_emitted_declaration_calls()
-> Vec<(StaticOriginId, StaticOriginId, cranelift_codegen::ir::FuncRef)> {
    D5_EMITTED_DECLARATION_CALLS.with(|calls| calls.borrow().clone())
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
pub(super) fn set_trap_caller_protocol_mutation(mutation: TrapCallerProtocolMutation) {
    TRAP_CALLER_PROTOCOL_MUTATION.with(|cell| cell.set(mutation));
}

impl<'a> Lowering<'a> {
        pub(super) fn call_static_worker(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            worker: &StaticWorkerBinding,
            args: &[RuntimeExpr],
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            // Explicit arguments in source order: argument `i` is child `1 + i` of
            // the `Call` occurrence, the callee being child `0`.
            //
            // ⛔ **This is the direct descent's argument phase and only its own.**
            // `D8e`'s source-machine consumer evaluates its arguments under the
            // machine's control and phase instead, and enters at
            // [`Self::call_static_worker_with_inputs`] below. The two share every
            // line after this point, which is the whole reason the split is here and
            // not lower: captures, the route's suffix, the route's table and the
            // emitted call are one assembly with one owner.
            // `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — the VISITED argument origins,
            // recorded as this descent walks them rather than re-derived later.
            //
            // The fusion seam below compares them against the claim's ordered
            // parameter projection. Recomputing the children there would be a source
            // walk in lowering, which `evt_5edhqyyhw4585` forbids; recording what
            // was actually visited is a different fact and is the one the equality
            // is about.
            let mut visited = Vec::with_capacity(args.len());
            let inputs = args
                .iter()
                .enumerate()
                .map(|(position, argument)| {
                    let argument = self.child_occurrence(parent, 1 + position, argument)?;
                    visited.push(argument.static_origin);
                    self.lower_expr(builder, argument, env)
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.call_static_worker_with_inputs(builder, worker, inputs, static_origin, Some(&visited))
                // `D8j` — direct descent DISCARDS the emission handle. It is not a
                // composed consumption and has no causal obligation to answer for;
                // dropping the handle here is that statement, made where the
                // decision belongs.
                .map(StaticWorkerCallOutcome::into_operand)
        }
}

impl<'a> Lowering<'a> {
        /// Consume the compiler-private checked-IH use kind at a static-worker
        /// edge.
        ///
        /// This match is intentionally exhaustive with no fallback. Adding a
        /// checked-IH use kind makes native lowering fail to compile until its
        /// representation is decided. The kind never enters the emitted value.
        pub(super) fn materialize_checked_ih_static_worker_application(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            pending: PendingCheckedIhCall,
            disposition: CheckedApplicationDisposition,
            worker: &StaticWorkerBinding,
        ) -> Result<Option<CheckedIhCapturedEnvironment>, CraneliftBackendError> {
            if disposition != CheckedApplicationDisposition::ConsumedHere {
                return Ok(None);
            }
            let plan = self.oriented_subcontinuation_plan.as_ref().ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "CheckedIhFunctionalRepresentation",
                    "a consumed checked-IH application has no oriented plan",
                )
            })?;
            let call = plan
                .computational_ih_call(pending.call_template_id)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhFunctionalRepresentation",
                        "a consumed checked-IH application has no checked call template",
                    )
                })?;
            plan.computational_ih_slot(call.slot_template_id)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "CheckedIhFunctionalRepresentation",
                        "a consumed checked-IH application names a slot the plan does not hold",
                    )
                })?;

            match pending.kind {
                crate::CheckedComputationalIHInvocationKind::OrdinaryApplication => {
                    // A bare computational-IH variable reaches the ordinary
                    // erasure route as a zero-operand application. When its
                    // planner-selected worker is functional, that exact
                    // checked disagreement is the defunctionalization seam,
                    // not permission to weaken the worker's arity gate.
                    if call.arity == 0 && worker.declared_arity == 1 {
                        if let Some(seat) = self.defining_emission_owner.and_then(|owner|
                            self.static_transition_plan.recursive_ih_force_site_seat(
                                owner, pending.invocation_origin,
                            )) {
                            debug_assert_eq!(worker.closure_origin, seat);
                        }
                        self.emit_checked_ih_captured_environment(builder, worker)
                            .map(Some)
                    } else {
                        Ok(None)
                    }
                }
                crate::CheckedComputationalIHInvocationKind::CheckedHostComputationTail => {
                    if call.arity == 0 && worker.declared_arity == 1 {
                        self.emit_checked_ih_captured_environment(builder, worker)
                            .map(Some)
                    } else {
                        Ok(None)
                    }
                }
                crate::CheckedComputationalIHInvocationKind::CheckedHostVisContinuation => {
                    Ok(None)
                }
            }
        }

        /// **The route-selected static-worker emitter, from evaluated arguments
        /// onward.** Shared verbatim by the direct descent and by `D8e`'s
        /// source-machine consumer; neither reassembles any part of it.
        pub(super) fn call_static_worker_with_inputs(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            worker: &StaticWorkerBinding,
            mut inputs: Vec<LoweringOperand>,
            static_origin: StaticOriginId,
            // `D3` — the argument origins this call's own descent VISITED, in source
            // order. `None` from a consumer that evaluates arguments under another
            // control and cannot report them; the fusion seam then refuses rather
            // than skipping its equality.
            visited_arguments: Option<&[StaticOriginId]>,
        ) -> Result<StaticWorkerCallOutcome, CraneliftBackendError> {
            // ---- `RT-LEXICAL-R3-FUSION-EMITTER` `D3` — THE FUSED INVOCATION, at
            // ---- the exact checked consuming call. Architect `evt_5edhqyyhw4585`.
            //
            // Seated at the shared seam both static-worker consumers pass through,
            // not at the direct descent above. This node has paid four times for an
            // instrument placed at one consumer while another reached the same
            // machinery by a different route.
            //
            // ⛔ Selected ONLY by `claim.consuming_call == static_origin`. Every
            // other equality below is a closure check after selection.
            if let Some(realized) = self.dispatch_fused_consuming_call(
                builder,
                worker,
                &inputs,
                static_origin,
                visited_arguments,
            )? {
                return Ok(realized);
            }
            // `D2b` OBSERVATION ONLY, at the seam BOTH consumers share -- the direct
            // descent and the source-machine consumer. Recording at one caller
            // would miss whichever path a fixture happens to take, which is exactly
            // how a "no worker call" reading can be an instrument gap rather than a
            // fact about the program.
            #[cfg(test)]
            crate::cranelift_backend::lowering::lrc_d2b_record_worker_call(static_origin);
            // ⛔ Arity is checked HERE, not in either caller. The explicit-argument
            // run is exactly `inputs` at entry -- captures are appended below -- so
            // this is the one place both consumers can be held to the declared
            // arity without either restating it.
            let supplied = u32::try_from(inputs.len())
                .map_err(|_| unsupported(LoweringCause::Capacity, "Call", "call argument count exceeds addressable range"))?;
            if supplied != worker.declared_arity {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "Call",
                    format!(
                        "static worker expects {} arguments but call provides {supplied}",
                        worker.declared_arity
                    ),
                ));
            }

            // Stored captures follow, unchanged. A carried capture stays carried:
            // there is deliberately no conversion on this edge, which is the whole
            // reason the binding holds operands rather than templates.
            inputs.extend(worker.captures.iter().cloned());

            // `RT-DECL-CLOSURE-PORT` `D5a` -- the generated-context capture suffix.
            //
            // ⭐ The prefix above is untouched, which is the point: the raw worker's
            // operand run is exactly what it always was, and a context call is that
            // run plus the enclosing specialization's continuation inputs. That is
            // why "keep raw fn2's ABI unchanged" and "carry the inputs across the
            // worker execution" are not in tension -- one is a prefix of the other.
            //
            // ⛔ Guarded on the exact body origin. A suffix appended to some other
            // worker call would be an arity error against a frame that might be
            // large enough to absorb it silently.
            // `D5a` checkpoint 4 step 3 -- the raw run, captured before the suffix
            // so the two are separable in the event log below. ⭐ "No suffix" and
            // "a suffix of length zero" are different facts and one total cannot
            // tell them apart.
            #[cfg(test)]
            let raw_operands = inputs.len();
            // ⭐ **`RT-CONTSRC-PRODUCER-LOCAL` `D6b` — THE ROUTE IS CONSUMED HERE,
            // and it decides BOTH halves of the call: the operand run and the
            // callee.** The two must be decided by one fact, because they are one
            // contract -- a generated context's ABI has a capture run the raw body
            // does not, so appending the suffix to a raw target, or omitting it from
            // a context target, is an arity disagreement against a frame that may be
            // large enough to absorb it silently.
            //
            // ⛔ The pre-`D6b` reading -- "append iff
            // `generated_context_captures.worker_body_origin == worker.body_origin`"
            // -- is *blind by construction* now that `D6a` binds two workers over
            // one body origin. It answers the same for the induction hypothesis and
            // for the selected recursive argument, which are exactly the two the
            // suffix must separate. The body-origin equality is retained below, but
            // demoted to a consistency check on the route's own choice.
            match worker.route {
                StaticWorkerCallRoute::GeneratedContext => {
                    // The enclosing specialization's continuation inputs, carried
                    // across this worker execution. Absent is a hard stop: a
                    // context-routed call with no suffix to append means the
                    // binding named a context this frame never stashed operands
                    // for, and calling it would underflow the context's ABI.
                    let extra = self
                        .function_local
                        .generated_context_captures
                        .as_ref()
                        .ok_or_else(|| {
                            unsupported(LoweringCause::PlannerInvariant,
                                "Call",
                                format!(
                                    "a static worker binding for body origin {:?} is routed to a \
                                     generated context, but this frame stashed no continuation-input \
                                     suffix for any body",
                                    worker.body_origin
                                ),
                            )
                        })?;
                    if extra.worker_body_origin != worker.body_origin {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "Call",
                            format!(
                                "a context-routed static worker binding names body origin {:?}, but \
                                 the stashed continuation-input suffix belongs to body {:?}",
                                worker.body_origin, extra.worker_body_origin
                            ),
                        ));
                    }
                    // `D8g` — WITHHOLD THE SUFFIX, under test only. The sole
                    // producer of the generated-context capture run is withheld and
                    // the raw run and the call itself stay exact, so the difference
                    // this isolates is the suffix and nothing else.
                    #[cfg(test)]
                    let withhold = crate::cranelift_backend::lowering::d8g_mutation()
                        == crate::cranelift_backend::lowering::D8gMutation::WithholdContextSuffix;
                    #[cfg(not(test))]
                    let withhold = false;
                    if withhold {
                        #[cfg(test)]
                        crate::cranelift_backend::lowering::record_d8g_mutation_application();
                    } else {
                        inputs.extend(extra.operands.iter().cloned());
                    }
                }
                StaticWorkerCallRoute::RawWorker => {
                    // ⛔ Appends NOTHING, unconditionally -- not even when this
                    // frame does hold a suffix for this very body origin, which is
                    // precisely the `D6a` case where the induction hypothesis
                    // beside this binding is context-routed over the same body.
                    // "No suffix" and "a suffix of length zero" stay different
                    // facts, and this arm is the first.
                }
            }

            // Resolve the exact target FIRST. The mutation below perturbs only what
            // the consumer is handed, never what the binding named.
            //
            // `D6b` -- from the route's OWN table. In a retargeted specialization
            // `worker_calls[body]` is the generated context and the raw callee
            // survives only in `raw_worker_calls`; taking whichever entry exists is
            // the inference `D6a` made impossible.
            // `D8g` — WRONG TABLE, under test only. Each route reads the other's
            // table. The call key, the binding, the route field and the operand run
            // are all untouched; only which table answers moves, which is the one
            // producer input the table-choice relation is about.
            #[cfg(test)]
            let swap_tables = if crate::cranelift_backend::lowering::d8g_mutation()
                == crate::cranelift_backend::lowering::D8gMutation::WrongTable
            {
                crate::cranelift_backend::lowering::record_d8g_mutation_application();
                true
            } else {
                false
            };
            #[cfg(not(test))]
            let swap_tables = false;
            let (table, table_name) = match (worker.route, swap_tables) {
                (StaticWorkerCallRoute::GeneratedContext, false)
                | (StaticWorkerCallRoute::RawWorker, true) => {
                    (&self.function_local.worker_calls, "worker_calls")
                }
                (StaticWorkerCallRoute::RawWorker, false)
                | (StaticWorkerCallRoute::GeneratedContext, true) => {
                    (&self.function_local.raw_worker_calls, "raw_worker_calls")
                }
            };
            let exact = table.get(&worker.body_origin).cloned().ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "Call",
                    format!(
                        "no {table_name} target for body origin {:?} was declared into this \
                             function, so the {:?} route has no callee. ⛔ This never falls back to \
                             the other route's table: a raw call answered by a generated context \
                             would underflow that context's capture run, and a context call answered \
                             by the raw body would drop the continuation inputs the context exists \
                             to carry",
                        worker.body_origin, worker.route
                    ),
                )
            })?;
            // `D8g` — the emitted callee identity, captured where the table
            // answered. The FuncRef, not the origin: the two routes share a worker
            // body origin by design, so only this separates them.
            #[cfg(test)]
            let emitted_callee = {
                use cranelift_codegen::entity::EntityRef;
                exact.function.index() as u32
            };

            // `AC-5` clause (b): the redirect selects a **distinct** target by
            // `AC-6`'s definition of same-shape -- **same declared arity and same
            // capture count** -- and by nothing else.
            //
            // Selecting on `origin != body_origin` would establish only
            // difference. The target map is populated from every projected
            // emittable unit, so over a heterogeneous fixture that picks an
            // arbitrary unrelated unit and the red proves nothing about the origin
            // check. Requiring full header/slot/offset equality is the opposite
            // error: it over-constrains past the shape `AC-6` actually names.
            //
            // No candidate is a loud failure, never a fall back to exact: a silent
            // fallback would make this control vacuously green.
            // `D6b` -- the redirect searches the SAME table the exact resolution
            // used. Searching `worker_calls` while the exact answer came from
            // `raw_worker_calls` would make the mutation a route swap rather than
            // the same-shape redirect `AC-5` names, and the resulting red would be
            // attributable to the wrong mechanism.
            #[cfg(test)]
            let target = if STATIC_WORKER_MUTATION.with(std::cell::Cell::get)
                == StaticWorkerMutation::RedirectResolvedWorkerTarget
            {
                table
                    .iter()
                    .find(|(origin, call)| {
                        **origin != worker.body_origin
                            && call.header.parameters == exact.header.parameters
                            && call.header.captures == exact.header.captures
                    })
                    .map(|(_, call)| call.clone())
                    .ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant,
                            "StaticWorkerMutation",
                            "the AC-5 redirect found no DISTINCT target of the same declared arity \
                             and capture count; it never falls back to exact, because a fallback \
                             would make this control vacuously green. Clause (c): run this switch \
                             on the two-same-shape-worker program only",
                        )
                    })?
            } else {
                exact
            };
            #[cfg(not(test))]
            let target = exact;

            if target.origin != worker.body_origin {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "Call",
                    format!(
                        "worker call target carries origin {:?} but the binding names body origin \
                         {:?}",
                        target.origin, worker.body_origin
                    ),
                ));
            }

            // Issue only after the selected route has resolved and passed its
            // body check. This authenticates the selected direct worker call;
            // it does not claim to capture a separate copied pending value.
            let ticket = self.issue_selected_call_ticket(builder, &target)?;
            let emitted = self.with_grafted_spine_call_source(static_origin, |this| {
                this.call_declared_unit_target(
                    builder,
                    target,
                    &inputs,
                    Some(ticket),
                    #[cfg(test)]
                    None,
                )
            })?;
            // `D5a` -- the emission half of the marker's ordered log. ⛔ Recorded
            // AFTER the instruction exists, so "consumed before emitted" is a fact
            // about the log's order rather than about where the line was written.
            #[cfg(test)]
            record_d5a_marker_event(D5aMarkerEvent::WorkerCallEmitted {
                body_origin: worker.body_origin,
                raw_operands,
                supplied_operands: inputs.len(),
                route: worker.route,
            });
            // `D8g` — the same instant, recorded with the facts a keyed relation
            // needs: which body is emitting, which call occurrence, the decoded raw
            // callee, its declared contract, the route that chose the table, the run
            // the instruction carried, and whether the binding answers for a
            // composed causal obligation.
            //
            // ⛔ This is the ONE emitter the functionized and composed populations
            // share. Recording here is what lets `D8g` relate two different programs
            // at one seat rather than compare two logs that merely look alike.
            #[cfg(test)]
            crate::cranelift_backend::lowering::record_d8g_emission(
                crate::cranelift_backend::lowering::D8gEmission {
                    function: self.defining_function_id,
                    call_origin: static_origin,
                    target_body_origin: worker.body_origin,
                    declared_arity: worker.declared_arity,
                    captures: worker.captures.len(),
                    route: worker.route,
                    raw_operands,
                    supplied_operands: inputs.len(),
                    composed_discharge: worker.composed_continuation_authority().is_ok(),
                    emitted_callee,
                },
            );
            // `D8j` — the instruction is HANDED BACK, not recorded. Which consumer
            // may answer for a causal obligation with it is the caller's question,
            // and both this emitter's callers reach here.
            // ⭐ The operand run is reported from the vector that was just written,
            // read adjacent to the call that consumed it. ⛔ Not recomputed from the
            // binding's declared arity and captures: that is the quantity
            // verification 4b compares this against, and deriving both from one
            // source would make the comparison an identity.
            let emission = StaticWorkerEmission {
                inst: emitted.1,
                supplied_operands: inputs.len(),
            };
            // `D8j` verification 4b's discriminator, applied AFTER the real vector
            // was assembled and emitted. ⛔ It moves the EVIDENCE about the run, not
            // the run: the call that was written is unchanged, and every other input
            // to the verifier stays exact.
            #[cfg(test)]
            let emission = if d8j_mutation() == D8jMutation::SupplyOperandCountDisagreesWithTarget {
                StaticWorkerEmission {
                    supplied_operands: emission.supplied_operands.saturating_add(1),
                    ..emission
                }
            } else {
                emission
            };
            Ok(StaticWorkerCallOutcome::Emitted(emitted.0, emission))
        }
}

impl<'a> Lowering<'a> {
        /// **`D7` -- THE PRE-EMISSION CAPTURE-CONTRACT GATE for a retained callable
        /// whose environment is mixed-phase.**
        ///
        /// ⭐⭐ **Membership in `worker_templates` is necessary and INSUFFICIENT, and
        /// that is the whole reason this exists.** The measured stop that opened this
        /// checkpoint had a template for its body origin and still could not be
        /// represented; "the planner knows this closure" answers *whether* a contract
        /// was issued, never *what it says*. A capsule that closes over a carried
        /// word commits the callee to reading that word out of an activation-frame
        /// slot at an exact ordinal, so every one of those facts is checked **before
        /// any function definition or object emission**, not discovered when the
        /// callee loads the wrong offset.
        ///
        /// ⛔ **No policy is invented here.** The expected capture slot is projected
        /// from [`expected_capture_slot`], the same authority that laid the
        /// descriptor, so carrier, ownership, storage owner, width, alignment and
        /// ordinal are compared against the planner's own answer rather than against
        /// a second copy of the rule that could drift from it.
        ///
        /// The one fact this layer adds is **phase admissibility**, which the ABI
        /// plane cannot state because it has no operands: a `Carried` capture is an
        /// invocation-time SSA word, so it is lawful only in a slot the **activation
        /// frame** owns. `ArtifactStatic` material is minted before execution begins
        /// -- a seed capture's lane -- and no word this activation computes can be
        /// that, so a carried capture in a seed slot is refused rather than stored.
        pub(super) fn validate_retained_callable_capture_contract(
            &self,
            closure_origin: StaticOriginId,
            body_origin: StaticOriginId,
            provenance: AbiCaptureProvenance,
            declared_arity: usize,
            captures: &[LoweringOperand],
        ) -> Result<(), CraneliftBackendError> {
            // 1. Exactly one planner-issued template for this exact body.
            //
            // ⭐ Uniqueness is upstream and structural: `worker_templates` is keyed
            // by body origin, and the population walk that fills it already refuses
            // when "two emittable units claim the same body origin". So the only
            // failure this lookup can still see is OMISSION -- which is the half a
            // keyed map cannot make unrepresentable.
            let target = self
                .function_local
                .worker_templates
                .get(&body_origin)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "RetainedCallableCaptureContract",
                        format!(
                            "a mixed-phase retained callable at {closure_origin:?} has no planner-issued \
                             worker template for body origin {body_origin:?} in this function"
                        ),
                    )
                })?;

            // 2. The record is keyed by the callable SOURCE BODY, so a disagreement
            //    here is a wrong-body contract rather than a lookup miss.
            if target.call_site_origin != body_origin {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "RetainedCallableCaptureContract",
                    format!(
                        "the worker template reached for body origin {body_origin:?} is keyed by \
                         source body {:?}",
                        target.call_site_origin
                    ),
                ));
            }

            // 3. Declared arity and capture count, against the descriptor header.
            if target.header.parameters as usize != declared_arity {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "RetainedCallableCaptureContract",
                    format!(
                        "worker descriptor declares {} parameters but the retained callable declares \
                         {declared_arity}",
                        target.header.parameters
                    ),
                ));
            }
            if target.header.captures as usize != captures.len() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "RetainedCallableCaptureContract",
                    format!(
                        "worker descriptor declares {} captures but {} were projected from the \
                         retained definition",
                        target.header.captures,
                        captures.len()
                    ),
                ));
            }

            // 4. The ORDERED capture run, taken in slot order. Its length must agree
            //    with the header independently -- the header and the slot run are two
            //    recorded facts, and a gate that trusted one to speak for the other
            //    would be blind to exactly the descriptor it exists to reject.
            let capture_slots = target
                .slots
                .iter()
                .filter(|slot| slot.kind == AbiSlotKind::Capture)
                .collect::<Vec<_>>();
            if capture_slots.len() != captures.len() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "RetainedCallableCaptureContract",
                    format!(
                        "worker descriptor's slot run declares {} capture slots against a header of \
                         {} and {} projected captures",
                        capture_slots.len(),
                        target.header.captures,
                        captures.len()
                    ),
                ));
            }

            for (position, (slot, capture)) in capture_slots.iter().zip(captures).enumerate() {
                let ordinal = u32::try_from(position).map_err(|_| {
                    unsupported(LoweringCause::Capacity,
                        "RetainedCallableCaptureContract",
                        "retained callable capture count exceeds addressable range",
                    )
                })?;
                // 5. Phase admissibility, then ordinal/provenance/owner/lifetime in
                //    ONE comparison
                //    against the planner's own projection. ⛔ Comparing field by
                //    field here would let a field added to `AbiSlot` later go
                //    unchecked; whole-slot equality cannot.
                //
                //    Ordinal density falls out of this rather than needing its own
                //    pass: slot *i* of the capture run must carry ordinal *i*, so a
                //    duplicated, permuted or gapped ordinal fails here.
                //    ⚠ **The phase check runs FIRST, and the order is load-bearing
                //    rather than stylistic.** Behind the whole-slot equality below
                //    it would be DEAD for the only provenance production calls this
                //    with: equality already forces a lexical capture's slot to be
                //    `ValueWord`, whose storage owner is the activation frame, so no
                //    descriptor could ever reach the phase arm. Asking whether the
                //    refusal could be provoked at all is what surfaced that -- a
                //    guard nothing can trip is not a guard.
                match capture {
                    // A compile-time template is lawful in any capture slot: it is
                    // read where the descriptor says, whatever owns that storage.
                    LoweringOperand::Specialized(_) => {}
                    // ⛔ An invocation-time word cannot inhabit storage minted
                    // before execution began, nor the persistent store.
                    LoweringOperand::Carried(_) => {
                        if slot.storage_owner != AbiStorageOwner::ActivationFrame {
                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                "RetainedCallableCaptureContract",
                                format!(
                                    "capture {position} of the retained callable at \
                                     {closure_origin:?} arrived carried, but its slot's storage is \
                                     owned by {:?} -- an invocation-time word cannot inhabit storage \
                                     that outlives the activation that computes it",
                                    slot.storage_owner
                                ),
                            ));
                        }
                    }
                    LoweringOperand::Residual(_) => {
                        if slot.storage_owner != AbiStorageOwner::ActivationFrame {
                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                "RetainedCallableCaptureContract",
                                format!(
                                    "capture {position} of the retained callable at \
                                     {closure_origin:?} arrived as R, but its slot storage belongs to {:?}",
                                    slot.storage_owner,
                                ),
                            ));
                        }
                    }
                }
                let expected = expected_capture_slot(provenance, ordinal);
                if **slot != expected {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "RetainedCallableCaptureContract",
                        format!(
                            "capture {position} of the retained callable at {closure_origin:?} \
                             declares slot {slot:?} but its {provenance:?} provenance projects \
                             {expected:?}"
                        ),
                    ));
                }
            }
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// The ordinary Parameter run of the unit an exact selection binds:
        /// the bound context's Parameter header minus the worker captures its
        /// wrapped residual supplies. None when no context binds it or when a
        /// labelled selection has no single context.
        pub(super) fn recursive_unit_ordinary_arity(
            &self,
            selection: Option<RecursiveUnitBodySelection>,
            coordinates: CarriedInvocationCoordinates,
        ) -> Result<Option<usize>, CraneliftBackendError> {
            let body = match selection {
                Some(RecursiveUnitBodySelection::Exact(body))
                | Some(RecursiveUnitBodySelection::ResidualExact { body, .. }) => body,
                _ => return Ok(None),
            };
            let Some(context) = self.static_transition_plan.carried_invocation_context_in(
                self.defining_emission_owner,
                coordinates.continuation_origin,
                coordinates.recursive_position,
                body,
            )? else {
                return Ok(None);
            };
            let view = self.static_transition_plan.continuation_contexts()?
                .into_iter()
                .find(|candidate| candidate.id() == context)
                .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    "the bound generated context has no projected view",
                ))?;
            let worker = self.static_transition_plan
                .recursive_residual_for_bound_context(context)?
                .filter(|entry| entry.wrapped())
                .map(|entry| entry.worker_captures as usize)
                .unwrap_or(0);
            Ok(Some((view.header().parameters as usize).saturating_sub(worker)))
        }

        /// Select only from the gate's closed interned specialization set.
        /// Arguments are prepared inside the selected arm, so an unselected
        /// body never claims a call or transfers its operands.
        pub(super) fn call_selected_recursive_position_unit<F>(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            selection: RecursiveUnitBodySelection,
            coordinates: Option<CarriedInvocationCoordinates>,
            carried_base: Option<CarriedResidualWord>,
            mut build_inputs: F,
        ) -> Result<LoweringOperand, CraneliftBackendError>
        where
            F: FnMut(&mut Self, &mut FunctionBuilder<'_>, StaticOriginId)
                -> Result<Vec<LoweringOperand>, CraneliftBackendError>,
        {
            self.select_recursive_position_unit(builder, selection, coordinates, carried_base,
                |this, builder, body, base| {
                    let inputs = build_inputs(this, builder, body)?;
                    this.call_declared_recursive_position_unit(
                        builder, body, &inputs, coordinates, base,
                    )
                })
        }

        /// This slot-residual switch selects an exact worker body. A separate
        /// issued-set transport switch also selects by its source slot label.
        /// Neither switch issues a transport/materialization edge.
        pub(super) fn select_recursive_position_unit<F>(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            selection: RecursiveUnitBodySelection,
            coordinates: Option<CarriedInvocationCoordinates>,
            carried_base: Option<CarriedResidualWord>,
            mut arm: F,
        ) -> Result<LoweringOperand, CraneliftBackendError>
        where
            F: FnMut(&mut Self, &mut FunctionBuilder<'_>, StaticOriginId,
                     Option<CarriedResidualWord>) -> Result<LoweringOperand, CraneliftBackendError>,
        {
            // Every caller of this shared selector, including source-machine
            // forces and direct/composed call routes, must check the K observed
            // when the residual was selected before invoking any arm.
            selection.require_trivial_residual_continuation()?;
            let RecursiveUnitBodySelection::Labelled {
                eliminator, constructor, position, ..
            } = selection else {
                let body = match selection {
                    RecursiveUnitBodySelection::Exact(body)
                    | RecursiveUnitBodySelection::ResidualExact { body, .. } => body,
                    RecursiveUnitBodySelection::Labelled { .. } => unreachable!(),
                };
                return arm(self, builder, body, carried_base);
            };
            let coordinates = coordinates.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "a labelled pending-Let invocation has no coordinates for its retarget"))?;
            let word = carried_base.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                "RecursiveResidual", "a labelled recursive invocation has no carried residual base",
            ))?;
            let slot = self.static_transition_plan.recursive_carrier_slot(
                eliminator, constructor, position,
            )?.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a labelled invocation has no planner slot"))?.clone();
            let candidates = slot.flow.clone();
            let ordinal = self.residual_label_ordinal(builder, word, &slot)?;
            // The labels that keep an arm, and the arm of each.
            let mut labels = Vec::with_capacity(candidates.len());
            let mut arms = Vec::with_capacity(candidates.len());
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            let mut entered = LabelledDispatchObservation::of(&builder.func.name, candidates.len());
            for (index, candidate) in candidates.iter().enumerate() {
                let variant = slot.variant(*candidate)?.clone();
                let label = u32::try_from(index).map_err(|_| unsupported(LoweringCause::Capacity,
                    "RecursiveResidual", "a candidate label exceeds the carrier ABI",
                ))?;
                if variant.label != Some(label) {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a labelled candidate changed its issued label"));
                }
                let disposition = match variant.schema {
                    RecursiveCarrierMemberSchema::Residual => Some(self.static_transition_plan
                        .recursive_residual_for_specialization(*candidate)?
                        .filter(|entry| entry.wrapped() && entry.label == Some(label))
                        .cloned().ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                            "RecursiveResidual", "a residual candidate has no matching capture disposition",
                        ))?),
                    RecursiveCarrierMemberSchema::Boxed => {
                        if self.static_transition_plan.recursive_residual_for_specialization(*candidate)?
                            .is_some() {
                            return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a boxed candidate gained a residual disposition"));
                        }
                        None
                    }
                };
                let body = self.static_transition_plan.continuation_units()?.into_iter()
                    .find(|unit| unit.id() == *candidate)
                    .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a labelled candidate has no worker unit"))?
                    .worker_body_origin();
                // The label stays a number of the whole slot: one copy may
                // store it and another read it. Which labels an arm can serve
                // is a fact about the copy being defined.
                let judged = self.labelled_arm(&slot, label, body, coordinates)?;
                if judged == LabelledArm::OnlyRefuses {
                    continue;
                }
                labels.push(label);
                arms.push((disposition, body, judged));
            }
            let answer = self.emit_labelled_switch(builder, ordinal, &labels, |this, builder, index| {
                let (disposition, body, _) = &arms[index];
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                entered.enter(arms[index].2, disposition.as_ref().and_then(|own| own.label));
                if let Some(disposition) = disposition.as_ref() {
                    let _ = this.assert_recursive_carrier_variant(builder, word, disposition)?;
                } else {
                    if word.slot() != RecursiveCarrierSlotKey::of(&slot) {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a boxed candidate has a foreign slot key"));
                    }
                    let _ = this.decode_residual_child(builder, word)?;
                }
                let returned = arm(this, builder, *body, Some(word))?;
                match returned {
                    LoweringOperand::Carried(k) => Ok(k),
                    // A Tail pass-through contributes its Child K, not the R.
                    LoweringOperand::Residual(residual) =>
                        this.decode_residual_child(builder, residual),
                    LoweringOperand::Specialized(_) => Err(unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual", "a labelled unit returned a specialized value across its ABI",
                    )),
                }
            })?;
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            entered.record();
            Ok(answer)
        }

        /// **The one labelled switch** (Architect `evt_4makn5994pwaa`: one
        /// switch emitter, no parallel switch). `ordinal` is an issued label
        /// already read from its carrier; arm `index` runs only when the label
        /// equals `labels[index]`, and its answer joins in the value plane. A
        /// label that is not listed returns the trap word. Both the
        /// recursive-position residual select, which lists the labels its copy
        /// can serve, and the closure-argument flow select, which lists them
        /// all, emit through it.
        pub(super) fn emit_labelled_switch<F>(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            ordinal: cranelift_codegen::ir::Value,
            labels: &[u32],
            mut arm: F,
        ) -> Result<LoweringOperand, CraneliftBackendError>
        where
            F: FnMut(&mut Self, &mut FunctionBuilder<'_>, usize)
                -> Result<CarriedBoundaryWord, CraneliftBackendError>,
        {
            let join = builder.create_block();
            let CarriedBlockParam::Value(joined) = append_carried_block_param(
                builder, join, Representation::Value,
            ) else { unreachable!("labelled answer joins in the value plane") };
            for (index, &label) in labels.iter().enumerate() {
                let selected = builder.create_block();
                let next = builder.create_block();
                let matched = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal, ordinal,
                    i64::from(label),
                );
                builder.ins().brif(matched, selected, &[], next, &[]);
                builder.switch_to_block(selected);
                #[cfg(any(test, feature = "px8-ds-test-support"))]
                note_compared_label(builder.func, matched);
                let answer = arm(self, builder, index)?;
                builder.ins().jump(join, &[answer.word.into()]);
                builder.switch_to_block(next);
            }
            let refused = builder.ins().iconst(types::I64, -1);
            builder.ins().return_(&[refused]);
            builder.switch_to_block(join);
            Ok(LoweringOperand::Carried(joined))
        }

        /// Select exactly one planner-issued environment transport by the PX8
        /// slot residual's label. The issued set binds members, but the slot
        /// supplies their runtime labels; an unhandled label traps.
        pub(super) fn select_checked_ih_transport_alternative<F>(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            set: &ProducerAlternativeSet,
            members: &[CheckedIhEnvironmentTransport],
            residual: CarriedResidualWord,
            mut arm: F,
        ) -> Result<SelectedCheckedIhTransportExit, CraneliftBackendError>
        where
            F: FnMut(&mut Self, &mut FunctionBuilder<'_>, &CheckedIhEnvironmentTransport)
                -> Result<SelectedCheckedIhTransportExit, CraneliftBackendError>,
        {
            if members.len() != set.members.len() || members.iter().zip(&set.members).any(
                |(transport, member)| transport.source_call_identity() != member
            ) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ProducerAlternativeSet",
                    "a checked-IH transport switch differs from its issued member order",
                ));
            }
            let first = members.first().ok_or_else(|| unsupported(
                LoweringCause::PlannerInvariant, "ProducerAlternativeSet",
                "an alternative transport force has no members",
            ))?;
            let slot = self.static_transition_plan
                .recursive_carrier_for_specialization(first.source_specialization())?
                .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                    "ProducerAlternativeSet", "an alternative transport source has no issued slot"))?
                .clone();
            if residual.slot() != RecursiveCarrierSlotKey::of(&slot) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ProducerAlternativeSet", "an alternative transport force names a foreign slot"));
            }
            let ordinal = self.residual_label_ordinal(builder, residual, &slot)?;
            let mut labels = BTreeSet::new();
            let mut joined_routing: Option<(SourceComputationalAnswerRoute, EliminatorRole)> = None;
            let mut join: Option<(Block, CarriedBoundaryWord)> = None;
            let mut completed = None;
            for transport in members {
                let source = transport.source_specialization();
                if self.static_transition_plan.recursive_carrier_for_specialization(source)?
                    .map(RecursiveCarrierSlotKey::of) != Some(RecursiveCarrierSlotKey::of(&slot))
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ProducerAlternativeSet", "alternative transport members name different slots"));
                }
                let label = slot.variant(source)?.label.ok_or_else(|| unsupported(
                    LoweringCause::PlannerInvariant, "ProducerAlternativeSet",
                    "an alternative transport member has no slot label",
                ))?;
                if !labels.insert(label) {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ProducerAlternativeSet", "two alternative transport members share one slot label"));
                }
                let disposition = self.static_transition_plan
                    .recursive_residual_for_specialization(source)?
                    .filter(|entry| entry.wrapped() && entry.label == Some(label))
                    .cloned()
                    .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "ProducerAlternativeSet",
                        "an alternative transport member has no wrapped disposition for its slot label",
                    ))?;
                let selected = builder.create_block();
                let next = builder.create_block();
                let matched = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    ordinal, i64::from(label),
                );
                builder.ins().brif(matched, selected, &[], next, &[]);
                builder.switch_to_block(selected);
                let _ = self.assert_recursive_carrier_variant(builder, residual, &disposition)?;
                let _ = self.checked_ih_transport_child(
                    builder, LoweringOperand::Residual(residual), transport,
                )?;
                match arm(self, builder, transport)? {
                    SelectedCheckedIhTransportExit::Value(answer) => {
                        // A value join is a meet: all arriving arms agree on route and role.
                        let routing = (answer.route, answer.role);
                        if *joined_routing.get_or_insert(routing) != routing {
                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                "ProducerAlternativeSet",
                                "checked-IH alternative value arms arrive on different answer routes"));
                        }
                        let word = match answer.value {
                            LoweringOperand::Carried(word) => word,
                            LoweringOperand::Residual(residual) =>
                                self.decode_residual_child(builder, residual)?,
                            LoweringOperand::Specialized(_) => return Err(unsupported(
                                LoweringCause::PlannerInvariant, "ProducerAlternativeSet",
                                "a checked-IH alternative returned a specialized value across its ABI")),
                        };
                        let (join, _) = *join.get_or_insert_with(|| {
                            let block = builder.create_block();
                            let CarriedBlockParam::Value(joined) = append_carried_block_param(
                                builder, block, Representation::Value,
                            ) else { unreachable!("an alternative transport joins in the value plane") };
                            (block, joined)
                        });
                        builder.ins().jump(join, &[word.word.into()]);
                    }
                    SelectedCheckedIhTransportExit::Complete(operand) => {
                        let block = builder.current_block().ok_or_else(|| unsupported(
                            LoweringCause::PlannerInvariant, "ProducerAlternativeSet",
                            "a completing alternative arm left no current block"))?;
                        let terminated = builder.func.layout.last_inst(block)
                            .is_some_and(|inst| builder.func.dfg.insts[inst].opcode().is_terminator());
                        if !terminated
                            || !matches!(operand, LoweringOperand::Specialized(Lowered::RecursiveBackedge)) {
                            return Err(unsupported(LoweringCause::PlannerInvariant,
                                "ProducerAlternativeSet",
                                "a completing checked-IH alternative arm did not end in its own closeout"));
                        }
                        completed = Some(operand);
                    }
                }
                builder.switch_to_block(next);
            }
            let refused = builder.ins().iconst(types::I64, -1);
            builder.ins().return_(&[refused]);
            match (join, joined_routing, completed) {
                (Some((join, joined)), Some((route, role)), _) => {
                    builder.switch_to_block(join);
                    Ok(SelectedCheckedIhTransportExit::Value(RoutedAnswer::forward(
                        LoweringOperand::Carried(joined), route, role,
                    )))
                }
                (None, None, Some(operand)) => Ok(SelectedCheckedIhTransportExit::Complete(operand)),
                _ => Err(unsupported(LoweringCause::PlannerInvariant, "ProducerAlternativeSet",
                    "a checked-IH alternative switch produced no arm")),
            }
        }

        pub(super) fn call_declared_recursive_position_unit(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            body_origin: StaticOriginId,
            inputs: &[LoweringOperand],
            coordinates: Option<CarriedInvocationCoordinates>,
            carried_base: Option<CarriedResidualWord>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            // `RT-DECL-CLOSURE-PORT` `D5a` checkpoint 4 step 1 — THE CARRIED
            // INVOCATION BINDING.
            //
            // The binding is resolved from the invocation's retained source
            // coordinates through planner authority. ⛔ Lowering supplies only the
            // coordinates it already holds; it does not reconstruct the binding
            // from `body_origin`, from the callee's ABI shape, from the existence
            // of a context, or by taking a first match — the planner rejects an
            // ambiguous resolution rather than choosing.
            // `D5a` checkpoint 4 step 3 -- perturb the RETAINED SOURCE COORDINATES
            // the invocation presents, so the lookup is asked for a coordinate the
            // planner never issued. ⛔ The lookup is untouched: what moves is the
            // key, which is the thing the ruling says the binding must be resolved
            // by.
            #[cfg(test)]
            let coordinates = coordinates.map(|mut coordinates| {
                if d5a_route_mutation() == D5aRouteMutation::PerturbCarriedInvocationCoordinates {
                    record_d5a_route_application();
                    coordinates.recursive_position = coordinates.recursive_position.wrapping_add(1);
                }
                coordinates
            });
            let context = match coordinates {
                Some(coordinates) => self.static_transition_plan.carried_invocation_context_in(
                    self.defining_emission_owner,
                    coordinates.continuation_origin,
                    coordinates.recursive_position,
                    body_origin,
                )?,
                None => None,
            };
            // ⛔ FAIL CLOSED, over BOTH ways of arriving at "no context".
            //
            // A site that cannot supply the coordinates cannot be *asked* whether
            // it should retarget; a site whose coordinates resolve to nothing was
            // asked and got no answer. Either way, emitting the raw call is a miss
            // that looks exactly like a lawful ordinary call. It is only safe when
            // no context exists for this body at all.
            //
            // ⭐⭐ The second half is new. This test used to guard the missing-
            // coordinates arm ALONE, so perturbed-but-present coordinates fell
            // straight through to the raw target. On this witness that still
            // refused — but only incidentally, because the superseded body has no
            // `Function` left to call. Had it remained executable, the retarget
            // would have been dropped in silence. ⇒ The guard belongs to the
            // outcome, not to one of the two routes into it.
            if context.is_none()
                && self
                    .static_transition_plan
                    .continuation_contexts()?
                    .iter()
                    .any(|context| context.worker_body_origin() == body_origin)
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    format!(
                        "a carried recursive-position invocation of body {body_origin:?} resolved no \
                         generated execution context, and that body has one; emitting the raw target \
                         here would drop the retarget silently rather than refuse it. Retained source \
                         coordinates presented: {:?}",
                        coordinates.map(|c| (c.continuation_origin, c.recursive_position)),
                    ),
                ));
            }
            // `RT-RECURSOR-TRANSPORT` `D2` trace: the CONTEXT POPULATION this
            // resolution was answered from, so "raw target" can be read as "no
            // context exists for this body" rather than merely "none was returned".
            #[cfg(test)]
            d5a_trace(format!(
                "  RT-D2 CONTEXT-POPULATION body={body_origin:?} contexts={:?}",
                self.static_transition_plan
                    .continuation_contexts()?
                    .iter()
                    .map(|context| (
                        context.id(),
                        context.worker_body_origin(),
                        context.enclosing_specialization()
                    ))
                    .collect::<Vec<_>>()
            ));
            #[cfg(test)]
            d5a_trace(format!(
                "  CARRIED-INVOCATION body={body_origin:?} coords={:?} -> {}",
                coordinates.map(|c| (c.continuation_origin, c.recursive_position)),
                match context {
                    Some(context) => format!("context {context:?}"),
                    None => "raw target".to_string(),
                }
            ));
            let result = match (context, coordinates) {
                (Some(context), Some(coordinates)) => {
                    let (operand, inst) = self.call_declared_context(
                        builder, context, body_origin, inputs, carried_base, None, None,
                    )?;
                    self.function_local.carried_invocation_emissions.push((
                        CarriedInvocationEmission {
                            continuation_origin: coordinates.continuation_origin,
                            recursive_position: coordinates.recursive_position,
                            body_origin,
                            context,
                        },
                        inst,
                    ));
                    operand
                }
                (Some(_), None) => return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    "a carried context resolved without retained coordinates")),
                (None, _) => self.call_declared_unit(
                    builder,
                    body_origin,
                    inputs,
                    #[cfg(test)]
                    None,
                )?,
            };
            #[cfg(test)]
            RECURSIVE_POSITION_UNIT_CALLS.with(|calls| calls.set(calls.get() + 1));
            Ok(result)
        }
}

impl<'a> Lowering<'a> {
        /// Emit the one exact retargeted callee for a carried invocation.
        ///
        /// ⭐ Only the **callee** moves. The call is the same already-planned
        /// emitted call, at the same site, with the same operand prefix and the
        /// same causal ancestry; its source edge, its predecessor and its
        /// provenance are untouched. That is what makes this a retarget rather than
        /// a deletion.
        pub(super) fn call_declared_context(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            context: ContinuationContextId,
            body_origin: StaticOriginId,
            inputs: &[LoweringOperand],
            carried_base: Option<CarriedResidualWord>,
            caller_claims: Option<&[ContinuationEnvironmentClaim]>,
            resumption: Option<&crate::cranelift_backend::planning::PlannedHandlerResumptionCall>,
        ) -> Result<(LoweringOperand, cranelift_codegen::ir::Inst), CraneliftBackendError> {
            if let Some(record) = resumption {
                let members = self.static_transition_plan
                    .continuation_context_parameter_members(context)?;
                let parameter_members_agree = record.parameters.iter().enumerate().all(
                    |(position, parameter)| match parameter {
                        crate::cranelift_backend::planning::PlannedResumptionParameter::Response {
                            effect_origin,
                        } => position == 0 && *effect_origin == record.row.2,
                        crate::cranelift_backend::planning::PlannedResumptionParameter::KCapture {
                            member, ..
                        } => position > 0 && members.get(position) == Some(member),
                    },
                );
                if record.route.context != context || record.route.worker_body_origin != body_origin
                    || !parameter_members_agree || members.len() != record.parameters.len()
                    || caller_claims != Some(record.route.capture_claims.as_slice())
                    || inputs.len() != record.parameters.len()
                    || self.defining_emission_owner != Some(record.emission_owner)
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "StaticResponseDeferred", "a planned resumption's response or K-capture parameters disagree with the declared context call"));
                }
            }
            let target = self.declared_context_call_target(context, body_origin)?;
            // `D5a` checkpoint 4 step 1b — THE EXACT CAPTURE SUFFIX.
            //
            // The context declares a frame of `parameters + captures`; the carried
            // invocation supplies the parameter run, so retargeting its callee
            // without appending the captures is a call that does not match the
            // frame it now names. ⛔ Appended in the context's DECLARED ORDER, and
            // taken only from the immediate slots the planner assigned -- nothing
            // is reconstructed from the raw worker, chosen by shape, or routed
            // through a runtime transport.
            let view = self
                .static_transition_plan
                .continuation_contexts()?
                .into_iter()
                .find(|candidate| candidate.id() == context)
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "the bound generated context has no projected view",
                    )
                })?;
            let defining_owner = self.defining_emission_owner.ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "ContinuationSpecialization",
                    "a carried invocation retarget was reached with no emission owner bound for the                  context currently being defined",
                )
            })?;
            let mut inputs = inputs.to_vec();
            // The planner binding was resolved above, before inspecting a
            // residual. The carried base is separate from ordinary `inputs`:
            // HostResult inputs are independently allocated words, not this
            // recursive-position value. Only the bound context's issued schema
            // can decode it; no call-scoped side slot can identify W2 vs W7.
            let claims = view.captures()?;
            let header = view.header();
            let mut carried_context = None;
            if let Some(caller_claims) = caller_claims {
                // The drive holds the real K closure and supplies the complete
                // Parameter run. The bound residual disposition describes only
                // the other, carried caller's word; it does not constrain the
                // callee's plain Parameter followed by Capture ABI.
                if carried_base.is_some() {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a recorded drive route was handed a carried recursive-position residual",
                    ));
                }
                if inputs.len() != header.parameters as usize {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a recorded drive route must supply the context's complete Parameter run",
                    ));
                }
                if caller_claims.len() != header.captures as usize {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        "a recorded drive route's claim count disagrees with the context Capture run",
                    ));
                }
            } else {
                let disposition = self.static_transition_plan
                    .recursive_residual_for_bound_context(context)?.cloned();
                let gather_cannot_serve = inputs.len() != header.parameters as usize
                    || claims.iter().any(|claim| claim.availability.context_capture.is_none());
                if gather_cannot_serve != disposition.as_ref().is_some_and(|entry| entry.wrapped()) {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual",
                        "the bound context needs a residual capture suffix but has no matching issued disposition",
                    ));
                }
                if let Some(disposition) = disposition.filter(|entry| entry.wrapped()) {
                    let base = carried_base.ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual",
                        "a bound generated context needs its carried recursive-position residual",
                    ))?;
                    // Arm C (Architect evt_5rhk2hg7skec7): one call to the
                    // per-(owner, context, slot) decode helper; inline only
                    // where an AGG gate declines.
                    let (worker, context) = match self.emit_outlined_residual_decode(
                        builder, base, &disposition, context,
                    )? {
                        Some(decoded) => decoded,
                        None => {
                            let (_forwarded, worker, context) =
                                self.decode_recursive_residual(builder, base, &disposition)?;
                            (worker, context)
                        }
                    };
                    // Both complete runs have independent cardinalities. A wrapped
                    // value reads every Capture from the word, never from a frame.
                    if worker.len() != disposition.worker_captures as usize
                        || context.len() != disposition.context_captures as usize
                        || claims.len() != context.len()
                        || header.captures as usize != claims.len()
                        || inputs.len().checked_add(worker.len()) != Some(header.parameters as usize)
                    {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            "RecursiveResidual",
                            "the bound context's worker Parameter and Capture runs disagree with the residual schema",
                        ));
                    }
                    inputs.extend(worker);
                    carried_context = Some(context);
                }
            }
            for (capture_index, capture) in claims.into_iter().enumerate() {
                // `RT-CONTSRC-PRODUCER-LOCAL` `D1` — present a producer-local
                // coordinate to this seam, so its refusal is measured rather than
                // merely written. ⛔ Applied BEFORE the domain match, because the
                // question is what the match does with a domain it cannot locate.
                #[cfg(test)]
                let capture = {
                    let mut capture = capture;
                    if d5a_route_mutation() == D5aRouteMutation::PresentProducerLocalCoordinate {
                        record_d5a_route_application();
                        capture.coordinate = ContinuationSourceCoordinate::producer_local_probe();
                    }
                    capture
                };
                // `RT-CONTSRC-PRODUCER-LOCAL` `D1` `D3` consumer 3 of 3, context
                // half. ⛔ Exhaustive over the coordinate domains with no default,
                // for the same reason as the specialization seam: this reads an ABI
                // operand run, which a producer-local value is not in.
                // `RT-CONTSRC-PRODUCER-LOCAL` `D3b` — the same pairing resolver as
                // the emission seam, told what THIS seam is holding.
                //
                // ⛔ `ContinuationImmediateSeat::AbiOperandRun` is not a weaker
                // `Emission`: this seam holds an ABI operand run and no semantic
                // environment at all, so a current-lexical nearest-alias index has
                // nothing here to index and is refused rather than read as an ABI
                // position. The generated-context capture arm IS resolvable here,
                // because a capture slot is a position in exactly this run.
                let operand = if let Some(context) = &carried_context {
                    if capture.ordinal as usize != capture_index {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "a residual Capture ordinal is out of declared order"));
                    }
                    context.get(capture_index).ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                        "RecursiveResidual", "a residual lacks a declared Capture",
                    ))?.clone()
                } else {
                    let mut availability = capture.availability;
                    if let Some(claims) = caller_claims {
                        availability.context_capture = Some(claims[capture_index]);
                    }
                    let immediate_slot = self.resolve_context_capture_claim(
                        capture.coordinate,
                        availability,
                        defining_owner,
                    )?;
                    // This seam holds an entry ABI run, not the producer's
                    // lexical environment. Keep the existing claim membership
                    // and slot checks for every planner-recoverable member.
                    self.function_local.defining_abi_operands.get(immediate_slot as usize)
                        .ok_or_else(|| unsupported(LoweringCause::PlannerInvariant,
                            "ContinuationSpecialization",
                            format!("a generated context capture names immediate slot {immediate_slot} outside the emitting function's {} ABI operands", self.function_local.defining_abi_operands.len()),
                        ))?.clone()
                };
                #[cfg(test)]
                if let (ContinuationSourceCoordinate::EntryAbi { source_owner, .. },
                    LoweringOperand::Carried(word)) = (capture.coordinate, &operand) {
                    RT_SEED_CAPTURE_WORDS.with(|cell| cell.borrow_mut().push(RtSeedCaptureWord {
                        worker_body_origin: body_origin,
                        source_owner,
                        ordinal: capture.ordinal,
                        word: word.word,
                    }));
                }
                inputs.push(operand);
            }
            if inputs.len() != (header.parameters as usize + header.captures as usize) {
                return Err(unsupported(LoweringCause::PlannerInvariant, "RecursiveResidual", "the context call did not consume its exact declared Capture run"));
            }
            self.emit_declared_context_call(builder, target, &inputs)
        }

        /// The checked bracket owns the live lexical environment at S. Keep
        /// this operand assembly separate from the ABI-only capture reader.
        pub(super) fn call_declared_context_at_seat(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            pair: (&ContinuationCallIdentity, ContinuationContextId),
            body_origin: StaticOriginId,
            params: &[LoweringOperand],
            seat: ContinuationDirectEmissionSeat,
            placement: Option<ContinuationEmissionOwner>,
            claims: &[ContinuationEnvironmentClaim],
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let refuse = |message| unsupported(
                LoweringCause::PlannerInvariant, "BracketKTransfer", message,
            );
            if !self.function_local.verifies_recorded_discharges {
                return Err(refuse("a bracket K transfer is emitted in a pass that does not verify it"));
            }
            let Some(owner @ (ContinuationEmissionOwner::Predeclared(_)
                | ContinuationEmissionOwner::ClosureArgument(_))) = placement else {
                return Err(refuse("a bracket K transfer has no predeclared S placement"));
            };
            if self.defining_emission_owner != Some(owner) {
                return Err(refuse("a bracket K transfer is outside its checked S placement"));
            }
            let (identity, context) = pair;
            let target = self.declared_context_call_target(context, body_origin)?;
            let view = self.static_transition_plan.continuation_contexts()?.into_iter()
                .find(|candidate| candidate.id() == context)
                .ok_or_else(|| refuse("a bracket K context has no projected view"))?;
            let enclosing = view.enclosing_specialization();
            if identity.emission_owner() != owner || identity.target() != enclosing
                || identity.producer_construct_origin() != seat.emission_origin
            {
                return Err(refuse("a bracket K transfer disagrees with its checked causal edge"));
            }
            let captures = view.captures()?;
            let header = view.header();
            if view.worker_body_origin() != body_origin
                || params.len() != header.parameters as usize
                || claims.len() != header.captures as usize
                || captures.len() != claims.len()
            {
                return Err(refuse("a bracket K transfer disagrees with its checked context ABI"));
            }
            let mut inputs = params.to_vec();
            let mut slots = BTreeMap::new();
            for (index, (capture, &claim)) in captures.iter().zip(claims).enumerate() {
                if capture.ordinal as usize != index {
                    return Err(refuse("a bracket K capture is out of declared order"));
                }
                let destination = self.resolve_direct_emission_claim(
                    &capture.requested_source_slot(),
                    ContinuationAvailabilityViews {
                        direct_emission: Some(claim), context_capture: None,
                    },
                    owner,
                    seat,
                )?;
                #[cfg(feature = "px8-ds-test-support")]
                self.record_direct_emission_census("bracket", claim, destination);
                if slots.insert(destination, capture.coordinate)
                    .is_some_and(|seen| seen != capture.coordinate)
                {
                    return Err(refuse("two bracket K coordinates claim one slot in the same environment"));
                }
                let operand = match destination {
                    CheckedIhTransportInputDestination::LexicalEnvironment(slot) => env.get(slot as usize)
                        .ok_or_else(|| refuse("a bracket K capture lies outside S's lexical environment"))?
                        .value_at("a bracket settlement K capture")?,
                    CheckedIhTransportInputDestination::EntryFrame(slot) => self.function_local.defining_abi_operands.get(slot as usize)
                        .ok_or_else(|| refuse("a bracket K capture lies outside S's entry frame"))?,
                };
                inputs.push(operand.clone());
            }
            let (answer, inst) = self.call_declared_unit_target(
                builder, target, &inputs, None,
                #[cfg(test)]
                None,
            )?;
            self.function_local.pending_k_transfer_discharges.push(PendingKTransferDischarge {
                identity: identity.clone(), context, inst,
            });
            Ok(answer)
        }

        fn declared_context_call_target(
            &self,
            context: ContinuationContextId,
            body_origin: StaticOriginId,
        ) -> Result<DeclaredUnitCall, CraneliftBackendError> {
            self
                .function_local
                .context_calls
                .get(&context)
                .cloned()
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ContinuationSpecialization",
                        format!(
                            "the generated execution context bound to body {body_origin:?} was not                          declared into this function"
                        ),
                    )
                })
        }

        fn emit_declared_context_call(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            target: DeclaredUnitCall,
            inputs: &[LoweringOperand],
        ) -> Result<(LoweringOperand, cranelift_codegen::ir::Inst), CraneliftBackendError> {
            self.call_declared_unit_target(
                builder,
                target,
                inputs,
                None,
                #[cfg(test)]
                None,
            )
        }
}

impl<'a> Lowering<'a> {
        /// **`RT-DECL-CLOSURE-PORT` `D4` — the complete call to a declaration-owned
        /// callable unit, and the SOLE place its input order is decided.**
        ///
        /// Every `Call` consumer that can reach a [`Lowered::DeclarationClosure`]
        /// routes through here, because the input slice is the one thing they must
        /// not each remember for themselves: the callee descriptor declares its
        /// `Parameter` slots and then its `Capture` slots, so
        ///
        /// ```text
        /// inputs = actual arguments in PARAMETER order ++ retained captures in D3 order
        /// ```
        ///
        /// is a property of the ABI, not of any one call site. ⛔ A consumer that
        /// assembled its own slice would be a second ordering authority, and a
        /// swapped one still type-checks — every input is a word.
        ///
        /// ⚠ `args` arrive already lowered because the three consumers lower them
        /// differently (ordinary child occurrences, producer-env child occurrences,
        /// source-machine operands). What they must NOT differ on is what happens
        /// afterwards.
        pub(super) fn call_closure_argument_specialization(
            &self,
            reference: StaticOriginId,
        ) -> Result<Option<&crate::cranelift_backend::planning::PlannedClosureArgumentSpecialization>, CraneliftBackendError> {
            let Some(PendingVisFrameOwner::Unit(function)) = self.function_local.declaration_calls.get(&reference)
                .and_then(|target| target.frame_owner) else { return Ok(None) };
            for unit in self.static_transition_plan.emittable_units()? {
                if unit.function() != function { continue; }
                if let AbiUnitDefinition::ClosureArgumentSpecialization { specialization } = unit.definition() {
                    return self.static_transition_plan.closure_argument_specialization(specialization).map(Some);
                }
                break;
            }
            Ok(None)
        }

        pub(super) fn lower_declaration_argument(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            reference: StaticOriginId,
            position: usize,
            argument: SourceOccurrence<'_>,
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringEnvironmentBinding, CraneliftBackendError> {
            let static_argument = self.call_closure_argument_specialization(reference)?
                .is_some_and(|record| record.arguments.iter().any(|arg| arg.position as usize == position));
            if static_argument {
                if let RuntimeExpr::Var(index) = argument.expr {
                    return env.get(*index as usize).cloned().ok_or_else(|| unsupported(
                        LoweringCause::PlannerInvariant, "ClosureArgument", "static formal has no in-scope lowering binding",
                    ));
                }
                return self.lower_binder(builder, argument, env);
            }
            self.lower_expr(builder, argument, env).map(LoweringEnvironmentBinding::Value)
        }

        pub(super) fn call_declaration_closure_unit(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            reference: StaticOriginId,
            symbol: &RuntimeSymbol,
            params: &[String],
            captures: Vec<LoweringOperand>,
            args: Vec<LoweringEnvironmentBinding>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            // ⛔⛔ **The pending checked-recursion marker is CONSUMED here.**
            //
            // `call_declaration_closure_unit` is the only consumer, and it
            // consumes only for the marked call: the pending marker is keyed on
            // the `DeclarationRef` occurrence of its own call, and `reference`
            // is this call's. Every argument is lowered before this point, so a
            // call nested in the marked call's arguments arrives first with a
            // different reference and leaves the marker pending for its owner.
            // If the owner call is never reached, the marker is still pending
            // when its seat leaves it, and the leave refuses ("not consumed by
            // its call"). A matching reference whose symbol is not the planned
            // callee is still a marker "transplanted to another callee".
            //
            // `D5` replaces `D4`'s conservative refusal of a present marker with
            // the split-domain validation below. The marker remains **validation
            // authority only**: nothing it carries becomes a runtime operand, an
            // identity word, a selector, a capsule, a capture, an alternate ABI, a
            // copied body, or a fallback.
            let checked = self.consume_checked_recursive_invocation_call(reference, symbol)?;
            // The declared arity, checked against the call before anything is
            // emitted. The descriptor rejects a mismatched slice too, but it can
            // only say "the frame is missing an input"; this says which call.
            if params.len() != args.len() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "Call",
                    format!(
                        "closure expects {} args but call provides {}",
                        params.len(),
                        args.len()
                    ),
                ));
            }
            let specialization = self.call_closure_argument_specialization(reference)?.cloned();
            let mut inputs = Vec::new();
            let mut lexical = Vec::new();
            for (position, argument) in args.into_iter().enumerate() {
                let planned = specialization.as_ref().and_then(|spec|
                    spec.arguments.iter().find(|argument| argument.position as usize == position));
                let Some(planned) = planned else {
                    inputs.push(argument.value_at("a declaration-call argument")?.clone());
                    continue;
                };
                let captures = match argument {
                    LoweringEnvironmentBinding::StaticWorker(worker)
                        if worker.closure_origin == planned.closure_origin
                            && worker.body_origin == planned.body_origin => worker.captures,
                    // A closure naming a capturing worker carries that
                    // worker's ABI, not the body's source captures.
                    LoweringEnvironmentBinding::Value(LoweringOperand::Specialized(Lowered::Closure {
                        body, captures, boundary_environment: None, worker: None, ..
                    })) if body == planned.body_origin => captures,
                    _ => return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                        "the lowered closure binding does not match the planner-resolved closure origin")),
                };
                if captures.len() != planned.captures as usize {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                        "the lowered closure capture count does not match the planned ABI"));
                }
                for (index, value) in captures.into_iter().enumerate() {
                    let carried = match value {
                        LoweringOperand::Specialized(value) => {
                            let source = self.static_transition_plan
                                .closure_argument_capture_source(planned, index)?;
                            let origin = self.static_transition_plan.child_static_origin(planned.closure_origin, 1 + source)?;
                            LoweringOperand::Carried(self.transfer_into_carrier(builder, origin, &value)?)
                        }
                        value => value,
                    };
                    lexical.push(carried);
                }
            }
            self.validate_declaration_unit_call(
                reference,
                symbol,
                checked,
                params.len(),
                inputs.len(),
                captures.len() + lexical.len(),
            )?;
            // ⭐ The consumed template id is carried from the validation that
            // accepted it to the emission that realizes it — one value, one path.
            // ⛔ Re-deriving it at the emission site would be a second authority on
            // "which template is this call", and the two could disagree silently.
            let checked_template = match checked.map(|instance| instance.source) {
                Some(InvocationTemplateRef::SameSccCall(id)) => Some(id),
                // `validate_declaration_unit_call` already refused every other
                // source, so this arm is unreachable-by-validation rather than a
                // fallback. Spelled, not wildcarded.
                Some(InvocationTemplateRef::ComputationalIHCall(_)) => None,
                None => None,
            };
            // `D7` — the captures are already phase-bearing: a carried capture
            // passes as its existing word and a specialized one is unchanged. The
            // former `map(Specialized)` here asserted a phase the edge now owns.
            inputs.extend(captures);
            inputs.extend(lexical);
            self.call_declared_declaration_unit(builder, reference, &inputs, checked_template)
        }
}

impl<'a> Lowering<'a> {
        /// **`RT-DECL-CLOSURE-PORT` `D5` — the split-domain validation that stands
        /// between a call occurrence and the declaration-owned unit it reaches.**
        ///
        /// Two authorities are joined on **one exact occurrence and one exact
        /// target**, and neither is derived from the other:
        ///
        /// 1. **the checked-plan domain** validates the facts it actually owns —
        ///    same-SCC identity, admission, application arity, and the canonical
        ///    local telescope;
        /// 2. **the identity join** binds the consumed checked occurrence to the
        ///    planner-issued `DeclarationCall` reference: exact callee symbol,
        ///    exact application arity, exact resolved `CallableDeclaration` target.
        ///    These three equalities are the *only* lawful shared facts between the
        ///    two domains;
        /// 3. **the ABI domain** validates that same target's `D3`-established
        ///    `Parameter ++ Capture` descriptor run and `D4` input order.
        ///
        /// ⛔⛔ **There is no checked-interface → ABI projection, and D5 must not
        /// invent one** (Architect ruling, 2026-08-04). `CheckedAnswerInterfaceV1`
        /// is canonical *semantic* bytes plus a fingerprint of those bytes: it
        /// encodes no [`AbiCarrier`], no [`AbiOwnership`], no [`AbiStorageOwner`],
        /// no slot ordinal and no capture provenance. So owner and phase are read
        /// where they actually live — on the resolved descriptor — and never parsed
        /// out of canonical bytes, surrogated by a fingerprint comparison, or
        /// assigned by telescope position.
        ///
        /// ⛔ **The ABI half compares two independently produced copies**, which is
        /// the whole reason it is not tautological. `resolve_call_edges` copies the
        /// already-validated unit header/slots/offsets into the function-local
        /// [`units::DeclaredUnitCall`] record; the plan's own descriptor is
        /// immutable and was independently checked by `D3` against the caller-side
        /// `StaticBody` signature. Reading `slot.carrier` from the declared record
        /// and then deriving that same record's expected owner from it would be a
        /// check with one operand. ⇒ The chain preserved here is
        /// `caller-side D3 signature ↔ validated target descriptor ↔ exact declared
        /// call record`.
        ///
        /// ⚠ **Axes deliberately NOT re-checked here, because an earlier authority
        /// already fails closed on them.** `OrientedSubcontinuationPlanV1::validate`
        /// runs on the compile path (`planning.rs`, inside
        /// `oriented_subcontinuation_plan_for_program`) and there establishes, for
        /// every recursive-call template: the callee segment site and the exact
        /// callee frame-template set against the plan's own frames; the composition
        /// of the last callee frame's output interface with `result_interface` and
        /// `caller_interface`; and `occurrence_binding_fingerprint` over **every**
        /// field of the template. `planning.rs` additionally reconciles the exact
        /// per-declaration marker locations, which is what binds `declaration` to
        /// the body the marker actually sits in. Restating those here would put a
        /// second copy of each law in a file where the two can disagree, and would
        /// let a control mis-attribute an upstream refusal to `D5`.
        fn validate_declaration_unit_call(
            &self,
            reference: StaticOriginId,
            symbol: &RuntimeSymbol,
            checked: Option<CheckedRecursiveInvocationInstance>,
            params: usize,
            abi_parameters: usize,
            captures: usize,
        ) -> Result<(), CraneliftBackendError> {
            // ── The identity join, half one: the planner's resolved target class.
            //
            // ⛔ Every call through this route is a call to a declaration-OWNED
            // unit, so a planner that resolved this same reference to the
            // declaration's zero-arity scheduling entry disagrees with the lowering
            // about what the declaration is. That fails closed rather than emitting
            // a call whose arity the descriptor would then have to reject.
            let class = self
                .static_transition_plan
                .declaration_call_target_class(reference)
                .ok_or_else(|| {
                    backend(BackendFailure::PlannerInvariant(format!(
                        "declaration reference to {symbol} has no planned call target class"
                    )))
                })?;
            if class != DeclarationCallTargetClass::CallableDeclaration {
                return Err(backend(BackendFailure::PlannerInvariant(format!(
                    "declaration {symbol} lowers as a declaration-owned unit call but its planned \
                     call targets the declaration's scheduling entry"
                ))));
            }
            let declared = self
                .function_local
                .declaration_calls
                .get(&reference)
                .ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "DeclarationRef has no planner-derived declaration call target".to_string(),
                    )
                })?;
            // ── The ABI domain, on that exact target.
            let mut found = None;
            for unit in self.static_transition_plan.emittable_units()? {
                // `declared.origin` is the callee's SCHEDULING ENTRY by its own
                // contract, filled from `edge.callee_origin()` in
                // `resolve_call_edges`. So the resolution must compare the entry
                // axis. Reading the body axis happened to agree because a
                // callable-declaration unit is seeded on its body node, where the
                // two coincide -- but agreement on the current population is not
                // authority, and a split-axis unit elsewhere in the same plan could
                // false-match a call that names an entry.
                if unit.entry_origin() != declared.origin
                    || declared.frame_owner != Some(PendingVisFrameOwner::Unit(unit.function())) {
                    continue;
                }
                if found.is_some() {
                    return Err(backend(BackendFailure::PlannerInvariant(
                        "two abi descriptors claim one declaration call target origin".to_string(),
                    )));
                }
                found = Some(unit);
            }
            let unit = found.ok_or_else(|| {
                backend(BackendFailure::PlannerInvariant(
                    "declaration call target has no abi descriptor".to_string(),
                ))
            })?;
            if !matches!(
                unit.definition(),
                AbiUnitDefinition::CallableDeclaration { .. }
                    | AbiUnitDefinition::ClosureArgumentSpecialization { .. }
            ) {
                return Err(backend(BackendFailure::PlannerInvariant(format!(
                    "declaration call to {symbol} resolves a target that is not a declaration-owned \
                     callable unit"
                ))));
            }
            // The declared call record against the plan's immutable descriptor:
            // header, the whole slot run (carrier, ownership, storage owner,
            // width/alignment, kind and ordinal), and the offsets.
            if self.static_transition_plan.unit_abi_header(unit)? != declared.header {
                return Err(backend(BackendFailure::PlannerInvariant(
                    "declaration call record header disagrees with its validated descriptor"
                        .to_string(),
                )));
            }
            if unit.slots() != declared.slots.as_slice() {
                return Err(backend(BackendFailure::PlannerInvariant(
                    "declaration call record slot run disagrees with its validated descriptor"
                        .to_string(),
                )));
            }
            let (offsets, frame_bytes) = unit.slot_offsets()?;
            if offsets != declared.offsets || frame_bytes != declared.header.frame_bytes {
                return Err(backend(BackendFailure::PlannerInvariant(
                    "declaration call record offsets disagree with its validated descriptor"
                        .to_string(),
                )));
            }
            // ── The `D4` input order, stated against the descriptor that receives
            // it. `inputs = args in PARAMETER order ++ captures in D3 order` is only
            // meaningful if the descriptor's leading run is exactly that many
            // `Parameter` slots followed by exactly that many `Capture` slots, each
            // densely ordinalled within its own kind-run.
            let mut expected = (0..abi_parameters)
                .map(|ordinal| (AbiSlotKind::Parameter, ordinal as u32))
                .chain((0..captures).map(|ordinal| (AbiSlotKind::Capture, ordinal as u32)));
            for slot in unit.slots() {
                match slot.kind {
                    AbiSlotKind::Parameter | AbiSlotKind::Capture => {
                        if expected.next() != Some((slot.kind, slot.ordinal)) {
                            return Err(backend(BackendFailure::PlannerInvariant(format!(
                                "declaration call to {symbol} does not match its callable unit's \
                                 parameter-then-capture input run"
                            ))));
                        }
                    }
                    AbiSlotKind::Result
                    | AbiSlotKind::Control
                    | AbiSlotKind::Trap
                    | AbiSlotKind::Store => {}
                }
            }
            if expected.next().is_some() {
                return Err(backend(BackendFailure::PlannerInvariant(format!(
                    "declaration call to {symbol} supplies more inputs than its callable unit declares"
                ))));
            }
            // ── The checked-plan domain. An unchecked call has nothing further to
            // reconcile: it carries no same-SCC obligation, and the ABI half above
            // is unconditional.
            let Some(instance) = checked else {
                return Ok(());
            };
            let InvocationTemplateRef::SameSccCall(call_template_id) = instance.source else {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "declaration-owned unit call received a computational IH invocation",
                ));
            };
            let plan = self.oriented_subcontinuation_plan.as_ref().ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked declaration-owned unit call has no checked plan",
                )
            })?;
            let call = plan.recursive_call(call_template_id).ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked declaration-owned unit call has no checked template",
                )
            })?;
            // ── The identity join, half two: callee symbol and application arity.
            // These are the lawful shared equalities — the callee the checked plan
            // names is the callee the emitter is about to call, applied to exactly
            // the arity the plan admitted.
            if &call.callee != symbol {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked declaration-owned unit call names another callee",
                ));
            }
            if call.arity != params as u64 {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    format!(
                        "checked recursive invocation of {symbol} is admitted at arity {} but the \
                         declaration-owned unit call applies {params}",
                        call.arity
                    ),
                ));
            }
            // `local_telescope` is the caller occurrence's whole kernel context,
            // not the callee's parameters; arity is joined above against `params`
            // and the telescope is bound by the occurrence fingerprint.
            // ── Same-SCC identity and admission.
            //
            // ⭐ **What makes this call *same-SCC* is that its callee is itself a
            // recursive member of the caller's group** — not that the template says
            // so. The independent side is the rest of the plan: some template in
            // this recursion group must be the callee's OWN call template, and the
            // group must be internally consistent in `scc_index` and `admission`.
            //
            // ⚠ For a self-call the witness is this very template, so `recursion_
            // group` alone is not discriminated by a single-declaration fixture;
            // the mutual same-SCC fixture is what closes that. Stated rather than
            // left to be discovered — the rule is identical either way, and there
            // is deliberately no `caller == callee` shortcut.
            let group = plan
                .recursive_calls
                .iter()
                .filter(|other| other.recursion_group == call.recursion_group)
                .collect::<Vec<_>>();
            if !group.iter().any(|other| other.declaration == call.callee) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked recursive invocation's callee is not a recursive member of its own \
                     recursion group",
                ));
            }
            // ⚠ Split, so each axis gets its OWN first refusal. One composite
            // predicate is discharged by either disagreement holding, so it could
            // not tell the `scc_index` mutation from the `admission` one.
            if group.iter().any(|other| other.scc_index != call.scc_index) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked recursion group disagrees about its scc index",
                ));
            }
            if group.iter().any(|other| other.admission != call.admission) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked recursion group disagrees about its admission",
                ));
            }
            if plan.recursive_calls.iter().any(|other| {
                other.scc_index == call.scc_index && other.recursion_group != call.recursion_group
            }) {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "two checked recursion groups claim one scc index",
                ));
            }
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Planner-issued environment identity for one lexical closure lowered
        /// in the body currently being emitted. Absence is ordinary for every
        /// closure that is not structurally contained in that owner's boundary
        /// result value.
        pub(super) fn boundary_closure_environment_record(
            &self,
            origin: StaticOriginId,
        ) -> Result<Option<AggregateOccurrenceId>, CraneliftBackendError> {
            let Some(owner) = self.defining_emission_owner else {
                return Ok(None);
            };
            self.static_transition_plan
                .boundary_closure_crossing_environment(owner, origin)
                .map(|environment| environment.map(|environment| environment.record()))
        }

        /// Transfer the terminal value returned by one declared generated unit.
        ///
        /// Process exit constructors are the one result-edge representation that
        /// differs from their nested carrier form: the root consumes a closed
        /// `ImmediateExitStatus`, not a constructor node. Keeping the conversion at
        /// this result surface prevents an ordinary nested exit-shaped constructor
        /// from being mistaken for the process answer.
        pub(super) fn transfer_unit_result_into_carrier(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            origin: StaticOriginId,
            value: &Lowered,
        ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
            #[cfg(test)]
            d5a_trace(format!(
                "  UNIT-RESULT transfer origin={origin:?} value={}",
                lowered_value_kind(value)
            ));
            // Only the root's result is the process answer. Terminal result
            // origins are selected for the root unit alone, so in any other unit
            // an exit-shaped result stays an ordinary carried constructor and the
            // root decodes it.
            let process_exit = self.process_object
                && self.function_local.terminal_result_origins.contains(&origin)
                && matches!(
                    value,
                    Lowered::Constructor { constructor, .. }
                        if constructor == &self.process_symbols.exit_success
                            || constructor == &self.process_symbols.exit_failure
                );
            let result_identity = match value {
                Lowered::Constructor {
                    synthesized_identity: Some(identity),
                    ..
                } => Some(*identity),
                _ => None,
            };
            let word = if process_exit {
                let status = self.emit_process_exit_status(builder, value.clone())?;
                self.emit_carrier_immediate(builder, BoundaryTag::ImmediateExitStatus, status)?
            } else {
                // The ordinary boundary walk remains fail-closed for every
                // closure. This exact unit-result seam has the planner-issued
                // environment identity needed to replace an authorized closure
                // (including one nested in a result aggregate) before emission.
                self.transfer_represented_boundary_value(builder, origin, value)?
            };
            if let Some(identity) = result_identity {
                self.register_generated_constructor_authority(identity, word)?;
            }
            Ok(word)
        }
}

impl<'a> Lowering<'a> {
        /// Select the exact source occurrences evaluated in result position for
        /// the generated unit currently being defined.
        pub(super) fn select_terminal_result_origins(
            &mut self,
            origin: StaticOriginId,
            _expr: &RuntimeExpr,
        ) -> Result<(), CraneliftBackendError> {
            self.function_local.terminal_result_origins = self
                .static_transition_plan
                .source_result_origins_in_owner_subtree(origin)?;
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Statically dispatch a closure reconstructed from a transported
        /// positional environment. The descriptor selects the body; the
        /// runtime supplies captures only. No code tag or body identity is
        /// read from the carrier word.
        pub(super) fn call_boundary_closure_environment(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            environment_record: AggregateOccurrenceId,
            body: StaticOriginId,
            inputs: &[LoweringOperand],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let environment = self
                .static_transition_plan
                .boundary_closure_environment_by_record(environment_record)?;
            Self::check_boundary_closure_inputs(&environment, body, inputs)?;
            let target = self
                .function_local
                .worker_calls
                .get(&body)
                .cloned()
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "BoundaryClosureEnvironment",
                        "the statically selected boundary closure body has no declared target in this function",
                    )
                })?;
            self.call_declared_unit_target(
                builder,
                target,
                inputs,
                None,
                #[cfg(test)]
                None,
            )
            .map(|(operand, _)| operand)
        }

        /// The descriptor's body and parameter-plus-capture arity against the
        /// inputs a call on a reconstructed boundary closure assembled.
        fn check_boundary_closure_inputs(
            environment: &BoundaryClosureEnvironment,
            body: StaticOriginId,
            inputs: &[LoweringOperand],
        ) -> Result<(), CraneliftBackendError> {
            if environment.body_origin() != body {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryClosureEnvironment",
                    "a reconstructed boundary closure disagrees with its compile-time body identity",
                ));
            }
            let expected = environment
                .params()
                .len()
                .checked_add(environment.capture_words().len())
                .ok_or_else(|| {
                    unsupported(LoweringCause::Capacity,
                        "BoundaryClosureEnvironment",
                        "a boundary closure input arity overflowed",
                    )
                })?;
            if inputs.len() != expected {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryClosureEnvironment",
                    format!(
                        "the boundary closure descriptor expects {expected} parameter-plus-capture inputs but the call assembled {}",
                        inputs.len()
                    ),
                ));
            }
            Ok(())
        }

        /// Call a closure value that names its capturing-closure worker
        /// (Architect evt_4nbwj150b7532, 3d). The target is this function's
        /// `capturing_worker_calls[worker]` and nothing else: a miss is a
        /// planner invariant and never falls back to the body-keyed tables,
        /// which in an emission without an override for this body name the
        /// raw worker. A closure reconstructed from a boundary environment is
        /// checked against that descriptor first.
        fn call_capturing_worker_closure(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            boundary_environment: Option<AggregateOccurrenceId>,
            worker: ClosureArgumentSpecializationId,
            body: StaticOriginId,
            inputs: &[LoweringOperand],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            if let Some(record) = boundary_environment {
                let environment = self
                    .static_transition_plan
                    .boundary_closure_environment_by_record(record)?;
                Self::check_boundary_closure_inputs(&environment, body, inputs)?;
                if environment.worker() != Some(worker) {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "BoundaryClosureEnvironment",
                        "a reconstructed boundary closure disagrees with its compile-time worker identity",
                    ));
                }
            }
            let target = self
                .function_local
                .capturing_worker_calls
                .get(&worker)
                .cloned()
                .ok_or_else(|| {
                    unsupported(LoweringCause::PlannerInvariant,
                        "ClosureArgument",
                        "a closure value names a capturing closure worker with no declared target in this function",
                    )
                })?;
            if target.origin != body {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ClosureArgument",
                    "a closure value's capturing closure worker executes another body",
                ));
            }
            self.call_declared_unit_target(
                builder,
                target,
                inputs,
                None,
                #[cfg(test)]
                None,
            )
            .map(|(operand, _)| operand)
        }

        /// Invoke a specialized closure's body. A closure reconstructed from
        /// a transported boundary environment dispatches through that
        /// environment's declared worker target; any other closure calls its
        /// graph-derived unit. This is the one place the choice is made, so no
        /// invoker can drop the environment and reach the wrong target.
        pub(super) fn invoke_specialized_closure(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            boundary_environment: Option<AggregateOccurrenceId>,
            worker: Option<ClosureArgumentSpecializationId>,
            body: StaticOriginId,
            inputs: &[LoweringOperand],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            if let Some(worker) = worker {
                return self.call_capturing_worker_closure(
                    builder,
                    boundary_environment,
                    worker,
                    body,
                    inputs,
                );
            }
            match boundary_environment {
                Some(environment) => {
                    self.call_boundary_closure_environment(builder, environment, body, inputs)
                }
                None => self.call_declared_unit(
                    builder,
                    body,
                    inputs,
                    #[cfg(test)]
                    None,
                ),
            }
        }

        /// An invoker that lowers the body in place, or through a
        /// recursive-position unit, has no route for a capturing-closure
        /// worker: the value's captures are the worker's ABI, not the body's.
        /// It refuses rather than reaching the body.
        pub(super) fn refuse_unrouted_closure_worker(
            worker: Option<ClosureArgumentSpecializationId>,
        ) -> Result<(), CraneliftBackendError> {
            if worker.is_some() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "ClosureArgument",
                    "a closure naming a capturing closure worker reached an invoker with no worker route",
                ));
            }
            Ok(())
        }

        /// An invoker that lowers the body in place, or through a
        /// recursive-position unit, has no route for a boundary environment.
        /// It refuses rather than reaching the body's ordinary unit.
        pub(super) fn refuse_unrouted_boundary_environment(
            has_boundary_environment: bool,
        ) -> Result<(), CraneliftBackendError> {
            if has_boundary_environment {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryClosureEnvironment",
                    "a closure reconstructed from a boundary environment reached an invoker with no environment route",
                ));
            }
            Ok(())
        }

        pub(super) fn with_grafted_spine_call_source<T>(
            &mut self,
            source: StaticOriginId,
            operation: impl FnOnce(&mut Self) -> Result<T, CraneliftBackendError>,
        ) -> Result<T, CraneliftBackendError> {
            self.with_grafted_spine_call_attribution(source, GraftedSpineEntryKind::Dispatch, operation)
        }

        pub(super) fn with_grafted_spine_call_attribution<T>(
            &mut self,
            source: StaticOriginId,
            kind: GraftedSpineEntryKind,
            operation: impl FnOnce(&mut Self) -> Result<T, CraneliftBackendError>,
        ) -> Result<T, CraneliftBackendError> {
            let prior_source = self.function_local.grafted_spine_call_source.replace(source);
            let prior_kind = std::mem::replace(&mut self.function_local.grafted_spine_call_kind, kind);
            let result = operation(self);
            self.function_local.grafted_spine_call_source = prior_source;
            self.function_local.grafted_spine_call_kind = prior_kind;
            result
        }

        pub(super) fn call_declared_unit(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            body_origin: StaticOriginId,
            inputs: &[LoweringOperand],
            #[cfg(test)] launch_ingress: Option<cranelift_codegen::ir::Value>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let target = self
                .function_local
                .unit_calls
                .get(&body_origin)
                .cloned()
                .ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant, format!(
                        "retained body {body_origin:?} has no graph-derived call target in this unit"
                    ))
                })?;
            // `RT-LEXICAL-RECURSOR-CONSUMERS` `D2f` — the redirected invocation's
            // EXTRA operands.
            //
            // The fused frame is the producer's parameter run **plus** the
            // consumer's ordered continuation inputs, because the suffix now runs
            // inside the callee and needs the environment it used to have in the
            // caller. The source invocation passes only the producer's run, so the
            // remainder is supplied here — at the one seat that knows the call was
            // redirected.
            //
            // `None` is the ordinary path and is not the same as `Some(vec![])`:
            // the first means this seat has no fused region, the second means it has
            // one whose suffix needs nothing beyond the producer's operands. Both
            // occur, and collapsing them would let a claim's arity failure read as
            // an unfused call.
            match self.fused_redirect_inputs(body_origin)? {
                None => self
                    .call_declared_unit_target(
                        builder,
                        target,
                        inputs,
                        None,
                        #[cfg(test)]
                        launch_ingress,
                    )
                    .map(|(operand, _inst)| operand),
                Some(continuation_inputs) => {
                    let mut all = inputs.to_vec();
                    all.extend(continuation_inputs);
                    self.call_declared_unit_target(
                        builder,
                        target,
                        &all,
                        None,
                        #[cfg(test)]
                        launch_ingress,
                    )
                    .map(|(operand, _inst)| operand)
                }
            }
        }
}

impl<'a> Lowering<'a> {
        /// **`RT-DECL-CLOSURE-PORT` `D4` — the call at a `DeclarationRef`, with its
        /// real inputs.**
        ///
        /// ⭐ `inputs` is the caller's ordered slice: the declaration's actual
        /// arguments in **parameter order**, followed by its retained captures in
        /// `D3` order. It is passed straight to the descriptor-driven emission
        /// below, which remains the sole authority for the exact
        /// `Parameter` + `Capture` slot run and rejects a slice that does not match
        /// it in either direction.
        ///
        /// ⛔ Nothing here re-derives the target: no callable identity word, no
        /// runtime lookup, no name parsing. The reference occurrence selects a
        /// record the planner already resolved and the bundle already declared.
        pub(super) fn call_declared_declaration_unit(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            reference_origin: StaticOriginId,
            inputs: &[LoweringOperand],
            checked_template: Option<u64>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let target = self
                .function_local
                .declaration_calls
                .get(&reference_origin)
                .cloned()
                .ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "DeclarationRef has no planner-derived declaration call target".to_string(),
                    )
                })?;
            let target_origin = target.origin;
            let target_function = target.function;
            let (operand, call) = self.call_declared_unit_target(
                builder,
                target,
                inputs,
                None,
                #[cfg(test)]
                None,
            )?;
            // `RT-DECL-CLOSURE-PORT` `D5` — the emitted-target oracle.
            //
            // ⭐ The callee is read back out of the **instruction that was actually
            // emitted**, not out of the declared map a second time. A control that
            // compared two reads of `declaration_calls` would agree with itself
            // whatever the emitter did; this disagrees the moment the emitted call
            // and the planner-resolved target diverge.
            // ⛔⛔ The callee is decoded out of the instruction that was ACTUALLY
            // emitted, never read back out of the declared map. That is what makes
            // the closeout's target comparison a comparison of two independently
            // produced facts.
            let emitted_callee = match builder.func.dfg.insts[call] {
                cranelift_codegen::ir::InstructionData::Call { func_ref, .. } => func_ref,
                _ => {
                    return Err(backend_module(LoweringCause::PlannerInvariant,
                        "a declared unit call was not emitted as a direct call instruction".to_string(),
                    ));
                }
            };
            #[cfg(test)]
            D5_EMITTED_DECLARATION_CALLS.with(|calls| {
                calls
                    .borrow_mut()
                    .push((reference_origin, target_origin, emitted_callee))
            });
            // `RT-DECL-CLOSURE-PORT` `D5` — one ledger entry per CHECKED call,
            // keyed by its template and bound to the exact reference occurrence and
            // resolved target. ⚠ An unchecked entry call carries no template id and
            // is deliberately outside this set.
            if let Some(call_template_id) = checked_template {
                #[cfg(test)]
                let mutation = D5_CLOSEOUT_MUTATION.with(std::cell::Cell::get);
                #[cfg(test)]
                if mutation == D5CloseoutMutation::SuppressLedgerEntry {
                    // ⛔ The call itself is already emitted and lawful; only its
                    // record is withheld. That is the whole point — the closeout
                    // must notice a real call that no entry accounts for.
                    return Ok(operand);
                }
                let owner = self.checked_call_function()?;
                let admitted_repeat = self.recursive_call_markers.take_repeat_admission(
                    self.defining_function_id,
                    (owner, call_template_id),
                );
                let ledger = self.checked_call_ledger.as_mut().ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "a checked declaration-unit call was emitted outside the unit bundle pass"
                            .to_string(),
                    )
                })?;
                #[cfg(test)]
                let record = units::CheckedCallRecord {
                    reference: reference_origin,
                    target: target_origin,
                    callee: if mutation == D5CloseoutMutation::SubstituteEmittedCallee {
                        target_function
                    } else {
                        emitted_callee
                    },
                    resolved: if mutation == D5CloseoutMutation::SubstituteEmittedCallee {
                        // A ref this function certainly did not call.
                        builder
                            .func
                            .dfg
                            .ext_funcs
                            .keys()
                            .find(|candidate| *candidate != emitted_callee)
                            .unwrap_or(target_function)
                    } else {
                        target_function
                    },
                };
                #[cfg(not(test))]
                let record = units::CheckedCallRecord {
                    reference: reference_origin,
                    target: target_origin,
                    callee: emitted_callee,
                    resolved: target_function,
                };
                ledger.record_emitted(owner, call_template_id, call, record, admitted_repeat)?;
                #[cfg(test)]
                match mutation {
                    D5CloseoutMutation::DuplicateLedgerEntry => {
                        ledger.record_emitted(owner, call_template_id, call, record, false)?;
                    }
                    D5CloseoutMutation::ExtraLedgerEntry => {
                        // ⚠ Keyed off the real template so each call site adds a
                        // DISTINCT unplanned entry. A single shared key would trip
                        // the duplicate check at the second call site instead, and
                        // this row would measure duplication rather than the
                        // planned-set membership it names.
                        ledger.record_emitted(owner, call_template_id ^ u64::MAX, call, record, false)?;
                    }
                    D5CloseoutMutation::Exact
                    | D5CloseoutMutation::SuppressLedgerEntry
                    | D5CloseoutMutation::SubstituteEmittedCallee => {}
                }
            }
            Ok(operand)
        }
}

impl<'a> Lowering<'a> {
        fn selected_call_target_words(
            builder: &mut FunctionBuilder<'_>,
            target: &units::DeclaredUnitCall,
        ) -> Result<(cranelift_codegen::ir::Value, cranelift_codegen::ir::Value), CraneliftBackendError> {
            // FuncRef is only local to the emitting function; two different
            // functions can assign the SAME ordinal to different callees. Read
            // the module-wide FuncId from its declared user name instead.
            let cranelift_codegen::ir::ExternalName::User(name_ref) =
                builder.func.dfg.ext_funcs[target.function].name
            else {
                return Err(backend_module(LoweringCause::PlannerInvariant, "selected call target has no module user identity".to_string()));
            };
            let user = &builder.func.params.user_named_funcs()[name_ref];
            if user.namespace != 0 {
                return Err(backend_module(LoweringCause::PlannerInvariant, "selected call target is outside the module function namespace".to_string()));
            }
            let callee_id = user.index;
            let body = builder.ins().iconst(
                types::I64, i64::from(target.origin.ticket_body_ordinal()),
            );
            let callee = builder.ins().iconst(types::I64, i64::from(callee_id));
            Ok((body, callee))
        }

        fn branch_on_selected_call_status(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            status: cranelift_codegen::ir::Value,
        ) -> Result<(), CraneliftBackendError> {
            let failed = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::NotEqual, status, 0,
            );
            let failure = builder.create_block();
            let continued = builder.create_block();
            builder.ins().brif(failed, failure, &[], continued, &[]);
            builder.switch_to_block(failure);
            builder.ins().return_(&[status]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            builder.seal_block(failure);
            builder.switch_to_block(continued);
            builder.seal_block(continued);
            Ok(())
        }

        pub(super) fn issue_selected_call_ticket(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            target: &units::DeclaredUnitCall,
        ) -> Result<cranelift_codegen::ir::Value, CraneliftBackendError> {
            let services = self.function_local.services_pointer.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "selected call has no published activation services".to_string())
            })?;
            let issue = self.function_local.selected_call_issue.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "selected call has no checked issuer helper".to_string())
            })?;
            let pointer_type = builder.func.dfg.value_type(services);
            let ticket = builder.create_sized_stack_slot(StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                std::mem::size_of::<crate::invocation_tickets::SelectedCallTicketV1>() as u32,
                3,
            ));
            let pointer = builder.ins().stack_addr(pointer_type, ticket, 0);
            let (body, callee) = Self::selected_call_target_words(builder, target)?;
            let call = builder.ins().call(issue, &[services, body, callee, pointer]);
            let [status] = builder.inst_results(call) else {
                return Err(backend_module(LoweringCause::PlannerInvariant, "selected issuer returned no status".to_string()));
            };
            let status = *status;
            self.branch_on_selected_call_status(builder, status)?;
            Ok(pointer)
        }

        fn consume_selected_call_ticket(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            ticket: cranelift_codegen::ir::Value,
            target: &units::DeclaredUnitCall,
        ) -> Result<(), CraneliftBackendError> {
            let (body, callee) = Self::selected_call_target_words(builder, target)?;
            self.consume_selected_call_ticket_expected(builder, ticket, body, callee)
        }

        fn consume_selected_call_ticket_expected(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            ticket: cranelift_codegen::ir::Value,
            body: cranelift_codegen::ir::Value,
            callee: cranelift_codegen::ir::Value,
        ) -> Result<(), CraneliftBackendError> {
            let services = self.function_local.services_pointer.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "selected gate has no published activation services".to_string())
            })?;
            let consume = self.function_local.selected_call_consume.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "selected gate has no checked consuming helper".to_string())
            })?;
            #[cfg(test)]
            let callee = if SELECTED_TICKET_GATE_MUTATION.with(std::cell::Cell::get)
                == SelectedTicketGateMutation::WrongTarget
            {
                SELECTED_TICKET_GATE_MUTATION_APPLIED.with(|cell| cell.set(cell.get() + 1));
                builder.ins().iadd_imm(callee, 1)
            } else {
                callee
            };
            let call = builder.ins().call(consume, &[services, ticket, body, callee]);
            let [status] = builder.inst_results(call) else {
                return Err(backend_module(LoweringCause::PlannerInvariant, "selected gate returned no status".to_string()));
            };
            let status = *status;
            self.branch_on_selected_call_status(builder, status)?;
            #[cfg(test)]
            if SELECTED_TICKET_GATE_MUTATION.with(std::cell::Cell::get)
                == SelectedTicketGateMutation::DuplicateConsume
            {
                SELECTED_TICKET_GATE_MUTATION_APPLIED.with(|cell| cell.set(cell.get() + 1));
                let duplicate = builder.ins().call(consume, &[services, ticket, body, callee]);
                let [status] = builder.inst_results(duplicate) else {
                    return Err(backend_module(LoweringCause::PlannerInvariant, "duplicate gate returned no status".to_string()));
                };
                let status = *status;
                self.branch_on_selected_call_status(builder, status)?;
            }
            Ok(())
        }

        /// Emit the direct call to a declared unit target.
        ///
        /// Returns the produced operand **and the exact `Inst` emitted for the
        /// call**. ⭐ The `Inst` is returned rather than kept in a `last_call` field
        /// (see also [`D5_EMITTED_DECLARATION_CALLS`])
        /// so that a caller which needs to attribute the emitted instruction has to
        /// take it from the emission itself; a stale side-channel would attribute
        /// one call site's instruction to another's token.
        pub(super) fn call_declared_unit_target(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            target: units::DeclaredUnitCall,
            inputs: &[LoweringOperand],
            selected_ticket: Option<cranelift_codegen::ir::Value>,
            #[cfg(test)] launch_ingress: Option<cranelift_codegen::ir::Value>,
        ) -> Result<(LoweringOperand, cranelift_codegen::ir::Inst), CraneliftBackendError> {
            // The consuming gate runs FIRST: not a single borrowed parameter,
            // capture, frame slot or effect may be read on a rejected ticket.
            if let Some(ticket) = selected_ticket {
                self.consume_selected_call_ticket(builder, ticket, &target)?;
            }
            // Compile-time result identity, resolved before the call. The callee
            // returns only its positional environment word; no code tag crosses
            // in the frame and no runtime lookup selects the body.
            // Keyed by the callee's own emission owner: a closure-argument
            // capturing worker returns the environment its own emission
            // built, with its static runs and its worker.
            let boundary_callee = match target.frame_owner {
                Some(PendingVisFrameOwner::Unit(callee)) => Some(callee),
                _ => None,
            };
            let boundary_closure = self
                .static_transition_plan
                .callee_boundary_closure_environment(boundary_callee, target.origin)?;
            let pending_region = self.pending_vis_record_protocol.as_ref()
                .zip(target.frame_owner)
                .map(|(protocol, frame)|
                    protocol.frame_region(frame, target.header.frame_bytes))
                .transpose()?
                .flatten();
            let payload_bytes =
                pending_region.map_or(target.header.frame_bytes, |region| region.frame_bytes);
            let payload = self.function_local.scratch.begin_payload(builder, payload_bytes);
            #[cfg(feature = "px8-ds-test-support")]
            if let Some(PendingVisFrameOwner::ResponseOwner(response)) = target.frame_owner {
                record_pending_vis_caller_payload_observation(
                    response, target.header.frame_bytes,
                    builder.func.sized_stack_slots[payload].size,
                );
            }
            if let Some(region) = pending_region {
                // A fresh callee frame has no pending Vis until its actual
                // construct site writes the whole record and then the member.
                let zero = builder.ins().iconst(types::I64, 0);
                builder.ins().stack_store(zero, payload, region.discriminant);
            }
            let mut input = 0usize;
            let mut result_offset = None;
            let mut trap_offset = None;
            for (slot, offset) in target.slots.iter().zip(&target.offsets) {
                let offset = i32::try_from(*offset).map_err(|_| {
                    backend_module(LoweringCause::Capacity, "callee slot offset exceeds addressable range".to_string())
                })?;
                match slot.kind {
                    AbiSlotKind::Parameter | AbiSlotKind::Capture => {
                        let value = inputs.get(input).ok_or_else(|| {
                            backend_module(LoweringCause::PlannerInvariant, "callee frame is missing a declared input".to_string())
                        })?;
                        let word = match value {
                            LoweringOperand::Carried(word) => word.word,
                            // Every declared-call Parameter/Capture slot is K:
                            // decode R before storing into the callee frame.
                            LoweringOperand::Residual(residual) => {
                                #[cfg(any(test, feature = "px8-ds-test-support"))]
                                record_residual_abi_decode();
                                self.decode_residual_child(builder, *residual)?.word
                            },
                            LoweringOperand::Specialized(Lowered::StaticResponseDeferred { site }) => {
                                let scope = self.function_local.grafted_spine_scope.ok_or_else(|| {
                                    backend_module(LoweringCause::PlannerInvariant, "a deferred host response reached a call outside a defined function scope".to_string())
                                })?;
                                #[cfg(feature = "px8-ds-test-support")]
                                let checked_origin = if PLACEHOLDER_NONOWNER_TARGET_MUTATION
                                    .with(std::cell::Cell::get) {
                                    let nonowner = self.static_transition_plan.emittable_units()?
                                        .into_iter()
                                        .find(|unit| unit.entry_origin() != target.origin
                                            && matches!(unit.definition(),
                                                crate::cranelift_backend::planning::AbiUnitDefinition::SchedulingEntry { .. }))
                                        .ok_or_else(|| backend_module(LoweringCause::PlannerInvariant,
                                            "placeholder non-owner mutation found no scheduling-entry target".to_string(),
                                        ))?;
                                    PLACEHOLDER_NONOWNER_TARGET_APPLICATIONS.with(|count|
                                        count.set(count.get() + 1));
                                    nonowner.entry_origin()
                                } else { target.origin };
                                #[cfg(not(feature = "px8-ds-test-support"))]
                                let checked_origin = target.origin;
                                if !self.static_transition_plan.static_response_placeholder_mint_licensed(
                                    *site, scope, checked_origin, slot,
                                )? {
                                    return Err(backend_module(LoweringCause::PlannerInvariant,
                                        "a deferred host response may only mint owner parameter zero at its licensed site".to_string(),
                                    ));
                                }
                                // The unique zero mint: this exact owner never
                                // reads or forwards its declared parameter zero.
                                builder.ins().iconst(types::I64, 0)
                            }
                            LoweringOperand::Specialized(value) => {
                                // ⚠ **`target.origin` is the CALLEE's scheduling
                                // entry**, and what still arrives specialized here
                                // is what no earlier crossing took.
                                //
                                // ⛔ **The two earlier crossings are NOT the same
                                // mechanism, and conflating them is what this
                                // comment used to do.** `lower_expr`'s
                                // direct-closure-callee arm carries each input at
                                // its exact caller-side occurrence. The source
                                // machine's call path carries its inputs at ONE
                                // common transfer coordinate with no per-argument
                                // pairing — inert, because an aggregate carries and
                                // is preflighted against its own producer
                                // authority, and a non-aggregate queries no
                                // aggregate ownership.
                                //
                                // MEASURED after both, `--nocapture
                                // --test-threads=1` over the whole suite: 137
                                // `BorrowedNativeValue`, 137 `CapabilityToken`, 42
                                // `Int` and 1 `Bool` `Parameter`s, plus 55 `Int`
                                // `Capture`s — all non-aggregate, so a
                                // `NonAggregate` request takes the caller's tag,
                                // consults no planned record and enters neither `E`
                                // nor `R`. The origin is not load-bearing for any
                                // of them. **No aggregate `Capture` reaches here at
                                // all**, so the capture-authority witness does not
                                // exist.
                                //
                                // ⛔ The one remaining aggregate population is
                                // **`Constructor` `Parameter`s from
                                // `call_static_worker`** (traced by backtrace, not
                                // inferred). They reach this fallback and
                                // **self-authorize**: each carries its own producer
                                // occurrence, so the coordinate below is not the
                                // authority its ownership record is resolved at.
                                //
                                // ⚠ No guard here refusing aggregates: measured, it
                                // would refuse those 97 inputs, which compile today.
                                #[cfg(test)]
                                if value.source_aggregate_producer().is_some() {
                                    SELF_AUTHORIZED_FALLBACK_REACHES
                                        .with(|n| n.set(n.get().saturating_add(1)));
                                }
                                self.transfer_into_carrier(
                                    builder,
                                    self.callee_scheduling_origin_under_mutation(target.origin),
                                    value,
                                )?
                                .word
                            }
                        };
                        builder.ins().stack_store(word, payload, offset);
                        input += 1;
                    }
                    AbiSlotKind::Control | AbiSlotKind::Store => {
                        let zero = builder.ins().iconst(types::I64, 0);
                        builder.ins().stack_store(zero, payload, offset);
                    }
                    AbiSlotKind::Trap => {
                        #[cfg(any(test, feature = "px8-ds-test-support"))]
                        let zero = match TRAP_CALLER_PROTOCOL_MUTATION
                            .with(std::cell::Cell::get)
                        {
                            TrapCallerProtocolMutation::LeaveStaleTrap => {
                                builder.ins().iconst(types::I64, 1)
                            }
                            TrapCallerProtocolMutation::Exact
                            | TrapCallerProtocolMutation::ReadResultBeforeTrap
                            | TrapCallerProtocolMutation::LoadResultBeforeTrapGuard => {
                                builder.ins().iconst(types::I64, 0)
                            }
                        };
                        #[cfg(not(any(test, feature = "px8-ds-test-support")))]
                        let zero = builder.ins().iconst(types::I64, 0);
                        builder.ins().stack_store(zero, payload, offset);
                        trap_offset = Some(offset);
                    }
                    AbiSlotKind::Result => {
                        #[cfg(any(test, feature = "px8-ds-test-support"))]
                        if matches!(
                            TRAP_CALLER_PROTOCOL_MUTATION.with(std::cell::Cell::get),
                            TrapCallerProtocolMutation::ReadResultBeforeTrap
                                | TrapCallerProtocolMutation::LoadResultBeforeTrapGuard
                        ) {
                            let false_word = builder.ins().iconst(types::I64, 0);
                            builder.ins().stack_store(false_word, payload, offset);
                        }
                        result_offset = Some(offset);
                    }
                }
            }
            if input != inputs.len() {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "caller supplied inputs absent from the callee descriptor".to_string(),
                ));
            }
            let pointer_type = builder.func.dfg.value_type(
                self.function_local
                    .services_pointer
                    .ok_or_else(|| backend_module(LoweringCause::PlannerInvariant, "unit call has no services pointer".to_string()))?,
            );
            let slots = builder.ins().stack_addr(pointer_type, payload, 0);
            let envelope = self.function_local.scratch.payload_header(builder, payload);
            builder.ins().stack_store(
                slots,
                envelope,
                crate::activation_services::UNIT_CALL_FRAME_SLOTS,
            );
            let services = self
                .function_local
                .services_pointer
                .expect("services pointer checked above");
            let exact_host_dispatch_context =
                self.function_local.host_dispatch_context.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant, "unit call has no direct host-dispatch context".to_string())
                })?;
            #[cfg(test)]
            let host_dispatch_context = if launch_ingress.is_some()
                && PROCESS_SLOT_MUTATION.with(std::cell::Cell::get)
                    == ProcessSlotMutation::ReintroduceLaunchIngress
            {
                // This is the deliberately forbidden half of the AC-14 control:
                // unlike the retained direct context, this value is explicitly
                // sourced from the root adapter's launch-ingress parameter.
                launch_ingress.expect("the root adapter supplied launch ingress")
            } else {
                HOST_CONTEXT_PROPAGATION_MUTATION.with(|cell| match cell.get() {
                    HostContextPropagationMutation::Exact => exact_host_dispatch_context,
                    HostContextPropagationMutation::ServicesPointer if launch_ingress.is_none() => {
                        services
                    }
                    HostContextPropagationMutation::NativeIntArena if launch_ingress.is_none() => self
                        .function_local
                        .native_int_arena
                        .expect("unit native-int arena is bound"),
                    HostContextPropagationMutation::BoundaryArena if launch_ingress.is_none() => self
                        .function_local
                        .boundary_arena
                        .expect("unit boundary arena is bound"),
                    HostContextPropagationMutation::Null if launch_ingress.is_none() => {
                        builder.ins().iconst(pointer_type, 0)
                    }
                    HostContextPropagationMutation::LaunchIngress => {
                        launch_ingress.unwrap_or(exact_host_dispatch_context)
                    }
                    HostContextPropagationMutation::ServicesPointer
                    | HostContextPropagationMutation::NativeIntArena
                    | HostContextPropagationMutation::BoundaryArena
                    | HostContextPropagationMutation::Null => exact_host_dispatch_context,
                })
            };
            #[cfg(not(test))]
            let host_dispatch_context = exact_host_dispatch_context;
            builder.ins().stack_store(
                host_dispatch_context,
                envelope,
                crate::activation_services::UNIT_CALL_FRAME_HOST_DISPATCH_CONTEXT,
            );
            let envelope = builder.ins().stack_addr(pointer_type, envelope, 0);
            let call = builder.ins().call(target.function, &[envelope, services]);
            let callee = Self::decode_direct_callee(builder.func, call)?;
            self.tail_calls.record_frame(
                callee,
                self_tail_call::UnitFrameLayout::new(
                    &target.slots,
                    &target.offsets,
                    pending_region.is_some(),
                )?,
            );
            self.function_local.grafted_spine_calls.push(
                PendingGraftedSpineCall::new(
                    call,
                    self.function_local.grafted_spine_call_source,
                    self.function_local.grafted_spine_call_kind,
                ),
            );
            let [unit_status] = builder.inst_results(call) else {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "internal unit call did not return exactly one word".to_string(),
                ));
            };
            let unit_status = *unit_status;
            let failed = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::NotEqual,
                unit_status,
                0,
            );
            let failure_block = builder.create_block();
            let trap_check_block = builder.create_block();
            let status_guard = builder
                .ins()
                .brif(failed, failure_block, &[], trap_check_block, &[]);
            builder.switch_to_block(failure_block);
            builder.ins().return_(&[unit_status]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            builder.seal_block(failure_block);
            builder.switch_to_block(trap_check_block);
            builder.seal_block(trap_check_block);
            let trap_offset = trap_offset.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "callee frame declares no trap slot".to_string())
            })?;
            let result_offset = result_offset.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant, "callee frame declares no result slot".to_string())
            })?;
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            if TRAP_CALLER_PROTOCOL_MUTATION.with(std::cell::Cell::get)
                == TrapCallerProtocolMutation::ReadResultBeforeTrap
            {
                let word = builder.ins().stack_load(types::I64, payload, result_offset);
                return Ok((LoweringOperand::Carried(CarriedBoundaryWord { word }), call));
            }
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            let early_result = (TRAP_CALLER_PROTOCOL_MUTATION.with(std::cell::Cell::get)
                == TrapCallerProtocolMutation::LoadResultBeforeTrapGuard)
                .then(|| builder.ins().stack_load(types::I64, payload, result_offset));
            let trap_word = builder.ins().stack_load(types::I64, payload, trap_offset);
            let cranelift_codegen::ir::ValueDef::Result(trap_load, _) =
                builder.func.dfg.value_def(trap_word) else {
                return Err(backend_module(LoweringCause::PlannerInvariant, "unit TrapWord did not come from its callee frame".to_string()));
            };
            let trapped = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::NotEqual,
                trap_word,
                0,
            );
            let trap_block = builder.create_block();
            let result_block = builder.create_block();
            let trap_guard = builder.ins().brif(trapped, trap_block, &[], result_block, &[]);
            builder.switch_to_block(trap_block);
            match self.function_local.trap_exit {
                Some(TrapExitAuthority::UnitFrame { slots, trap_offset }) => {
                    #[cfg(test)]
                    px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::UnitTrapWordPropagated {
                        seat: PlannedTrapSeat::UnitTrapWord,
                        identity_preserved: true,
                    });
                    builder
                        .ins()
                        .store(MemFlags::trusted(), trap_word, slots, trap_offset);
                    // Status zero is still a trap here: the unit-frame slot now
                    // holds TrapWord, and the caller reads that slot before Result.
                    let no_result = builder.ins().iconst(types::I64, 0);
                    builder.ins().return_(&[no_result]);
                    self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                }
                Some(TrapExitAuthority::Root {
                    process_sentinel: true,
                    ..
                }) => {
                    #[cfg(test)]
                    px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::UnitTrapWordPropagated {
                        seat: PlannedTrapSeat::RootProcessSentinel,
                        identity_preserved: true,
                    });
                    let process_trap = signed_root_trap_token(builder, trap_word);
                    builder.ins().return_(&[process_trap]);
                    self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                }
                Some(TrapExitAuthority::Root {
                    process_sentinel: false,
                    ..
                }) => {
                    #[cfg(test)]
                    px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::UnitTrapWordPropagated {
                        seat: PlannedTrapSeat::RootTrapToken,
                        identity_preserved: true,
                    });
                    let shifted = builder.ins().ishl_imm(
                        trap_word,
                        crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT,
                    );
                    let root_token = builder.ins().bor_imm(
                        shifted,
                        crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG,
                    );
                    builder.ins().return_(&[root_token]);
                    self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                }
                None => {
                    return Err(backend_module(LoweringCause::PlannerInvariant,
                        "trap branch has no generated-unit TrapWord lane".to_string(),
                    ));
                }
            }
            builder.seal_block(trap_block);
            builder.switch_to_block(result_block);
            builder.seal_block(result_block);
            if let (Some(source), Some(destination)) = (
                pending_region,
                self.function_local.pending_vis_frame,
            ) {
                // Copy up only after both status and Trap checks. The callee
                // frame is caller-owned but dies when this call site returns;
                // no pointer into it crosses the function boundary.
                let member = builder.ins().stack_load(types::I64, payload, source.discriminant);
                let cranelift_codegen::ir::ValueDef::Result(member_load, _) =
                    builder.func.dfg.value_def(member) else {
                    return Err(backend_module(LoweringCause::PlannerInvariant, "pending-Vis member did not come from its callee frame".to_string()));
                };
                let present = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::NotEqual, member, 0,
                );
                let copy = builder.create_block();
                let ready = builder.create_block();
                let copy_guard = builder.ins().brif(present, copy, &[], ready, &[]);
                self.function_local.pending_vis_copy_sites.push(PendingVisCopySite {
                    call, copy_guard, source, destination: destination.region,
                });
                builder.switch_to_block(copy);
                let mut copy_facts = Vec::new();
                let mut copy_words = |builder: &mut FunctionBuilder<'_>,
                                  start: i32, end: i32, words: u32| -> Result<(), CraneliftBackendError> {
                    for index in 0..words {
                        let delta = i32::try_from(index.checked_mul(8)
                            .ok_or_else(|| backend_module(LoweringCause::Capacity, "pending-Vis copy offset exhausted".to_string()))?)
                            .map_err(|_| backend_module(LoweringCause::Capacity, "pending-Vis copy offset exceeds range".to_string()))?;
                        let from = start.checked_add(delta)
                            .ok_or_else(|| backend_module(LoweringCause::Capacity, "pending-Vis source offset exhausted".to_string()))?;
                        let to = end.checked_add(delta)
                            .ok_or_else(|| backend_module(LoweringCause::Capacity, "pending-Vis destination offset exhausted".to_string()))?;
                        let value = builder.ins().stack_load(types::I64, payload, from);
                        let cranelift_codegen::ir::ValueDef::Result(load, _) =
                            builder.func.dfg.value_def(value) else {
                            return Err(backend_module(LoweringCause::PlannerInvariant, "pending-Vis copy did not load the callee frame".to_string()));
                        };
                        let inst = builder.ins().store(MemFlags::trusted(), value, destination.slots, to);
                        copy_facts.push(PendingVisSlotStore {
                            inst, offset: to,
                            source: PendingVisStoreSource::Copied {
                                load, source: payload, source_region: source,
                                source_offset: from,
                                call, status_guard, trap_guard,
                                trap_load, trap_offset,
                                member_load, member_offset: source.discriminant,
                                copy_guard,
                            },
                        });
                    }
                    Ok(())
                };
                // Shared frames take the maximum over their *own* chains.
                // This target may belong to fewer chains than its caller;
                // copy only their common planned positions, never a global
                // width or an uninitialized word beyond the callee's tail.
                let common_words = |source_start: i32, source_end: i32,
                                    dest_start: i32, dest_end: i32|
                    -> Result<u32, CraneliftBackendError> {
                    let source_bytes = source_end.checked_sub(source_start)
                        .ok_or_else(|| backend_module(LoweringCause::PlannerInvariant, "pending-Vis source region is inverted".to_string()))?;
                    let dest_bytes = dest_end.checked_sub(dest_start)
                        .ok_or_else(|| backend_module(LoweringCause::PlannerInvariant, "pending-Vis destination region is inverted".to_string()))?;
                    if source_bytes % 8 != 0 || dest_bytes % 8 != 0 {
                        return Err(backend_module(LoweringCause::PlannerInvariant, "pending-Vis region is not word-aligned".to_string()));
                    }
                    u32::try_from(source_bytes.min(dest_bytes) / 8)
                        .map_err(|_| backend_module(LoweringCause::Capacity, "pending-Vis copy width exceeds range".to_string()))
                };
                copy_words(builder, source.captures, destination.region.captures,
                    common_words(source.captures, source.continuation_inputs,
                        destination.region.captures, destination.region.continuation_inputs)?)?;
                let source_end = i32::try_from(source.frame_bytes)
                    .map_err(|_| backend_module(LoweringCause::Capacity, "pending-Vis source frame exceeds addressable range".to_string()))?;
                let dest_end = i32::try_from(destination.region.frame_bytes)
                    .map_err(|_| backend_module(LoweringCause::Capacity, "pending-Vis destination frame exceeds addressable range".to_string()))?;
                copy_words(builder, source.continuation_inputs,
                    destination.region.continuation_inputs,
                    common_words(source.continuation_inputs, source_end,
                        destination.region.continuation_inputs, dest_end)?)?;
                let member_store = builder.ins().store(MemFlags::trusted(), member,
                    destination.slots, destination.region.discriminant);
                copy_facts.push(PendingVisSlotStore {
                    inst: member_store, offset: destination.region.discriminant,
                    source: PendingVisStoreSource::Copied {
                        load: member_load, source: payload,
                        source_region: source, source_offset: source.discriminant,
                        call, status_guard, trap_guard,
                        trap_load, trap_offset,
                        member_load, member_offset: source.discriminant,
                        copy_guard,
                    },
                });
                self.function_local.pending_vis_slot_stores.extend(copy_facts);
                builder.ins().jump(ready, &[]);
                builder.seal_block(copy);
                builder.switch_to_block(ready);
                builder.seal_block(ready);
            }
            #[cfg(any(test, feature = "px8-ds-test-support"))]
            let word = early_result.unwrap_or_else(|| {
                builder.ins().stack_load(types::I64, payload, result_offset)
            });
            #[cfg(not(any(test, feature = "px8-ds-test-support")))]
            let word = builder.ins().stack_load(types::I64, payload, result_offset);
            self.function_local.scratch.end(payload);
            self.function_local.pending_call_result_obligations.push(PendingCallResultObligation {
                identity: target.result_contract.map(units::DeclaredResultContract::identity),
                realization_required: target.result_contract.is_some(),
                call,
                payload,
                status: unit_status,
                status_compare: failed,
                status_branch: status_guard,
                trap_word,
                trap_compare: trapped,
                trap_branch: trap_guard,
                result_word: word,
                frame_bytes: payload_bytes,
                trap_offset,
                result_offset,
            });
            if let Some(environment) = boundary_closure {
                let environment_word = CarriedBoundaryWord { word };
                self.refuse_private_recursive_residual(builder, environment_word)?;
                let captures = (0..environment.capture_words().len())
                    .map(|position| {
                        self.emit_carrier_field(builder, environment_word, position)
                            .map(LoweringOperand::Carried)
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                // The words are the descriptor's: a run word keeps its
                // coordinate, at the occurrence of the capture it replaces.
                let words = environment
                    .capture_words()
                    .iter()
                    .map(|word| match word {
                        crate::cranelift_backend::planning::ClosureCaptureWord::Occurrence(origin) => {
                            Ok(SplicedCaptureWord::Literal { origin: *origin })
                        }
                        crate::cranelift_backend::planning::ClosureCaptureWord::StaticArgumentRun {
                            argument, word, slot, ..
                        } => Ok(SplicedCaptureWord::Run {
                            argument: *argument,
                            word: *word,
                            slot: *slot,
                            origin: self.static_transition_plan.child_static_origin(
                                environment.seat(),
                                1 + *slot as usize,
                            )?,
                        }),
                    })
                    .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
                return Ok((
                    LoweringOperand::Specialized(Lowered::Closure {
                        captures,
                        words,
                        params: environment.params().to_vec(),
                        body: environment.body_origin(),
                        boundary_environment: Some(environment.record()),
                        // The code identity rides on the descriptor, so the
                        // receiving emission needs no override entry for it.
                        worker: environment.worker(),
                    }),
                    call,
                ));
            }
            Ok((LoweringOperand::Carried(CarriedBoundaryWord { word }), call))
        }
}

impl<'a> Lowering<'a> {
        /// **`RT-CONTSPEC-ACTIVATE` `4b` — decode the callee of an emitted direct
        /// call out of the finished CLIF.**
        ///
        /// ⭐ **This is the independent side of the emission gate.** It reads the
        /// instruction stream that was actually built: the instruction's
        /// `func_ref`, that ref's `ExtFuncData` name, and the function's own
        /// imported-user-name table, which `Module::declare_func_in_func` populates
        /// with `UserExternalName { namespace: 0, index: func_id }`. ⛔ Nothing here
        /// consults `continuation_calls`, the claim ledger's `resolved` map, or the
        /// `DeclaredUnitCall` that was handed to the emitter -- those are all
        /// downstream of the same resolution and comparing against one of them
        /// would be a re-run of the builder under test.
        ///
        /// ⛔ A non-direct call, a non-user name, or a foreign namespace is a
        /// rejection rather than a skip: an unattributable callee must not read as
        /// agreement.
        pub(super) fn decode_direct_callee(
            func: &Function,
            inst: cranelift_codegen::ir::Inst,
        ) -> Result<FuncId, CraneliftBackendError> {
            let cranelift_codegen::ir::InstructionData::Call { func_ref, .. } = func.dfg.insts[inst]
            else {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "an emitted continuation call site does not hold a direct call instruction"
                        .to_string(),
                ));
            };
            let cranelift_codegen::ir::ExternalName::User(name_ref) = func.dfg.ext_funcs[func_ref].name
            else {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "an emitted continuation call names a callee that is not a user function"
                        .to_string(),
                ));
            };
            let user = &func.params.user_named_funcs()[name_ref];
            if user.namespace != 0 {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "an emitted continuation call names a callee outside the module function namespace"
                        .to_string(),
                ));
            }
            Ok(FuncId::from_u32(user.index))
        }
}

impl<'a> Lowering<'a> {
    /// The carried counterpart of `unwrap_terminal_ret` for the process root:
    /// a constructor word whose checked identity is `ITree.Ret` is replaced by
    /// its one field. Every other word passes through unchanged.
    pub(super) fn strip_carried_terminal_ret(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        word: CarriedBoundaryWord,
    ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
        let ret_identity = self.static_transition_plan.synthesized_constructor_identity(
            SynthesizedConstructorRole::Fixed(SynthesizedFixedConstructorRole::ItreeRet),
        )?;
        let joined = builder.create_block();
        builder.append_block_param(joined, types::I64);
        let examine = builder.create_block();
        let constructor_word = builder.create_block();
        let unwrap = builder.create_block();
        let tag = builder
            .ins()
            .band_imm(word.word, crate::boundary_value::BOUNDARY_TAG_MASK as i64);
        let is_immediate_status = builder.ins().icmp_imm(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            tag,
            BoundaryTag::ImmediateExitStatus as i64,
        );
        builder
            .ins()
            .brif(is_immediate_status, joined, &[word.word.into()], examine, &[]);

        builder.switch_to_block(examine);
        let class = self.emit_carrier_class(builder, word)?;
        let is_constructor = builder.ins().icmp_imm(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            class,
            BoundaryClass::Constructor as i64,
        );
        builder
            .ins()
            .brif(is_constructor, constructor_word, &[], joined, &[word.word.into()]);

        builder.switch_to_block(constructor_word);
        let constructor = self.emit_carrier_tag(builder, word)?;
        let ret_tag = Self::carrier_identity_immediate(builder, ret_identity.tag_abi_word()?);
        let is_ret = builder.ins().icmp(
            cranelift_codegen::ir::condcodes::IntCC::Equal,
            constructor,
            ret_tag,
        );
        builder
            .ins()
            .brif(is_ret, unwrap, &[], joined, &[word.word.into()]);

        builder.switch_to_block(unwrap);
        let fields = self.emit_carrier_field_count(builder, word)?;
        Self::require_i64(builder, fields, 1);
        let answer = self.emit_carrier_field(builder, word, 0)?;
        builder.ins().jump(joined, &[answer.word.into()]);

        builder.switch_to_block(joined);
        Ok(CarriedBoundaryWord {
            word: builder.block_params(joined)[0],
        })
    }

    pub(super) fn unwrap_terminal_ret(&self, lowered: Lowered) -> Lowered {
        unwrap_terminal_ret_with_symbols(lowered, &self.process_symbols)
    }
}

fn unwrap_terminal_ret_with_symbols(
    mut lowered: Lowered,
    symbols: &crate::NativeProcessSymbols,
) -> Lowered {
    loop {
        match lowered {
            Lowered::Constructor {
                constructor,
                mut args,
                synthesized_identity,
                occurrence,
            } if constructor == symbols.itree_ret && args.len() == 1 => {
                match args.remove(0) {
                    ConstructorField::Specialized(inner) => lowered = inner,
                    // This function is infallible, so it cannot refuse; the
                    // decision it CAN take is to leave the wrapper on and
                    // keep the refusal with a consumer that is able to make
                    // one. Unwrapping would hand a caller expecting a value
                    // something with no value representation.
                    //
                    // **Re-derived now that a worker really can arrive
                    // here.** The original justification was that the read
                    // was infallible because nothing constructed a worker;
                    // that premise is gone, so the claim has to rest on
                    // where the intact constructor actually lands. Both
                    // reachable consumers fail closed on it:
                    // `emit_process_exit_status` answers its `-3`
                    // malformed-payload sentinel, and the scalar-pair join
                    // either routes into that same decoder or refuses with
                    // *"dynamic native arms must produce scalar Int
                    // values"*. Neither can mistake the wrapper for a
                    // value, which is what makes handing it back the
                    // conservative move rather than merely the unchanged
                    // one.
                    //
                    // **And the conservation close is behind both of
                    // them.** A worker field that nothing rebinds refuses
                    // before the root answer is emitted, so an intact
                    // wrapper carrying an unconsumed worker cannot appear
                    // in a shipped object at all — the two decoder
                    // refusals above are what happens on the way there,
                    // not the last line of defence.
                    field @ ConstructorField::StaticWorker { .. } => {
                        return Lowered::Constructor {
                            constructor,
                            synthesized_identity,
                            occurrence,
                            args: vec![field],
                        };
                    }
                }
            }
            lowered => return lowered,
        }
    }
}

impl<'a> Lowering<'a> {
        pub(super) fn emit_result(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            value: Lowered,
        ) -> Result<(cranelift_codegen::ir::Value, ResultDecoder), CraneliftBackendError> {
            if self.process_object {
                let _authority = self.mint_terminal_answer_authority()?;
                let value = self.unwrap_terminal_ret(value);
                let value = match value {
                    Lowered::ProcessExitStatus { value } => value,
                    value => self.emit_process_exit_status(builder, value)?,
                };
                return Ok((value, ResultDecoder::ProcessStatus));
            }
            match value {
                Lowered::Int { value, known } => {
                    let tag = self.native_int_tag(builder, value, known)?;
                    let arena = self.function_local.native_int_arena.ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant, "NativeResult", "Int result has no invocation arena")
                    })?;
                    let export = self.function_local.native_int_export.ok_or_else(|| {
                        unsupported(LoweringCause::PlannerInvariant, "NativeResult", "Int result has no export support function")
                    })?;
                    #[cfg(test)]
                    if self.native_int_mutation == NativeIntLoweringMutation::SuppressTerminalExport {
                        return Ok((value, ResultDecoder::Int));
                    }
                    let call = builder.ins().call(export, &[arena, tag, value]);
                    Self::require_i64(builder, builder.inst_results(call)[0], 0);
                    #[cfg(test)]
                    if self.native_int_mutation == NativeIntLoweringMutation::CorruptTerminalExport {
                        let invalid = builder.ins().iconst(types::I64, 7);
                        builder.ins().store(
                            MemFlags::trusted(),
                            invalid,
                            arena,
                            crate::native_int_clif::ARENA_FINAL_TAG,
                        );
                    }
                    Ok((value, ResultDecoder::Int))
                }
                Lowered::Bool { value, .. } => Ok((value, ResultDecoder::Bool)),
                value => {
                    let ground = self.ground_value(value)?;
                    let token = self.intern_result(ground);
                    Ok((
                        builder.ins().iconst(types::I64, token),
                        ResultDecoder::Table,
                    ))
                }
            }
        }
}

impl<'a> Lowering<'a> {
        pub(super) fn emit_process_exit_status(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            value: Lowered,
        ) -> Result<cranelift_codegen::ir::Value, CraneliftBackendError> {
            let status = self.decode_process_exit_status(builder, value);
            self.return_exit_sentinel(builder, status)
        }

        pub(super) fn return_exit_sentinel(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            status: cranelift_codegen::ir::Value,
        ) -> Result<cranelift_codegen::ir::Value, CraneliftBackendError> {
            let negative = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::SignedLessThan,
                status,
                0,
            );
            let sentinel = builder.create_block();
            let decoded = builder.create_block();
            builder.ins().brif(negative, sentinel, &[], decoded, &[]);
            builder.switch_to_block(sentinel);
            // Every negative status already has bit 63 set, so this is the
            // identity on this block. It gives the return the provably
            // nonzero form the finished-Result verifier admits; the Abort
            // registration below is what the checked-frame validator reads.
            let abort = builder.ins().bor_imm(status, i64::MIN);
            builder.ins().return_(&[abort]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            builder.switch_to_block(decoded);
            Ok(status)
        }

        fn decode_process_exit_status(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            value: Lowered,
        ) -> cranelift_codegen::ir::Value {
            let Lowered::Constructor {
                constructor, args, ..
            } = value
            else {
                return builder.ins().iconst(types::I64, -2);
            };
            if constructor == self.process_symbols.exit_success {
                return if args.is_empty() {
                    builder.ins().iconst(types::I64, 0)
                } else {
                    builder.ins().iconst(types::I64, -2)
                };
            }
            if constructor != self.process_symbols.exit_failure {
                return builder.ins().iconst(types::I64, -2);
            }
            // A worker field joins the malformed-payload sentinel rather than
            // getting its own: this decoder answers with a status word and has no
            // way to refuse, so the conservative move is the value that already
            // means "this is not a decodable exit status".
            let Ok(args) = specialized_fields_at(&args, "an exit status payload field") else {
                return builder.ins().iconst(types::I64, -3);
            };
            let Ok([payload]) = <Vec<Lowered> as TryInto<[Lowered; 1]>>::try_into(args) else {
                return builder.ins().iconst(types::I64, -3);
            };
            let Lowered::Int { known, .. } = &payload else {
                return builder.ins().iconst(types::I64, -3);
            };
            if let Some(code) = *known {
                let mapping = crate::process_exit_status(crate::ProcessExitCode::Failure(code));
                return builder.ins().iconst(
                    types::I64,
                    if mapping.trap_report.is_some() {
                        -3
                    } else {
                        i64::from(mapping.status)
                    },
                );
            }
            let Ok((value, valid_int)) = self.narrow_native_int_u64(builder, &payload) else {
                return builder.ins().iconst(types::I64, -3);
            };
            let zero = builder.ins().iconst(types::I64, 0);
            let one = builder.ins().iconst(types::I64, 1);
            let max = builder.ins().iconst(types::I64, 255);
            let malformed = builder.ins().iconst(types::I64, -3);
            let is_zero =
                builder
                    .ins()
                    .icmp(cranelift_codegen::ir::condcodes::IntCC::Equal, value, zero);
            let positive = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::UnsignedGreaterThan,
                value,
                zero,
            );
            let within_max = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::UnsignedLessThanOrEqual,
                value,
                max,
            );
            let is_zero = builder.ins().band(valid_int, is_zero);
            let valid = builder.ins().band(valid_int, positive);
            let valid = builder.ins().band(valid, within_max);
            let nonzero = builder.ins().select(valid, value, malformed);
            builder.ins().select(is_zero, one, nonzero)
        }
}

#[cfg(test)]
mod tests {
    //! `RT-EMITTER-CALLS-RETURNS-SPLIT` `D2` -- the companion test move. This
    //! one test's primary discriminated property is the declared-call
    //! emission this file owns (D0 ledger AC-2, Addendum 13,
    //! `docs/program/issues/RT-EMITTER-CALLS-RETURNS-SPLIT.md`); moved here
    //! verbatim from `core/tests/control.rs`, item-11/12/13-D1's precedent.
    //! Its two fixtures (`new_object_module`, `test_only_distinguished_root_
    //! join_plan`) are shared far beyond this one test -- 19 and 24 call
    //! sites in `control.rs` alone -- so per the established discipline they
    //! stay at their existing LCA (`crate::cranelift_backend::artifact`/
    //! `test_support`) rather than moving or widening; this module names its
    //! own dependency on them explicitly (AC-8 class 2), the same shape
    //! `core/tests/mod.rs` and `source.rs`'s own `tests` module already use.
    //! `compile_expr_into_module` is imported the same way -- it stays owned
    //! by `core.rs`, a sibling module now rather than an ancestor, so the
    //! reach that used to come free by descent needs spelling out.

    use super::*;
    use crate::cranelift_backend::artifact::new_object_module_for_lowering_tests as new_object_module;
    use crate::cranelift_backend::lowering::core::compile_expr_into_module;
    use crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan;
    use crate::{RuntimeLowerabilityStatus, RuntimeSymbolMetadata};

    /// Promise class: durable invariant (spec/40-runtime/45-native-backend.md).
    /// MEASURED: the production Ret unwrap leaves a lookalike wrapped and
    /// unwraps the resolved Ret despite its unrelated spelling.
    /// CLAIMED: lowering consumes the checked Ret role, not a suffix.
    /// THE GAP: this exercises the lowered Ret consumer, not every lowering
    /// branch that interprets a constructor role.
    #[test]
    fn terminal_ret_unwrap_uses_resolved_role_not_spelling() {
        let mut symbols = crate::NativeProcessSymbols::legacy_prelude();
        symbols.itree_ret = "ctor:checked::Session::Return".to_string();
        let wrap = |constructor: &str| Lowered::Constructor {
            constructor: constructor.to_string(),
            synthesized_identity: None,
            occurrence: None,
            args: vec![ConstructorField::Specialized(Lowered::String(
                "answer".to_string(),
            ))],
        };
        assert!(matches!(
            unwrap_terminal_ret_with_symbols(wrap(concat!("ctor:other::ITree", "::Ret")), &symbols),
            Lowered::Constructor { .. }
        ));
        assert!(matches!(
            unwrap_terminal_ret_with_symbols(wrap(&symbols.itree_ret), &symbols),
            Lowered::String(answer) if answer == "answer"
        ));
    }

    /// **`RT-DECL-CLOSURE-PORT` `D6` — a functionized recursive declaration ACCEPTS
    /// a changing argument constructor through its one `ValueWord` parameter.**
    ///
    /// ⭐⭐ **This row was `recursive_declaration_shape_change_hits_typed_boundary`,
    /// a negative, and `D6` inverted it — under the frame's explicit direction, not
    /// as a convenience.** The fixture calls a recursive transparent declaration
    /// with `Option::None` at the entry and `Option::Some(Int)` at the recursive
    /// site.
    ///
    /// The retired same-function CFG route required one fixed run of specialized
    /// block parameters to represent every loop iteration. A functionized call
    /// holds a different representation contract:
    /// every declared parameter is one `AbiSlotKind::Parameter` with
    /// `AbiCarrier::ValueWord`, the descriptor is independent of the particular
    /// runtime constructor, and each actual argument is transferred through the
    /// boundary encoder at the call. ⇒ `None` and `Some(Int)` are **two lawful
    /// values of one declared slot**, not an ABI shape disagreement.
    ///
    /// The retired route's representation guard is deliberately not carried into
    /// the declared-call path. The separate negative the frame requires — a
    /// genuinely non-transferable value graph — is retained and unaffected:
    /// `c1_d5_a_closure_is_inadmissible_at_the_root_and_at_every_depth` here, and
    /// the root/depth admission rows in `constructors.rs`. This row proves the
    /// restriction was an implementation artefact of the retired lane; those prove
    /// the real boundary still refuses.
    ///
    /// **Promise class: durable invariant.** The subject is that one declared
    /// `ValueWord` slot admits two constructors of one type. It reds if the
    /// declared-call path ever acquires a per-constructor shape predicate.
    #[test]
    fn d6_a_functionized_recursive_declaration_accepts_a_changing_argument_constructor() {
        let symbol = "decl:fixture::Loop::run".to_string();
        let declaration = RuntimeDeclaration {
            symbol: symbol.clone(),
            kind: RuntimeDeclarationKind::Transparent {
                body: RuntimeExpr::Closure {
                    captures: Vec::new(),
                    params: vec!["state".to_string()],
                    body: Box::new(RuntimeExpr::Call {
                        callee: Box::new(RuntimeExpr::DeclarationRef {
                            symbol: symbol.clone(),
                        }),
                        args: vec![RuntimeExpr::Construct {
                            constructor: "ctor:fixture::Option::Some".to_string(),
                            args: vec![RuntimeExpr::Value(RuntimeValue::Int((1).into()))],
                        }],
                    }),
                },
            },
            metadata: RuntimeSymbolMetadata {
                lowerability: Some(RuntimeLowerabilityStatus::Supported),
                ..RuntimeSymbolMetadata::empty()
            },
        };
        let entry = RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::DeclarationRef {
                symbol: symbol.clone(),
            }),
            args: vec![RuntimeExpr::Construct {
                constructor: "ctor:fixture::Option::None".to_string(),
                args: Vec::new(),
            }],
        };
        let declarations = BTreeMap::from([(symbol.as_str(), &declaration)]);
        let result = compile_expr_into_module(
            new_object_module("px8l-recursive-shape").unwrap(),
            "ken_px8l_recursive_shape",
            Linkage::Export,
            &entry,
            &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
            declarations,
            None,
            true,
            None,
            Some(test_only_distinguished_root_join_plan()),
            None,
        );
        // ⚠ Reported with the error attached rather than as a bare `is_ok`: this
        // fixture could fail closed for several reasons upstream of the one the row
        // is about, and "it still refuses" and "it refuses for a NEW reason" are
        // different findings that an unadorned assertion would merge.
        if let Err(error) = &result {
            panic!(
                "D6: a functionized recursive declaration must accept `None` at the entry and \
                 `Some(Int)` at the recursive site -- they are two lawful values of one declared \
                 `ValueWord` slot. If this is the old `changes its native argument representation` \
                 refusal, the declaration has regressed to the retired monolithic contract. \
                 If it is anything else, it is a new refusal on the \
                 declared-call path and must be reported, not accommodated: {error:?}"
            );
        }
    }
}

/// The record tag of a closure-argument flow carrier `[Label, Child]`. It is
/// distinct from the recursive-position residual's tag 1, so neither private
/// record is mistaken for the other.
const CLOSURE_ARGUMENT_FLOW_TAG: u64 = 2;
use crate::cranelift_backend::planning::{ClosureArgumentFlowApplication, ClosureArgumentFlowRole};

/// The fail-closed answer for an application of a flow formal that reached a
/// route other than the labelled select (leader `evt_4v3ckhc6ffyxj`).
/// A flow application reached by a lowering route other than the labelled
/// select. The route is named so each guard's refusal is distinguishable.
pub(super) fn closure_argument_flow_consumer_refusal(route: &str) -> CraneliftBackendError {
    unsupported(
        LoweringCause::Fragment,
        "ClosureArgument",
        format!(
            "a closure-argument flow application on the {route} route is not rewritten to the labelled select"
        ),
    )
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    /// Test-support arm marker (env `KEN_SPENT_FLOW_ARM_MARKER` at compile
    /// time): the imported `write` the selected arm calls before its member.
    static FLOW_ARM_MARKER_WRITE: std::cell::Cell<Option<cranelift_module::FuncId>> =
        const { std::cell::Cell::new(None) };
}

/// Declare (or clear) the arm marker's imported `write` for one module.
#[cfg(feature = "px8-ds-test-support")]
pub(super) fn declare_flow_arm_marker<M: cranelift_module::Module>(
    module: &mut M,
) -> Result<(), CraneliftBackendError> {
    let declared = if std::env::var_os("KEN_SPENT_FLOW_ARM_MARKER").is_some() {
        let pointer = module.target_config().pointer_type();
        let mut signature = module.make_signature();
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(pointer));
        signature.params.push(AbiParam::new(types::I64));
        signature.returns.push(AbiParam::new(types::I64));
        Some(
            module
                .declare_function("write", cranelift_module::Linkage::Import, &signature)
                .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?,
        )
    } else {
        None
    };
    FLOW_ARM_MARKER_WRITE.with(|cell| cell.set(declared));
    Ok(())
}

impl<'a> Lowering<'a> {
        /// Construct the flow word of one lexical member at its own occurrence
        /// (Architect `evt_33f3z0fvm7xtb` point 2). The member's paired
        /// environment record is emitted unchanged and wrapped as
        /// `[Label, Child]`. The label names the member together with the
        /// worker that runs it, so a member capturing a static closure argument
        /// is dispatched to the worker of the scope that constructed it.
        pub(super) fn closure_argument_flow_word(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            member: StaticOriginId,
            spliced: &super::core::SplicedClosureCaptures,
            worker: Option<ClosureArgumentSpecializationId>,
        ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
            let owner = self.defining_emission_owner.ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                    "a closure-argument flow member is constructed outside a declared owner")
            })?;
            let carrier = self.static_transition_plan
                .closure_argument_flow_carrier(owner, member)?
                .clone();
            let environment = self.static_transition_plan
                .boundary_closure_environment_by_record(carrier.child)?;
            if environment.seat() != member || environment.owner() != owner {
                return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                    "a closure-argument flow carrier names another member's environment record"));
            }
            if worker != environment.worker() {
                return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                    "a closure-argument flow member's worker disagrees with its environment record"));
            }
            let label = carrier.label.ok_or_else(|| {
                unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                    "a closure-argument flow member is constructed under a replaced declaration")
            })?;
            let child = self.emit_boundary_closure_environment(
                builder, &environment, &spliced.operands, &spliced.words,
            )?;
            let record = carrier.record;
            let label = i64::from(label);
            let label_value = builder.ins().iconst(types::I64, label);
            let label_word = self.transfer_into_carrier(builder, member,
                &Lowered::Int { value: label_value, known: Some(label) })?;
            let wrapped = self.emit_checked_aggregate_alloc(
                builder, GovernedAllocationSite::CarriedConstructor,
                record, PlannedAggregateShape::Record, BoundaryClass::Record,
                carrier.roles().len(),
            )?;
            self.emit_carrier_store_tag_id(builder, wrapped, CLOSURE_ARGUMENT_FLOW_TAG)?;
            self.emit_carrier_store_field(builder, wrapped,
                carrier.role_index(ClosureArgumentFlowRole::Label)?, label_word)?;
            self.emit_carrier_store_field(builder, wrapped,
                carrier.role_index(ClosureArgumentFlowRole::Child)?, child)?;
            Ok(wrapped)
        }

        /// Lower one application of a flow formal through the labelled select.
        /// The formal is evaluated first, then every argument of every layer,
        /// once and in written order, before the switch.
        pub(super) fn lower_closure_argument_flow_application(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            parent: SourceParent,
            application: ClosureArgumentFlowApplication,
            callee: SourceOccurrence<'_>,
            args: &[RuntimeExpr],
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let mut calls = vec![(parent, args)];
            let mut formal = callee;
            for _ in 1..application.layers {
                let RuntimeExpr::Call { callee, args } = formal.expr else {
                    return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                        "a closure-argument flow application has fewer calls than its plan"));
                };
                // The inner call is entered here, not through `lower_expr`.
                self.enter_source_occurrence_plan(formal.static_origin)?;
                let call = formal.parent();
                calls.push((call, args));
                formal = self.child_occurrence(call, 0, callee)?;
            }
            calls.reverse();
            let word = match self.lower_expr(builder, formal, env)? {
                LoweringOperand::Carried(word) => word,
                LoweringOperand::Residual(residual) => self.decode_residual_child(builder, residual)?,
                LoweringOperand::Specialized(_) => {
                    return Err(unsupported(
                        LoweringCause::PlannerInvariant,
                        "ClosureArgument",
                        "a closure-argument flow formal is not bound to a carried boundary word",
                    ))
                }
            };
            let inputs = calls
                .into_iter()
                .map(|(call, args)| {
                    args.iter()
                        .enumerate()
                        .map(|(position, arg)| {
                            let arg = self.child_occurrence(call, 1 + position, arg)?;
                            self.lower_expr(builder, arg, env)
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .collect::<Result<Vec<_>, _>>()?;
            self.with_grafted_spine_call_source(parent.static_origin, |this| {
                this.emit_closure_argument_flow_select(builder, application, word, &inputs)
            })
        }

        /// The closure-argument flow select: read the label of a flow of two
        /// or more members and dispatch to that arm's member, through its
        /// capturing worker or its own body unit, with the captures decoded
        /// from its paired environment record. Code identity
        /// is compile-time; the runtime word supplies the label and captures.
        fn emit_closure_argument_flow_select(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            application: ClosureArgumentFlowApplication,
            word: CarriedBoundaryWord,
            inputs: &[Vec<LoweringOperand>],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let (first, rest) = inputs.split_first().ok_or_else(|| unsupported(
                LoweringCause::PlannerInvariant, "ClosureArgument",
                "a closure-argument flow application has no argument layer",
            ))?;
            let (declaration, position) = (application.declaration, application.position);
            let flow_arms = self.static_transition_plan
                .closure_argument_flow_arms(declaration, position)?;
            let mut arms = Vec::with_capacity(flow_arms.len());
            for (ordinal, &(member, worker)) in flow_arms.iter().enumerate() {
                let label = u32::try_from(ordinal).map_err(|_| unsupported(
                    LoweringCause::Capacity, "ClosureArgument",
                    "a closure-argument flow has more select arms than the label space",
                ))?;
                let carriers = self.static_transition_plan
                    .closure_argument_flow_arm_carriers(declaration, position, label);
                let first = carriers.first().ok_or_else(|| unsupported(
                    LoweringCause::PlannerInvariant, "ClosureArgument",
                    "a closure-argument flow arm has no exactly paired environment record",
                ))?;
                let environment = self.static_transition_plan
                    .boundary_closure_environment_by_record(first.child)?;
                for carrier in &carriers {
                    let other = self.static_transition_plan
                        .boundary_closure_environment_by_record(carrier.child)?;
                    if carrier.member != member
                        || other.worker() != worker
                        || other.body_origin() != environment.body_origin()
                        || other.params().len() != environment.params().len()
                        || other.capture_words().len() != environment.capture_words().len()
                    {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                            "a closure-argument flow arm's carriers disagree on its member, worker or layout"));
                    }
                }
                let child_index = first.role_index(ClosureArgumentFlowRole::Child)?;
                arms.push((environment, child_index));
            }
            let arm = |this: &mut Self, builder: &mut FunctionBuilder<'_>, index: usize|
                -> Result<CarriedBoundaryWord, CraneliftBackendError>
            {
                #[cfg(feature = "px8-ds-test-support")]
                emit_flow_arm_marker(builder, application.depth, index);
                // Test-support mutation: label `i` runs arm `i + 1`.
                #[cfg(feature = "px8-ds-test-support")]
                let index = if std::env::var_os("KEN_SPENT_FLOW_ARM_SWAP").is_some() {
                    (index + 1) % arms.len()
                } else {
                    index
                };
                let (environment, child_index) = &arms[index];
                let environment_word = this.emit_carrier_field(builder, word, *child_index)?;
                let mut call_inputs = first.clone();
                for position in 0..environment.capture_words().len() {
                    call_inputs.push(LoweringOperand::Carried(
                        this.emit_carrier_field(builder, environment_word, position)?,
                    ));
                }
                let mut returned = this.invoke_specialized_closure(
                    builder,
                    Some(environment.record()),
                    environment.worker(),
                    environment.body_origin(),
                    &call_inputs,
                )?;
                // Each further layer is applied here, so the closure between
                // two layers never leaves the arm.
                for layer in rest {
                    let LoweringOperand::Specialized(Lowered::Closure {
                        captures, body, boundary_environment, worker, ..
                    }) = returned else {
                        return Err(unsupported(LoweringCause::PlannerInvariant, "ClosureArgument",
                            "a closure-argument flow layer did not answer with its written closure"));
                    };
                    let mut call_inputs = layer.clone();
                    call_inputs.extend(captures);
                    returned = this.invoke_specialized_closure(
                        builder, boundary_environment, worker, body, &call_inputs,
                    )?;
                }
                match returned {
                    LoweringOperand::Carried(answer) => Ok(answer),
                    LoweringOperand::Residual(residual) => this.decode_residual_child(builder, residual),
                    LoweringOperand::Specialized(value) => {
                        this.transfer_into_carrier(builder, environment.body_origin(), &value)
                    }
                }
            };
            let class = self.emit_carrier_class(builder, word)?;
            Self::require_i64(builder, class, BoundaryClass::Record as i64);
            let tag = self.emit_carrier_tag(builder, word)?;
            Self::require_i64(builder, tag, CLOSURE_ARGUMENT_FLOW_TAG as i64);
            let count = self.emit_carrier_field_count(builder, word)?;
            Self::require_i64(builder, count, 2);
            let label = self.emit_carrier_field(builder, word, 0)?;
            let ordinal = Self::emit_carrier_label_ordinal(builder, label);
            let labels = (0..arms.len())
                .map(u32::try_from)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| unsupported(LoweringCause::Capacity,
                    "LabelledSelect", "a candidate label exceeds the carrier ABI",
                ))?;
            self.emit_labelled_switch(builder, ordinal, &labels, arm)
        }
}

/// Emit `write(2, "<depth><arm>\n", 3)` when the test-support arm marker is
/// declared for this module; nothing otherwise.
#[cfg(feature = "px8-ds-test-support")]
fn emit_flow_arm_marker(builder: &mut FunctionBuilder<'_>, depth: u32, index: usize) {
    let Some(id) = FLOW_ARM_MARKER_WRITE.with(std::cell::Cell::get) else {
        return;
    };
    use cranelift_codegen::ir::{ExtFuncData, ExternalName, UserExternalName};
    let name = builder.func.declare_imported_user_function(UserExternalName::new(0, id.as_u32()));
    let mut signature = cranelift_codegen::ir::Signature::new(builder.func.signature.call_conv);
    signature.params.push(AbiParam::new(types::I64));
    signature.params.push(AbiParam::new(types::I64));
    signature.params.push(AbiParam::new(types::I64));
    signature.returns.push(AbiParam::new(types::I64));
    let signature = builder.import_signature(signature);
    let write = builder.import_function(ExtFuncData {
        name: ExternalName::user(name),
        signature,
        colocated: false,
    });
    let slot = builder.create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
        cranelift_codegen::ir::StackSlotKind::ExplicitSlot, 8, 0,
    ));
    let bytes = i64::from(b'0'.saturating_add(u8::try_from(depth).unwrap_or(9).min(9)))
        | (i64::from(b'a'.saturating_add(u8::try_from(index).unwrap_or(25).min(25))) << 8)
        | (i64::from(b'\n') << 16);
    let value = builder.ins().iconst(types::I64, bytes);
    builder.ins().stack_store(value, slot, 0);
    let address = builder.ins().stack_addr(types::I64, slot, 0);
    let fd = builder.ins().iconst(types::I64, 2);
    let length = builder.ins().iconst(types::I64, 3);
    builder.ins().call(write, &[fd, address, length]);
}
