//! The control and joins emitter -- branch/match emission, join emission
//! (consumption, disposition, validation, scalar-merge completion), and
//! block/terminator construction (trap exits) on the emitter side.
//!
//! `RT-EMITTER-CONTROL-JOINS-SPLIT` `D1`. Extends the `boundary.rs`/
//! `source.rs`/`calls.rs` seam (items 11-13): the owner traced in this
//! item's D0 ledger (7 addenda, `docs/program/issues/
//! RT-EMITTER-CONTROL-JOINS-SPLIT.md`, Addendum 7 the corrected transport
//! manifest) relocates here from `core.rs` and `mod.rs`, moved verbatim --
//! each moved method sits in its own small `impl` block, matching `source.
//! rs`/`calls.rs`'s own shape. Every other type the moving methods merely
//! manipulate (`ScalarMergeKind`, `merge_planned_scalar_branch`, `lowered_
//! from_scalar_pair`, `TrapExitAuthority`, `TrapFrameBindingMutation`,
//! `Px8trTrapProvenanceEvent`, `PlannedTrapSeat`, `NativeScalarPairV1`,
//! `JoinConsumptionMutation`, `specialized_at`/`specialized_ref_at`/
//! `effect_seat_phase`, and siblings) stays declared at the `mod.rs` hub --
//! hub-stays/methods-move, the same shape items 10/12/13 established.
//! `ScalarMergeKind` in particular was corrected MOVE -> RETAIN mid-D0
//! (Addendum 7, Architect Finding 1): it is a field of the retained `source.
//! rs` type `SourceJoinTarget`, so it stays at the hub even though every one
//! of its use sites sits inside a method that moved here.
//!
//! `pub(super)` widenings, each load-bearing (named in the `D1` ledger
//! addendum, not silent): `jump_planned_join_arm` (retained core.rs callers
//! outside the moving match-dispatch cluster), `TrapIdentityMutation` and
//! `set_trap_identity_mutation` (both constructed/called directly by the
//! not-yet-moved tests in `core/tests/control.rs`, a descendant of `lowering
//! ::core`, a sibling of this module -- reachable before the move only
//! because the callee sat in the `lowering` module itself). Other movers
//! (`carried_join_arm`, `append_planned_join_params`, `finish_planned_join`)
//! already carried `pub(super)` from item 13's own D1 and need no change.
//! Any further widening this D1 required beyond what was traced here is
//! named in the handback, not silently introduced.

use crate::cranelift_backend::surface::LoweringCause;
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum UnselectedRootSeat {
    MatchCloseout,
    KnownBoolIf,
    LetAfterTrap,
    /// A carried source Match case the planner's closed producer set
    /// eliminated. Unmeasured for call settlement, like LetAfterTrap.
    CarriedCaseEliminated,
    /// The rest of a stored step, which nothing in the program reads
    /// (`StaticTransitionPlan::rest_is_unbuilt`).
    UnbuiltRest,
}

// LetAfterTrap is unmeasured and must not authorize call settlement.
const WITNESSED_UNSELECTED_SEATS: &[UnselectedRootSeat] = &[
    UnselectedRootSeat::MatchCloseout,
    UnselectedRootSeat::KnownBoolIf,
    UnselectedRootSeat::UnbuiltRest,
];

/// Evidence from every generated body, independent of a call's nominal owner.
#[derive(Default)]
pub(super) struct ArtifactBranchCloseout {
    pub(super) entered: BTreeSet<StaticOriginId>,
    reached_case_roots: BTreeSet<StaticOriginId>,
    witnessed_roots: BTreeSet<(StaticOriginId, UnselectedRootSeat)>,
    pub(super) locally_unselected_calls: BTreeSet<ContinuationCallIdentity>,
}

impl ArtifactBranchCloseout {
    pub(super) fn dead_producers(
        &self,
        plan: &StaticTransitionPlan<'_>,
        producers: &BTreeSet<StaticOriginId>,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let mut dead = BTreeSet::new();
        for &(root, _) in &self.witnessed_roots {
            if self.reached_case_roots.contains(&root) || self.entered.contains(&root) {
                continue;
            }
            let subtree = plan.source_origins_in_owner_subtree(root)?;
            let mut excluded: BTreeSet<_> = subtree.difference(&dead).copied()
                .filter(|origin| producers.contains(origin)).collect();
            if excluded.is_empty() {
                continue;
            }
            // An entered X vetoes exactly the candidate producers for which X
            // lies on PATH(root, producer). An entered descendant of a producer
            // is not such a witness. Skip subtrees already covered by an entry.
            let mut covered = BTreeSet::new();
            for &entry in subtree.intersection(&self.entered) {
                if covered.contains(&entry) {
                    continue;
                }
                let reached = plan.source_origins_in_owner_subtree(entry)?;
                excluded.retain(|producer| !reached.contains(producer));
                if excluded.is_empty() {
                    break;
                }
                covered.extend(reached);
            }
            dead.extend(excluded);
        }
        Ok(dead)
    }
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static FORCE_OWNER_VIS_JOIN_CONSUMED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static OWNER_VIS_JOIN_CONSUMPTION_APPLICATIONS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_owner_vis_join_consumed<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCE_OWNER_VIS_JOIN_CONSUMED.with(|enabled| enabled.set(false));
        }
    }
    FORCE_OWNER_VIS_JOIN_CONSUMED.with(|enabled| assert!(!enabled.replace(true)));
    OWNER_VIS_JOIN_CONSUMPTION_APPLICATIONS.with(|count| count.set(0));
    let _restore = Restore;
    let result = operation();
    let applications = OWNER_VIS_JOIN_CONSUMPTION_APPLICATIONS.with(std::cell::Cell::get);
    (result, applications)
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TrapIdentityMutation {
    Exact,
    Zero,
    Substitute,
}

#[cfg(test)]
thread_local! {
    pub(super) static TRAP_IDENTITY_MUTATION: std::cell::Cell<TrapIdentityMutation> =
        const { std::cell::Cell::new(TrapIdentityMutation::Exact) };
}

#[cfg(test)]
pub(super) fn set_trap_identity_mutation(mutation: TrapIdentityMutation) {
    TRAP_IDENTITY_MUTATION.with(|cell| cell.set(mutation));
}

/// Compile-preserving mutations for the carried Bool dispatcher and its
/// non-Bool class gate. Each mutation changes one production decision and
/// records whether the real lowering site applied it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend::lowering) enum CarriedMatchDispatchMutation {
    Exact,
    ReverseBoolMapping,
    BypassBoolTagGuard,
    AdmitIntClass,
    DropBoundedNatAdapter,
    DropStructuralNatAdapter,
}

#[cfg(test)]
thread_local! {
    static CARRIED_MATCH_DISPATCH_MUTATION:
        std::cell::Cell<CarriedMatchDispatchMutation> =
        const { std::cell::Cell::new(CarriedMatchDispatchMutation::Exact) };
    static CARRIED_MATCH_DISPATCH_MUTATION_HITS: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(in crate::cranelift_backend::lowering) fn with_carried_match_dispatch_mutation<T>(
    mutation: CarriedMatchDispatchMutation,
    body: impl FnOnce() -> T,
) -> (T, usize) {
    struct Reset {
        mutation: CarriedMatchDispatchMutation,
        hits: usize,
    }
    impl Drop for Reset {
        fn drop(&mut self) {
            CARRIED_MATCH_DISPATCH_MUTATION.with(|cell| cell.set(self.mutation));
            CARRIED_MATCH_DISPATCH_MUTATION_HITS.with(|cell| cell.set(self.hits));
        }
    }

    let reset = Reset {
        mutation: CARRIED_MATCH_DISPATCH_MUTATION
            .with(|cell| cell.replace(mutation)),
        hits: CARRIED_MATCH_DISPATCH_MUTATION_HITS.with(|cell| cell.replace(0)),
    };
    let result = body();
    let hits = CARRIED_MATCH_DISPATCH_MUTATION_HITS.with(std::cell::Cell::get);
    drop(reset);
    (result, hits)
}

#[cfg(test)]
fn carried_match_dispatch_mutation_applies(mutation: CarriedMatchDispatchMutation) -> bool {
    let applies = CARRIED_MATCH_DISPATCH_MUTATION.with(|cell| cell.get() == mutation);
    if applies {
        CARRIED_MATCH_DISPATCH_MUTATION_HITS.with(|cell| cell.set(cell.get().saturating_add(1)));
    }
    applies
}

/// One general scalar-merge decision observed by the governed
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` control.
///
/// Feature-scoped and doc-hidden: this is diagnostic machinery for the real D5
/// package path, not a supported production API. `operand_kind` is read from
/// the exhaustive [`lowered_value_kind`] classification at the merge seat;
/// `constructor` preserves exact identity when that operand is still a
/// constructor.
#[cfg(any(test, feature = "dasm-c2-observation"))]
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DasmC2ScalarMergeObservation {
    pub construct: &'static str,
    pub operand_kind: &'static str,
    pub constructor: Option<String>,
    pub admitted: bool,
}

#[cfg(any(test, feature = "dasm-c2-observation"))]
thread_local! {
    static DASM_C2_SCALAR_MERGE_OBSERVATIONS:
        std::cell::RefCell<Vec<DasmC2ScalarMergeObservation>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static DASM_C2_SCALAR_MERGE_OBSERVATION_ENABLED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

#[cfg(any(test, feature = "dasm-c2-observation"))]
fn dasm_c2_record_scalar_merge(observation: DasmC2ScalarMergeObservation) {
    if DASM_C2_SCALAR_MERGE_OBSERVATION_ENABLED.get() {
        DASM_C2_SCALAR_MERGE_OBSERVATIONS.with(|cell| cell.borrow_mut().push(observation));
    }
}

#[cfg(any(test, feature = "dasm-c2-observation"))]
fn dasm_c2_take_scalar_merge_observations() -> Vec<DasmC2ScalarMergeObservation> {
    DASM_C2_SCALAR_MERGE_OBSERVATIONS
        .with(|cell| std::mem::take(&mut *cell.borrow_mut()))
}

/// Feature-scoped handle for the D5 scalar-merge observation.
#[cfg(feature = "dasm-c2-observation")]
#[doc(hidden)]
pub struct DasmC2ScalarMergeObservationScope {
    previous_enabled: bool,
    previous_observations: Option<Box<Vec<DasmC2ScalarMergeObservation>>>,
}

#[cfg(feature = "dasm-c2-observation")]
impl DasmC2ScalarMergeObservationScope {
    fn restore(&mut self) {
        let Some(previous_observations) = self.previous_observations.take() else {
            return;
        };
        DASM_C2_SCALAR_MERGE_OBSERVATION_ENABLED.set(self.previous_enabled);
        DASM_C2_SCALAR_MERGE_OBSERVATIONS.with(|cell| {
            *cell.borrow_mut() = *previous_observations;
        });
    }

    /// Close this scope and return its recorded merge decisions.
    pub fn finish(mut self) -> Vec<DasmC2ScalarMergeObservation> {
        let observations = dasm_c2_take_scalar_merge_observations();
        self.restore();
        observations
    }
}

#[cfg(feature = "dasm-c2-observation")]
impl Drop for DasmC2ScalarMergeObservationScope {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Observe general scalar-merge decisions on this thread until the returned
/// scope is finished or dropped.
#[cfg(feature = "dasm-c2-observation")]
#[doc(hidden)]
pub fn dasm_c2_scalar_merge_observation_scope() -> DasmC2ScalarMergeObservationScope {
    let previous_observations = dasm_c2_take_scalar_merge_observations();
    let previous_enabled = DASM_C2_SCALAR_MERGE_OBSERVATION_ENABLED.replace(true);
    DasmC2ScalarMergeObservationScope {
        previous_enabled,
        previous_observations: Some(Box::new(previous_observations)),
    }
}


impl<'a> Lowering<'a> {
        /// ⭐ **The dual of [`LoweringOperand::specialized_join_arm`]** — a join
        /// whose single lane is the **carrier word**, not a native scalar pair.
        ///
        /// ⚠⚠ **Read the two together: they refuse in OPPOSITE directions, and the
        /// asymmetry is the point.** `specialized_join_arm` guards a join that has
        /// no carried lane, so its `Carried` arm fails closed. This guards a join
        /// that has *only* a carried lane, so a **specialized** arm must cross into
        /// it. ⛔ Neither is a `Carried -> Lowered` conversion; this one moves
        /// `Lowered -> CarriedBoundaryWord`, which is precisely the direction `§2g`
        /// rules as the producer's one-way seam.
        ///
        /// ⭐ **Why a carried match's join has one lane and it is this one.** An arm
        /// of a carried `Match` may return a **projected child**, which `§2g`
        /// requires to stay `Carried` and which has no compile-time template to
        /// re-specialize. So the merge cannot be a `Lowered` join, and every arm
        /// must arrive as a carrier word.
        ///
        /// ⚠ **The producer's coverage is partial and this inherits that
        /// deliberately.** An arm whose value is a form `transfer_into_carrier`
        /// defers — a spillable `Int`, a `String`, borrowed ingress — fails closed
        /// with **the producer's own message**, ⛔ never a second refusal invented
        /// here. ⇒ The carried match's arm coverage widens exactly when the
        /// producer's does, with no list to keep in sync and no second authority to
        /// let drift.
        pub(super) fn carried_join_arm(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            origin: StaticOriginId,
            lowered: LoweringOperand,
            join: &'static str,
        ) -> Result<CarriedBoundaryWord, CraneliftBackendError> {
            match lowered {
                LoweringOperand::Carried(word) => {
                    #[cfg(test)]
                    D8_CARRIED_JOIN_UNCHANGED.with(|count| count.set(count.get() + 1));
                    Ok(word)
                }
                LoweringOperand::Residual(_) => Err(
                    CraneliftBackendError::ResidualRepresentationRequired {
                        site: "a source join without a declared residual result plane",
                    },
                ),
                // ── ⛔ DEFERRED, said plainly ──────────────────────────────────
                //
                // ⚠ A deferral is honest; a deferral that reads as delivery is not.
                // A compile-time trap arm must **not** reach the merge at all — it
                // returns instead (`seal_source_trap_branch`) — so the merge block
                // would have fewer predecessors than the case chain has arms. That
                // is a control-flow shape this route does not build yet, and
                // refusing is strictly better than emitting a half-formed merge.
                LoweringOperand::Specialized(Lowered::Trap(trap)) => Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryCarrier",
                    format!(
                        "{join} resolves at compile time to a trap ({}), and the carried join \
                         does not yet build a merge with a trapping predecessor",
                        trap.message
                    ),
                )),
                // **`RT-MATCH-RECURSOR-CONSUMERS` `D2` — REPRESENT THE ARM THAT HAS
                // ALREADY LEFT, HERE, BEFORE THE GUARD.**
                //
                // `Lowered::RecursiveBackedge` is not a value and never becomes one.
                // It says the tail-recursive edge was ALREADY emitted as a CFG jump
                // and this block is predecessor-free, so the arm contributes no
                // value to the merge -- only a predecessor edge that is itself
                // unreachable. The caller still jumps, so the merge keeps its
                // predecessor count and its single `I64` block parameter, and the
                // word below is never read at run time because no control ever
                // arrives here.
                //
                // This does NOT relax `emit_carrier_transfer`. That guard is
                // correct and untouched: protocol machinery is still never a source
                // value at a boundary. What was wrong was ASKING it -- the arm was
                // reaching a value transfer it should never have entered, because
                // this match keyed on the operand's REPRESENTATION (`Carried` vs
                // `Specialized`) when the property that decides whether an arm can
                // be a join predecessor is whether control already departed.
                //
                // This is the carried mirror of a landed representation, not a
                // new mechanism. The scalar lane already does exactly this: a
                // backedge arm yields an inert pair and then ABSTAINS from result
                // kind agreement (`record_scalar_merge_kind` returns early), and the
                // `JumpToJoin` scalar branch exempts it from the planned-kind check
                // before jumping. The carried lane has one word and no kind to
                // agree on, so representing the arm is the whole of its share.
                //
                // ⇒ No reduced-predecessor merge is built or needed. The `Trap` arm
                // above still refuses because a trap RETURNS instead of jumping and
                // so genuinely removes a predecessor; a backedge still jumps.
                LoweringOperand::Specialized(Lowered::RecursiveBackedge) => {
                    // A null word, deliberately: if this ever were read, a zero is a
                    // fail-fast null rather than a plausible arena address.
                    Ok(CarriedBoundaryWord {
                        word: builder.ins().iconst(types::I64, 0),
                    })
                }
                LoweringOperand::Specialized(lowered) => {
                    #[cfg(test)]
                    D8_SPECIALIZED_JOIN_PRODUCTIONS.with(|count| count.set(count.get() + 1));
                    // An exit code is a value until the root returns it. The
                    // join's planned kind does not say that: a join that ends an
                    // inner recursion has the root's kind too.
                    let terminal_exit = self.process_object
                        && self.function_local.terminal_result_origins.contains(&origin)
                        && self.is_exit_code(&lowered);
                    if terminal_exit {
                        let status = self.emit_process_exit_status(builder, lowered)?;
                        self.emit_carrier_immediate(builder, BoundaryTag::ImmediateExitStatus, status)
                    } else {
                        // `CarrierWord` is planner-selected before emission. A
                        // planner-issued closure environment is the existing
                        // represented result-edge lane; this does not choose a
                        // representation from the lowered predecessor.
                        self.transfer_represented_boundary_value(builder, origin, &lowered)
                    }
                }
            }
        }
}

impl<'a> Lowering<'a> {
        /// Give one already-planned join exactly the lanes named by its D8 token.
        pub(super) fn append_planned_join_params(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            merge: cranelift_codegen::ir::Block,
            join_plan: &JoinPlanToken,
        ) {
            self.function_local
                .materialized_join_blocks
                .entry(join_plan.origin)
                .or_default()
                .insert(merge);
            builder.append_block_param(merge, types::I64);
            if join_plan.representation == JoinResultRepresentation::NativeScalarPair {
                builder.append_block_param(merge, types::I64);
            }
        }
}

impl<'a> Lowering<'a> {
        /// Send one continuing predecessor through the representation selected
        /// before CFG emission. Source traps are sealed by the caller and never
        /// reach this value-only operation.
        pub(super) fn jump_planned_join_arm(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            merge: cranelift_codegen::ir::Block,
            join_plan: &JoinPlanToken,
            origin: StaticOriginId,
            lowered: LoweringOperand,
            merge_kind: &mut Option<ScalarMergeKind>,
            join: &'static str,
        ) -> Result<(), CraneliftBackendError> {
            match join_plan.representation {
                JoinResultRepresentation::NativeScalarPair => {
                    if matches!(lowered, LoweringOperand::Carried(_)) {
                        let planned = self.retained_body_occurrence(join_plan.origin)?;
                        let refusal = backend_module(LoweringCause::PlannerInvariant, format!(
                            "{join} source join {:?} ({:?}) planned native scalar lanes but \
                             lowering produced a carried boundary word",
                            join_plan.origin, planned.expr
                        ));
                        return self.stand_in_for_refused_arm(builder, merge, join_plan, refusal);
                    }
                    let (value, kind) =
                        match self.merge_scalar_branch(builder, join_plan, lowered, join) {
                            Ok(merged) => merged,
                            Err(refusal) => {
                                if std::mem::take(&mut self.scalar_operand_refused) {
                                    return self.stand_in_for_refused_arm(
                                        builder, merge, join_plan, refusal,
                                    );
                                }
                                return Err(refusal);
                            }
                        };
                    Self::record_scalar_merge_kind(join, merge_kind, kind)?;
                    builder
                        .ins()
                        .jump(merge, &[value.tag.into(), value.payload.into()]);
                }
                JoinResultRepresentation::CarrierWord => {
                    let word = self.carried_join_arm(builder, origin, lowered, join)?;
                    builder.ins().jump(merge, &[word.word.into()]);
                }
            }
            Ok(())
        }
}

/// The source joins whose scalar lanes one attempt refused, and the first refusal.
#[derive(Debug, Default)]
pub(in crate::cranelift_backend) struct ScalarJoinRefusals {
    origins: BTreeSet<StaticOriginId>,
    first: Option<CraneliftBackendError>,
    /// A branch that another attempt could join first, if nothing else is left to try.
    last_resort: Option<StaticOriginId>,
}

impl ScalarJoinRefusals {
    pub(in crate::cranelift_backend) fn record(
        &mut self,
        origin: StaticOriginId,
        refusal: CraneliftBackendError,
    ) {
        self.origins.insert(origin);
        self.first.get_or_insert(refusal);
    }

    pub(in crate::cranelift_backend) fn record_last_resort(&mut self, branch: StaticOriginId) {
        self.last_resort = Some(branch);
    }

    /// The branch to join first when this attempt's error would end the build. An
    /// attempt that refused a join has emitted stand-ins, so what it met after them
    /// names nothing.
    pub(in crate::cranelift_backend) fn last_resort(&self) -> Option<StaticOriginId> {
        if self.first.is_some() {
            return None;
        }
        self.last_resort
    }

    pub(in crate::cranelift_backend) fn contains(&self, origin: StaticOriginId) -> bool {
        self.origins.contains(&origin)
    }

    pub(in crate::cranelift_backend) fn origins(&self) -> &BTreeSet<StaticOriginId> {
        &self.origins
    }

    /// An attempt that refused a join is that refusal, whatever it returned
    /// after its stand-ins. This is the only way out of an attempt.
    pub(in crate::cranelift_backend) fn outcome<T>(
        &self,
        attempt: Result<T, CraneliftBackendError>,
    ) -> Result<T, CraneliftBackendError> {
        match &self.first {
            Some(refusal) => Err(refusal.clone()),
            None => attempt,
        }
    }
}

impl<'a> Lowering<'a> {
        /// Record a refused scalar join and keep lowering, so that one attempt
        /// finds every such join it can reach and not only the first.
        ///
        /// The attempt is already lost: `ScalarJoinRefusals::outcome` turns it
        /// into the first refusal whatever it returns, so nothing emitted after
        /// this point can reach an artifact. The arm jumps with two null lanes,
        /// and `finish_planned_join` gives the join's result as a carried word,
        /// which is what the next plan makes of it.
        ///
        /// Without a feedback driver there is no next attempt, and the refusal
        /// is returned at once.
        pub(super) fn stand_in_for_refused_arm(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            merge: cranelift_codegen::ir::Block,
            join_plan: &JoinPlanToken,
            refusal: CraneliftBackendError,
        ) -> Result<(), CraneliftBackendError> {
            let Some(refusals) = self.refused_scalar_join else {
                return Err(refusal);
            };
            let plan = &self.static_transition_plan;
            let origin = if plan.refused_branch_takes_a_word(join_plan.origin)? {
                join_plan.origin
            } else {
                join_plan.lanes_of
            };
            refusals.borrow_mut().record(origin, refusal);
            let null = builder.ins().iconst(types::I64, 0);
            builder.ins().jump(merge, &[null.into(), null.into()]);
            Ok(())
        }

        /// Whether this attempt has refused the join's scalar lanes.
        pub(super) fn scalar_join_was_refused(&self, join_plan: &JoinPlanToken) -> bool {
            self.refused_scalar_join.is_some_and(|refusals| {
                let refusals = refusals.borrow();
                refusals.contains(join_plan.origin) || refusals.contains(join_plan.lanes_of)
            })
        }
}

impl<'a> Lowering<'a> {
        /// Recover the typed result of a planned join after all continuing
        /// predecessors have been emitted.
        pub(super) fn finish_planned_join(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            merge: cranelift_codegen::ir::Block,
            join_plan: &JoinPlanToken,
            merge_kind: Option<ScalarMergeKind>,
            join: &'static str,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            // The branch is over, and so is every one inside it that ended
            // without a join.
            let mut branches = self.arms_with_suffix.borrow_mut();
            if let Some(at) = branches.iter().rposition(|open| *open == join_plan.origin) {
                branches.truncate(at);
            }
            drop(branches);
            builder.switch_to_block(merge);
            match join_plan.representation {
                JoinResultRepresentation::NativeScalarPair
                    if self.scalar_join_was_refused(join_plan) =>
                {
                    Ok(LoweringOperand::Carried(CarriedBoundaryWord {
                        word: builder.block_params(merge)[0],
                    }))
                }
                JoinResultRepresentation::NativeScalarPair => {
                    let pair = NativeScalarPairV1 {
                        tag: builder.block_params(merge)[0],
                        payload: builder.block_params(merge)[1],
                    };
                    let kind = merge_kind.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant, format!(
                            "{join} has a continuing native predecessor without a result kind"
                        ))
                    })?;
                    Ok(LoweringOperand::Specialized(
                        self.lowered_from_scalar_pair(kind, pair),
                    ))
                }
                JoinResultRepresentation::CarrierWord => {
                    Ok(LoweringOperand::Carried(CarriedBoundaryWord {
                        word: builder.block_params(merge)[0],
                    }))
                }
            }
        }
}

impl Lowering<'_> {
        /// Decode the two immediate Nat representations of a carried word into
        /// the Zero and Suc targets. Suc receives the predecessor, re-minted
        /// under the word's own immediate tag, when `suc_binds_predecessor`;
        /// otherwise it is jumped to with no arguments (a param-less default).
        /// Returns with the builder in the block where a represented (handle)
        /// word continues.
        ///
        /// Shared by the established carried match and the source-machine
        /// carried match, so both decode the same representations through one
        /// selector.
        pub(super) fn emit_carried_nat_immediate_selector(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            scrutinee: CarriedBoundaryWord,
            zero_target: cranelift_codegen::ir::Block,
            suc_target: cranelift_codegen::ir::Block,
            suc_binds_predecessor: bool,
        ) -> Result<(), CraneliftBackendError> {
            let tag = builder.ins().band_imm(
                scrutinee.word,
                crate::boundary_value::BOUNDARY_TAG_MASK as i64,
            );
            let bounded = builder.create_block();
            let structural_probe = builder.create_block();
            let structural = builder.create_block();
            let represented = builder.create_block();
            let is_bounded = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                tag,
                BoundaryTag::ImmediateBoundedNat as i64,
            );
            builder.ins().brif(is_bounded, bounded, &[], structural_probe, &[]);

            builder.switch_to_block(bounded);
            let value = builder.ins().ushr_imm(
                scrutinee.word,
                i64::from(crate::boundary_value::BOUNDARY_TAG_BITS),
            );
            let is_zero = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal, value, 0,
            );
            let bounded_suc = builder.create_block();
            builder.ins().brif(is_zero, zero_target, &[], bounded_suc, &[]);
            builder.switch_to_block(bounded_suc);
            if suc_binds_predecessor {
                let predecessor = BoundedNatV1::derived_from_validated(value).predecessor(builder);
                let pred = self.emit_carrier_immediate(
                    builder, BoundaryTag::ImmediateBoundedNat, predecessor.value,
                )?;
                builder.ins().jump(suc_target, &[pred.word.into()]);
            } else {
                builder.ins().jump(suc_target, &[]);
            }

            builder.switch_to_block(structural_probe);
            #[cfg(test)]
            let structural_tag = if carried_match_dispatch_mutation_applies(
                CarriedMatchDispatchMutation::DropStructuralNatAdapter,
            ) {
                BoundaryTag::ImmediateBoundedNat
            } else {
                BoundaryTag::ImmediateStructuralNat
            };
            #[cfg(not(test))]
            let structural_tag = BoundaryTag::ImmediateStructuralNat;
            let is_structural = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                tag,
                structural_tag as i64,
            );
            builder.ins().brif(is_structural, structural, &[], represented, &[]);

            builder.switch_to_block(structural);
            let value = builder.ins().ushr_imm(
                scrutinee.word,
                i64::from(crate::boundary_value::BOUNDARY_TAG_BITS),
            );
            let is_zero = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal, value, 0,
            );
            let structural_suc = builder.create_block();
            builder.ins().brif(is_zero, zero_target, &[], structural_suc, &[]);
            builder.switch_to_block(structural_suc);
            if suc_binds_predecessor {
                let predecessor = BoundedNatV1::derived_from_validated(value).predecessor(builder);
                let pred = self.emit_carrier_immediate(
                    builder, BoundaryTag::ImmediateStructuralNat, predecessor.value,
                )?;
                builder.ins().jump(suc_target, &[pred.word.into()]);
            } else {
                builder.ins().jump(suc_target, &[]);
            }

            builder.switch_to_block(represented);
            Ok(())
        }

        /// Decode an immediate `Bool` carried word into the false and true
        /// targets. Returns with the builder in the block where any other
        /// representation continues.
        pub(super) fn emit_carried_bool_immediate_selector(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            scrutinee: CarriedBoundaryWord,
            false_target: cranelift_codegen::ir::Block,
            true_target: cranelift_codegen::ir::Block,
        ) -> Result<(), CraneliftBackendError> {
            let tag = builder.ins().band_imm(
                scrutinee.word,
                crate::boundary_value::BOUNDARY_TAG_MASK as i64,
            );
            let immediate = builder.create_block();
            let other = builder.create_block();
            let is_bool = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                tag,
                BoundaryTag::ImmediateBool as i64,
            );
            builder.ins().brif(is_bool, immediate, &[], other, &[]);
            builder.switch_to_block(immediate);
            let payload = builder.ins().ushr_imm(
                scrutinee.word,
                i64::from(crate::boundary_value::BOUNDARY_TAG_BITS),
            );
            let is_true = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::NotEqual, payload, 0,
            );
            builder.ins().brif(is_true, true_target, &[], false_target, &[]);
            builder.switch_to_block(other);
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// ⭐⭐ **`D3` — `Match` eliminating a value that has NO compile-time
        /// template.** This is the second, *executable* route the whole node exists
        /// to build.
        ///
        /// The specialized route answers *"which constructor?"* by reading a
        /// `Lowered::Constructor`'s own `constructor` field while compiling. Here
        /// there is no such value and no such field — only a boundary word — so
        /// **every** question becomes a call into the emitted carrier ABI:
        ///
        /// | question | specialized route | this route |
        /// |---|---|---|
        /// | which Result carrier representation? | compile-time `Lowered` variant | `class(word)` |
        /// | which constructor? | `case.constructor == constructor` | `tag(word)` vs `case_constructor_identity` |
        /// | how many children? | `args.len()` | `field_count(word)` |
        /// | child *i*? | `args[i]` | `field(word, i)` — ⭐ **stays `Carried`** |
        /// | nothing matched? | a compile-time `Lowered::Trap` | a **runtime** closed default |
        ///
        /// ⭐ **Both columns read ONE identity authority** (`D2`). The producer
        /// wrote either `constructor_symbol_identity(..)` for a source occurrence
        /// or `synthesized_constructor_identity(..)` for a closed compiler role;
        /// this compares against `case_constructor_identity(..).tag_abi_word()`.
        /// Equal spellings intern to one canonical span, so the two agree **because
        /// they are the same number**, not because two derivations happen to
        /// coincide.
        /// The constructor route has no decode step and no reverse table: its
        /// comparison is word against word, never word against a reconstructed
        /// name. The exact BoundedNat adapter below is the closed scalar exception:
        /// it validates the existing immediate tag and reads its payload.
        ///
        /// Production reaches this route when a generated unit returns a boundary
        /// word to an ordinary source `Match`. In particular, ReadSome carries its
        /// validated span length as `ImmediateBoundedNat`; the exact Nat-family
        /// adapter below consumes that representation without widening the generic
        /// constructor dispatcher to Int-class words.
        pub(super) fn lower_carried_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            scrutinee: CarriedBoundaryWord,
            cases: &[crate::RuntimeMatchCase],
            borrowed_lane: crate::BorrowedLaneAdmission,
            default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
        composed_suffix: Option<&[EliminatorFrame<'_>]>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            let (arm_suffix, after_join) =
                self.join_once_suffix(static_origin, composed_suffix.unwrap_or(&[]))?;
            // Only a continuing suffix takes the extra frame; an empty or
            // non-ordinary suffix lowers in this frame, as before.
            if let Some(after_join) = after_join {
                return self.lower_carried_match_then_continue(
                    builder, scrutinee, cases, borrowed_lane, default, parent, env, &arm_suffix, after_join,
                );
            }
            let composed_suffix = (!arm_suffix.is_empty()).then_some(&*arm_suffix);
            let exact_nat_family = cases.len() == 2
                && cases.iter().any(|case| {
                    case.constructor == self.process_symbols.nat_zero && case.binders == 0
                })
                && cases.iter().any(|case| {
                    case.constructor == self.process_symbols.nat_suc && case.binders == 1
                });
            #[cfg(test)]
            let exact_nat_family = exact_nat_family
                && !carried_match_dispatch_mutation_applies(
                    CarriedMatchDispatchMutation::DropBoundedNatAdapter,
                );
            let join_plan = self.consumed_composed_join_plan_token(
                static_origin,
                composed_suffix.unwrap_or(&[]),
            )?;
            if cases.is_empty() {
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            }
            if exact_nat_family {
                // The three representations select two source arms, not three
                // copies of their bodies. Immediate predecessors retain their
                // input tag; represented children retain their projected word.
                let zero = cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_zero && case.binders == 0
                }).ok_or_else(|| backend_module(LoweringCause::PlannerInvariant,
                    "an exact carried Nat match has no Zero arm".to_string()))?;
                let suc = cases.iter().enumerate().find(|(_, case)| {
                    case.constructor == self.process_symbols.nat_suc && case.binders == 1
                }).ok_or_else(|| backend_module(LoweringCause::PlannerInvariant,
                    "an exact carried Nat match has no Suc arm".to_string()))?;
                let zero_arm = builder.create_block();
                let suc_arm = builder.create_block();
                builder.append_block_param(suc_arm, types::I64);
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, &join_plan);
                }
                self.emit_carried_nat_immediate_selector(
                    builder, scrutinee, zero_arm, suc_arm, true,
                )?;
                let class = self.emit_carrier_class(builder, scrutinee)?;
                Self::require_i64(builder, class, BoundaryClass::Constructor as i64);
                let constructor_tag = self.emit_carrier_tag(builder, scrutinee)?;
                let field_count = self.emit_carrier_field_count(builder, scrutinee)?;
                for (arm, (index, case)) in [(zero_arm, zero), (suc_arm, suc)] {
                    let constructor_identity = self.static_transition_plan
                        .case_constructor_identity(static_origin, index)?;
                    let identity = Self::carrier_identity_immediate(
                        builder, constructor_identity.tag_abi_word()?,
                    );
                    let selected = builder.create_block();
                    let next = builder.create_block();
                    let matched = builder.ins().icmp(
                        cranelift_codegen::ir::condcodes::IntCC::Equal,
                        constructor_tag,
                        identity,
                    );
                    builder.ins().brif(matched, selected, &[], next, &[]);
                    builder.switch_to_block(selected);
                    let binders = i64::try_from(case.binders).map_err(|_| {
                        unsupported(LoweringCause::Capacity,
                            "BoundaryCarrier",
                            "a case binds more binders than the carrier ABI can count",
                        )
                    })?;
                    Self::require_i64(builder, field_count, binders);
                    if arm == suc_arm {
                        let child = self.emit_carrier_field(builder, scrutinee, 0)?;
                        let expected = self.static_transition_plan
                            .recursive_residual_binder_affected(constructor_identity, 0)?;
                        #[cfg(feature = "px8-ds-test-support")]
                        let before = recursive_residual_class_calls(builder.func, self.carrier_refs()?.class);
                        #[cfg(feature = "px8-ds-test-support")]
                        let emit = recursive_residual_guard_enabled(expected);
                        #[cfg(not(feature = "px8-ds-test-support"))]
                        let emit = expected;
                        if emit {
                            self.refuse_private_recursive_residual(builder, child)?;
                        }
                        #[cfg(feature = "px8-ds-test-support")]
                        record_recursive_residual_match_guard(
                            "joins", constructor_identity, 0, expected,
                            recursive_residual_class_calls(builder.func, self.carrier_refs()?.class) - before,
                        )?;
                        builder.ins().jump(arm, &[child.word.into()]);
                    } else {
                        builder.ins().jump(arm, &[]);
                    }
                    builder.switch_to_block(next);
                }
                let defaulted = LoweringOperand::Specialized(Lowered::Trap(default.clone()));
                if !self.seal_source_trap_branch(builder, &defaulted)? {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        "the carried match's closed default did not seal its branch",
                    ));
                }

                let mut merge_kind = None;
                let mut terminal_trap = None;
                for (arm, (index, case)) in [(zero_arm, zero), (suc_arm, suc)] {
                    builder.switch_to_block(arm);
                    let case_env = if arm == suc_arm {
                        let pred = CarriedBoundaryWord { word: builder.block_params(arm)[0] };
                        env_with_operands([LoweringOperand::Carried(pred)], env)
                    } else {
                        env.to_vec()
                    };
                    let body = self.case_body_occurrence(parent, index, &case.body)?;
                    let lowered = match composed_suffix {
                        Some(suffix) if !suffix.is_empty() => {
                            self.lower_computational_producer_expr(builder, body, &case_env, suffix)?
                        }
                        Some(_) | None => self.lower_expr(builder, body, &case_env)?,
                    };
                    if let LoweringOperand::Specialized(Lowered::Trap(trap)) = &lowered {
                        terminal_trap.get_or_insert_with(|| trap.clone());
                    }
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a merge despite a continuing carried Nat arm"
                                .to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder, merge, &join_plan, body.static_origin,
                        lowered, &mut merge_kind, "a carried Nat arm",
                    )?;
                }
                let Some(merge) = merge else {
                    let unreachable = builder.create_block();
                    builder.switch_to_block(unreachable);
                    let trap = terminal_trap.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "a carried Nat join has neither a continuing arm nor a source trap"
                                .to_string(),
                        )
                    })?;
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
                };
                return self.finish_planned_join(
                    builder, merge, &join_plan, merge_kind,
                    "a carried Nat representation split",
                );
            }
            // Only the closed process-input constructor family can arrive through
            // the borrowed-opaque lane, in a program and in a library that it calls.  Do not materialize that branch for an
            // ordinary carried match: Cranelift must compile both successors, so a
            // runtime class test alone would incorrectly require borrowed
            // identities for unrelated source constructors.
            let admits_borrowed_input = (self.process_object || self.library_object)
                && borrowed_lane == crate::BorrowedLaneAdmission::ByCaseFamily
                && cases.iter().all(|case| {
                    borrowed_constructor_identity(&self.process_symbols, &case.constructor).is_some()
                });
            if !admits_borrowed_input {
                return self.lower_nonborrowed_carried_match(
                    builder,
                    scrutinee,
                    cases,
                    default,
                    parent,
                    env,
                    &join_plan,
                composed_suffix,
                );
            }
            let class = self.emit_carrier_class(builder, scrutinee)?;
            let is_borrowed = builder.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                class,
                BoundaryClass::BorrowedOpaque as i64,
            );
            let borrowed = builder.create_block();
            let represented = builder.create_block();
            let merge = join_plan
                .has_continuing_predecessor
                .then(|| builder.create_block());
            if let Some(merge) = merge {
                self.append_planned_join_params(builder, merge, &join_plan);
            }
            let mut merge_kind = None;
            builder
                .ins()
                .brif(is_borrowed, borrowed, &[], represented, &[]);

            builder.switch_to_block(borrowed);
            let pointer = self.emit_carrier_scalar(builder, scrutinee)?;
            let (borrowed_arm_suffix, after_borrowed) =
                self.borrowed_arm_suffix(cases, composed_suffix.unwrap_or(&[]));
            let borrowed_result = self.lower_borrowed_match(
                builder,
                pointer,
                cases,
                default,
                parent,
                env,
                &join_plan,
                borrowed_arm_suffix,
            )?;
            let borrowed_result =
                self.continue_joined_operand(builder, borrowed_result, after_borrowed)?;
            if self.seal_source_trap_branch(builder, &borrowed_result)? {
                // This runtime representation has no continuing predecessor.
            } else {
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a merge despite a continuing predecessor".to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    &join_plan,
                    static_origin,
                    borrowed_result,
                    &mut merge_kind,
                    "a carried borrowed-input match",
                )?;
            }

            builder.switch_to_block(represented);
            let represented_result = self.lower_nonborrowed_carried_match(
                builder,
                scrutinee,
                cases,
                default,
                parent,
                env,
                &join_plan,
            composed_suffix,
            )?;
            if self.seal_source_trap_branch(builder, &represented_result)? {
                // This runtime representation has no continuing predecessor.
            } else {
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a merge despite a continuing predecessor".to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    &join_plan,
                    static_origin,
                    represented_result,
                    &mut merge_kind,
                    "a carried represented-value match",
                )?;
            }

            let Some(merge) = merge else {
                let unreachable_continuation = builder.create_block();
                builder.switch_to_block(unreachable_continuation);
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            };
            self.finish_planned_join(
                builder,
                merge,
                &join_plan,
                merge_kind,
                "a carried representation split",
            )
        }
}

impl<'a> Lowering<'a> {
        fn lower_nonborrowed_carried_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            scrutinee: CarriedBoundaryWord,
            cases: &[crate::RuntimeMatchCase],
            default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
            join_plan: &JoinPlanToken,
        composed_suffix: Option<&[EliminatorFrame<'_>]>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            // ⭐ Handled before any block is created, and that ordering matters: a
            // case-free match reaches the default unconditionally, so building a
            // merge block for it would leave one with no predecessor.
            if cases.is_empty() {
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            }
            let ok_case = cases
                .iter()
                .enumerate()
                .find(|(_, case)| case.constructor == self.process_symbols.result_ok);
            let err_case = cases
                .iter()
                .enumerate()
                .find(|(_, case)| case.constructor == self.process_symbols.result_err);
            if ok_case.is_some() || err_case.is_some() {
                let (Some(ok_case), Some(err_case)) = (ok_case, err_case) else {
                    return Err(unsupported(LoweringCause::Fragment,
                        "HostResult",
                        "a carried HostResult match requires both closed Result cases",
                    ));
                };
                if ok_case.1.binders != 1 || err_case.1.binders != 1 {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "HostResult",
                        "carried Result cases must each bind exactly one selected payload",
                    ));
                }
                // Dispatch both carried representations into one pair of source
                // case blocks. A nested source join is therefore emitted exactly
                // once even though either representation can select its owner.
                let ok_body = builder.create_block();
                builder.append_block_param(ok_body, types::I64);
                let err_body = builder.create_block();
                builder.append_block_param(err_body, types::I64);
                let merge = join_plan
                    .has_continuing_predecessor
                    .then(|| builder.create_block());
                if let Some(merge) = merge {
                    self.append_planned_join_params(builder, merge, join_plan);
                }
                let mut merge_kind = None;

                let class = self.emit_carrier_class(builder, scrutinee)?;
                let is_host_result = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    class,
                    BoundaryClass::HostResult as i64,
                );
                let host_result = builder.create_block();
                let constructor = builder.create_block();
                builder
                    .ins()
                    .brif(is_host_result, host_result, &[], constructor, &[]);

                builder.switch_to_block(host_result);
                let success = self.emit_carrier_host_success(builder, scrutinee)?;
                let payload = self.emit_carrier_host_payload(builder, scrutinee)?;
                builder.ins().brif(
                    success,
                    ok_body,
                    &[payload.word.into()],
                    err_body,
                    &[payload.word.into()],
                );

                builder.switch_to_block(constructor);
                let tag = self.emit_carrier_tag(builder, scrutinee)?;
                let field_count = self.emit_carrier_field_count(builder, scrutinee)?;
                for (body_block, (index, _case)) in [(ok_body, ok_case), (err_body, err_case)] {
                    let identity = self
                        .static_transition_plan
                        .case_constructor_identity(static_origin, index)?
                        .tag_abi_word()?;
                    let identity = Self::carrier_identity_immediate(builder, identity);
                    let selected = builder.create_block();
                    let next = builder.create_block();
                    let matched = builder.ins().icmp(
                        cranelift_codegen::ir::condcodes::IntCC::Equal,
                        tag,
                        identity,
                    );
                    builder.ins().brif(matched, selected, &[], next, &[]);
                    builder.switch_to_block(selected);
                    Self::require_i64(builder, field_count, 1);
                    let payload = self.emit_carrier_field(builder, scrutinee, 0)?;
                    builder.ins().jump(body_block, &[payload.word.into()]);
                    builder.switch_to_block(next);
                }
                let defaulted = LoweringOperand::Specialized(Lowered::Trap(default.clone()));
                if !self.seal_source_trap_branch(builder, &defaulted)? {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        "the carried Result match's closed default did not seal its branch",
                    ));
                }

                for (block, (index, case)) in [(ok_body, ok_case), (err_body, err_case)] {
                    builder.switch_to_block(block);
                    let payload = CarriedBoundaryWord {
                        word: builder.block_params(block)[0],
                    };
                    let case_env = env_with_operands([LoweringOperand::Carried(payload)], env);
                    let body = self.case_body_occurrence(parent, index, &case.body)?;
                    let body_origin = body.static_origin;
                let lowered = match composed_suffix {
                    Some(suffix) if !suffix.is_empty() => {
                        self.lower_computational_producer_expr(builder, body, &case_env, suffix)?
                    }
                    Some(_) | None => self.lower_expr(builder, body, &case_env)?,
                };
                    if self.seal_source_trap_branch(builder, &lowered)? {
                        continue;
                    }
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a merge despite a continuing predecessor".to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        join_plan,
                        body_origin,
                        lowered,
                        &mut merge_kind,
                        "a carried Result arm",
                    )?;
                }

                let Some(merge) = merge else {
                    let unreachable_continuation = builder.create_block();
                    builder.switch_to_block(unreachable_continuation);
                    return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
                };
                return self.finish_planned_join(
                    builder,
                    merge,
                    join_plan,
                    merge_kind,
                    "a carried Result join",
                );
            }

            self.lower_carried_constructor_match(
                builder,
                scrutinee,
                cases,
                default,
                parent,
                env,
                join_plan,
            composed_suffix,
            )
        }
}

impl<'a> Lowering<'a> {
    fn lower_carried_bool_match(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        cases: &[crate::RuntimeMatchCase],
        default: &RuntimeTrap,
        parent: SourceParent,
        env: &[LoweringEnvironmentBinding],
        join_plan: &JoinPlanToken,
        bool_cases: BoolMatchCaseOrdinals,
        composed_suffix: Option<&[EliminatorFrame<'_>]>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let (false_ordinal, true_ordinal) = (bool_cases.false_ordinal(), bool_cases.true_ordinal());
        #[cfg(test)]
        let (false_ordinal, true_ordinal) = if carried_match_dispatch_mutation_applies(
            CarriedMatchDispatchMutation::ReverseBoolMapping,
        ) {
            (true_ordinal, false_ordinal)
        } else {
            (false_ordinal, true_ordinal)
        };

        #[cfg(test)]
        let payload = if carried_match_dispatch_mutation_applies(
            CarriedMatchDispatchMutation::BypassBoolTagGuard,
        ) {
            self.emit_carrier_scalar(builder, scrutinee)?
        } else {
            self.merge_scalar_operand(
                builder,
                LoweringOperand::Carried(scrutinee),
                Some(ScalarMergeKind::Bool),
                None,
                "a carried Bool Match",
            )?
            .0
            .payload
        };
        #[cfg(not(test))]
        let payload = self
            .merge_scalar_operand(
                builder,
                LoweringOperand::Carried(scrutinee),
                Some(ScalarMergeKind::Bool),
                None,
                "a carried Bool Match",
            )?
            .0
            .payload;
        Self::require_one_of_i64(builder, payload, &[0, 1]);

        let false_body = builder.create_block();
        let true_body = builder.create_block();
        let is_false =
            builder
                .ins()
                .icmp_imm(cranelift_codegen::ir::condcodes::IntCC::Equal, payload, 0);
        builder
            .ins()
            .brif(is_false, false_body, &[], true_body, &[]);

        let merge = join_plan
            .has_continuing_predecessor
            .then(|| builder.create_block());
        if let Some(merge) = merge {
            self.append_planned_join_params(builder, merge, join_plan);
        }
        let mut merge_kind = None;
        for (block, ordinal) in [(false_body, false_ordinal), (true_body, true_ordinal)] {
            builder.switch_to_block(block);
            let case = &cases[ordinal];
            let body = self.case_body_occurrence(parent, ordinal, &case.body)?;
            let body_origin = body.static_origin;
            let lowered = match composed_suffix {
                Some(suffix) if !suffix.is_empty() => {
                    self.lower_computational_producer_expr(builder, body, env, suffix)?
                }
                Some(_) | None => self.lower_expr(builder, body, env)?,
            };
            if self.seal_source_trap_branch(builder, &lowered)? {
                continue;
            }
            let merge = merge.ok_or_else(|| {
                backend_module(LoweringCause::PlannerInvariant,
                    "join plan omitted a merge despite a continuing predecessor".to_string(),
                )
            })?;
            self.jump_planned_join_arm(
                builder,
                merge,
                join_plan,
                body_origin,
                lowered,
                &mut merge_kind,
                "a carried Bool Match arm",
            )?;
        }

        let Some(merge) = merge else {
            let unreachable_continuation = builder.create_block();
            builder.switch_to_block(unreachable_continuation);
            return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
        };
        self.finish_planned_join(
            builder,
            merge,
            join_plan,
            merge_kind,
            "a carried Bool Match join",
        )
    }
}

impl<'a> Lowering<'a> {
        fn lower_carried_constructor_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            scrutinee: CarriedBoundaryWord,
            cases: &[crate::RuntimeMatchCase],
            default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
            join_plan: &JoinPlanToken,
        composed_suffix: Option<&[EliminatorFrame<'_>]>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            // The planner classifies the exact Bool family in the typed identity
            // namespace before lowering emits a case block. Lowering receives only
            // the order-independent case ordinals, never a role spelling.
            if let Some(bool_cases) = self
                .static_transition_plan
                .bool_match_case_ordinals(static_origin)?
            {
                return self.lower_carried_bool_match(
                    builder,
                    scrutinee,
                    cases,
                    default,
                    parent,
                    env,
                    join_plan,
                    bool_cases,
                    composed_suffix,
                );
            }

            // Every non-Bool ordinary constructor family admits only the
            // Constructor class before the unchanged node tag/arity/field chain.
            // This makes all immediate scalar classes and scalar spill handles
            // fail closed before a node-only observation.
            let class = self.emit_carrier_class(builder, scrutinee)?;
            #[cfg(test)]
            if carried_match_dispatch_mutation_applies(
                CarriedMatchDispatchMutation::AdmitIntClass,
            ) {
                Self::require_one_of_i64(
                    builder,
                    class,
                    &[BoundaryClass::Constructor as i64, BoundaryClass::Int as i64],
                );
            } else {
                Self::require_i64(builder, class, BoundaryClass::Constructor as i64);
            }
            #[cfg(not(test))]
            Self::require_i64(builder, class, BoundaryClass::Constructor as i64);

            // Read identity and arity ONCE, ahead of the chain: both are properties
            // of the scrutinee, not of any case, and re-reading per case would be a
            // second answer to a question that has one.
            let tag = self.emit_carrier_tag(builder, scrutinee)?;
            let field_count = self.emit_carrier_field_count(builder, scrutinee)?;

            let merge = join_plan
                .has_continuing_predecessor
                .then(|| builder.create_block());
            if let Some(merge) = merge {
                self.append_planned_join_params(builder, merge, join_plan);
            }
            let mut merge_kind = None;

            for (index, case) in cases.iter().enumerate() {
                // ⭐ `D1` — the case's identity, keyed on this `Match` occurrence's
                // origin and the case's ordinal. ⚠ `case.constructor`, the
                // **string**, is deliberately not the key: keying on the spelling
                // would be the second derivation `D2` forbids.
                let constructor_identity = self
                    .static_transition_plan
                    .case_constructor_identity(static_origin, index)?;
                let identity = Self::carrier_identity_immediate(builder, constructor_identity.tag_abi_word()?);
                let selected = builder.create_block();
                let next = builder.create_block();
                let matched = builder.ins().icmp(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    tag,
                    identity,
                );
                builder.ins().brif(matched, selected, &[], next, &[]);

                builder.switch_to_block(selected);
                // ⚠ **The arity check the specialized route performs while
                // compiling has to be EMITTED here**, because neither operand is
                // known until the value exists. It is a real guard, not ceremony:
                // binding *n* binders over a node with fewer children would read
                // past the node. A mismatch means the producer's `field_count` and
                // the elaborator's binder count disagree — corruption, not an input
                // condition — so it takes the same failure status as every other
                // carrier ABI violation.
                let binders = i64::try_from(case.binders).map_err(|_| {
                    unsupported(LoweringCause::Capacity,
                        "BoundaryCarrier",
                        "a case binds more binders than the carrier ABI can count",
                    )
                })?;
                Self::require_i64(builder, field_count, binders);

                // ⭐ `§2g`: *"projected children remain `Carried`."* Each binder is
                // a runtime projection, and it enters `case_env` **in the carried
                // phase** — which is the exact clause `§2h`'s control demands.
                let mut bindings = Vec::with_capacity(case.binders);
                for position in 0..case.binders {
                    let child = self.emit_carrier_field(builder, scrutinee, position)?;
                    let expected = self.static_transition_plan
                        .recursive_residual_binder_affected(constructor_identity, position)?;
                    #[cfg(feature = "px8-ds-test-support")]
                    let before = recursive_residual_class_calls(builder.func, self.carrier_refs()?.class);
                    #[cfg(feature = "px8-ds-test-support")]
                    let emit = recursive_residual_guard_enabled(expected);
                    #[cfg(not(feature = "px8-ds-test-support"))]
                    let emit = expected;
                    if emit {
                        self.refuse_private_recursive_residual(builder, child)?;
                    }
                    #[cfg(feature = "px8-ds-test-support")]
                    record_recursive_residual_match_guard(
                        "joins", constructor_identity, position, expected,
                        recursive_residual_class_calls(builder.func, self.carrier_refs()?.class) - before,
                    )?;
                    bindings.push(LoweringOperand::Carried(child));
                }
                let case_env = env_with_operands(bindings, env);
                let body = self.case_body_occurrence(parent, index, &case.body)?;
                let body_origin = body.static_origin;
            let lowered = match composed_suffix {
                Some(suffix) if !suffix.is_empty() => {
                    self.lower_computational_producer_expr(builder, body, &case_env, suffix)?
                }
                Some(_) | None => self.lower_expr(builder, body, &case_env)?,
            };
                if self.seal_source_trap_branch(builder, &lowered)? {
                    builder.switch_to_block(next);
                    continue;
                }
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a merge despite a continuing predecessor".to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    join_plan,
                    body_origin,
                    lowered,
                    &mut merge_kind,
                    "a carried `Match` arm",
                )?;

                builder.switch_to_block(next);
            }

            // ── ⛔ THE CLOSED DEFAULT — `AC-C3`'s negative arm ─────────────────
            //
            // ⭐ Routed through the existing [`Self::seal_source_trap_branch`]
            // rather than spelling the trap encoding a second time: if the encoding
            // ever changes, both move together. A constructor outside the
            // artifact-static case set lands here, at runtime, and returns.
            let defaulted = LoweringOperand::Specialized(Lowered::Trap(default.clone()));
            if !self.seal_source_trap_branch(builder, &defaulted)? {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "Match",
                    "the carried match's closed default did not seal its branch",
                ));
            }

            let Some(merge) = merge else {
                let unreachable_continuation = builder.create_block();
                builder.switch_to_block(unreachable_continuation);
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            };
            self.finish_planned_join(
                builder,
                merge,
                join_plan,
                merge_kind,
                "a carried `Match` join",
            )
        }
}

impl<'a> Lowering<'a> {
        fn abort_borrowed_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            default: &RuntimeTrap,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let failure = builder.ins().iconst(types::I64, -1);
            builder.ins().return_(&[failure]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            let unreachable = builder.create_block();
            builder.switch_to_block(unreachable);
            Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())))
        }

        /// `static_origin` is the origin of the **match occurrence** whose cases
        /// these are; case *i*'s body is `child(static_origin, 1 + i)`.
        ///
        /// Each arm is lowered beneath `arm_suffix`, as the represented lane
        /// lowers its own. An arm's effect must run in that continuation: a tree
        /// built as a value first cannot be driven afterwards.
        pub(super) fn lower_borrowed_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            pointer: cranelift_codegen::ir::Value,
            cases: &[crate::RuntimeMatchCase],
            default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
            join_plan: &JoinPlanToken,
            arm_suffix: &[EliminatorFrame<'_>],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            // Process-family matches can emit a borrowed leaf even when the
            // checked element has no borrowed constructor identity.
            let Some(identities) = cases.iter().map(|case| {
                borrowed_constructor_identity(&self.process_symbols, &case.constructor)
            }).collect::<Option<Vec<_>>>() else {
                return self.abort_borrowed_match(builder, default);
            };
            let kind = builder
                .ins()
                .load(types::I64, MemFlags::trusted(), pointer, 0);
            Self::require_i64(builder, kind, 2);
            let tag = builder
                .ins()
                .load(types::I64, MemFlags::trusted(), pointer, 8);
            let arity = builder
                .ins()
                .load(types::I64, MemFlags::trusted(), pointer, 24);
            let pointer_type = builder.func.dfg.value_type(pointer);
            let fields = builder
                .ins()
                .load(pointer_type, MemFlags::trusted(), pointer, 16);
            if let [case] = cases {
                let (expected_tag, expected_arity) = identities[0];
                if case.binders != expected_arity {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        format!("{} borrowed arity mismatch", case.constructor),
                    ));
                }
                let arm = builder.create_block();
                let rejected = builder.create_block();
                let selected = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    tag,
                    expected_tag,
                );
                builder.ins().brif(selected, arm, &[], rejected, &[]);
                builder.switch_to_block(rejected);
                let failure = builder.ins().iconst(types::I64, -1);
                builder.ins().return_(&[failure]);
                self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                builder.switch_to_block(arm);
                Self::require_i64(builder, arity, expected_arity as i64);
                if expected_arity != 0 {
                    Self::require_nonzero(builder, fields);
                }
                let arm_env = env_with_operands(
                    (0..expected_arity).map(|index| {
                        let field = builder.ins().iadd_imm(fields, (index * 32) as i64);
                        LoweringOperand::Specialized(Lowered::BorrowedNativeValue { pointer: field })
                    }),
                    env,
                );
                // The single-case fast path is still case 0 of this match.
                let body = self.case_body_occurrence(parent, 0, &case.body)?;
                return self.lower_join_arm(builder, body, &arm_env, arm_suffix);
            }
            let merge = join_plan
                .has_continuing_predecessor
                .then(|| builder.create_block());
            if let Some(merge) = merge {
                self.append_planned_join_params(builder, merge, join_plan);
            }
            let mut test_block = builder.current_block().expect("borrowed match block");
            let mut merge_kind = None;
            for (index, (case, (expected_tag, expected_arity))) in
                cases.iter().zip(identities).enumerate()
            {
                if case.binders != expected_arity {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "Match",
                        format!("{} borrowed arity mismatch", case.constructor),
                    ));
                }
                let arm = builder.create_block();
                let next = builder.create_block();
                if builder.current_block() != Some(test_block) {
                    builder.switch_to_block(test_block);
                }
                let selected = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    tag,
                    expected_tag,
                );
                builder.ins().brif(selected, arm, &[], next, &[]);
                builder.switch_to_block(arm);
                Self::require_i64(builder, arity, expected_arity as i64);
                if expected_arity != 0 {
                    Self::require_nonzero(builder, fields);
                }
                let arm_env = env_with_operands(
                    (0..expected_arity).map(|index| {
                        let field = builder.ins().iadd_imm(fields, (index * 32) as i64);
                        LoweringOperand::Specialized(Lowered::BorrowedNativeValue { pointer: field })
                    }),
                    env,
                );
                let body = self.case_body_occurrence(parent, index, &case.body)?;
                let lowered = self.lower_join_arm(builder, body, &arm_env, arm_suffix)?;
                if !self.seal_source_trap_branch(builder, &lowered)? {
                    let merge = merge.ok_or_else(|| {
                        backend_module(LoweringCause::PlannerInvariant,
                            "join plan omitted a merge despite a continuing predecessor".to_string(),
                        )
                    })?;
                    self.jump_planned_join_arm(
                        builder,
                        merge,
                        join_plan,
                        body.static_origin,
                        lowered,
                        &mut merge_kind,
                        "a borrowed `Match` arm",
                    )?;
                }
                test_block = next;
            }
            builder.switch_to_block(test_block);
            let failure = builder.ins().iconst(types::I64, -1);
            builder.ins().return_(&[failure]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            let Some(merge) = merge else {
                let unreachable_continuation = builder.create_block();
                builder.switch_to_block(unreachable_continuation);
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            };
            self.finish_planned_join(
                builder,
                merge,
                join_plan,
                merge_kind,
                "a borrowed `Match` join",
            )
        }
}

impl<'a> Lowering<'a> {
    /// Splits the suffix of a borrowed match when its arms must join first.
    ///
    /// Which arm runs is known only at run time. A computational frame that a
    /// lifted recursive result returns to runs again on values that are built at
    /// run time. So it receives the joined value and is lowered once, for every
    /// case, and not beneath each arm for the one case that the arm selects.
    fn borrowed_arm_suffix<'s, 'f>(
        &self,
        cases: &[crate::RuntimeMatchCase],
        suffix: &'s [EliminatorFrame<'f>],
    ) -> (&'s [EliminatorFrame<'f>], Option<JoinedSuffix<'s, 'f>>) {
        let lifted_host = super::first_computational_consumer(suffix).is_some_and(|frame| {
            self.is_lifted_host_target(frame.checked_frame_id)
                || frame.cases.iter().any(|case| !case.lifted_host_positions.is_empty())
        });
        if cases.len() > 1 && lifted_host {
            (&[], Some(JoinedSuffix::direct(suffix)))
        } else {
            (suffix, None)
        }
    }

    /// Match a borrowed process input under pending eliminators.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_borrowed_match_composed(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        pointer: cranelift_codegen::ir::Value,
        cases: &[crate::RuntimeMatchCase],
        default: &RuntimeTrap,
        parent: SourceParent,
        env: &[LoweringEnvironmentBinding],
        eliminators: &[EliminatorFrame<'_>],
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let (arm_suffix, after_join) =
            match self.join_once_suffix(parent.static_origin, eliminators)? {
                (_, None) => {
                    let (arm_suffix, after_join) = self.borrowed_arm_suffix(cases, eliminators);
                    (std::borrow::Cow::Borrowed(arm_suffix), after_join)
                }
                joined_once => joined_once,
            };
        let join_plan =
            self.consumed_composed_join_plan_token(parent.static_origin, &arm_suffix)?;
        let joined = self.lower_borrowed_match(
            builder,
            pointer,
            cases,
            default,
            parent,
            env,
            &join_plan,
            &arm_suffix,
        )?;
        self.continue_joined_operand(builder, joined, after_join)
    }
}

#[derive(Clone, Copy)]
pub(super) enum OptionSelectionMode<'e, 'b> {
    OrdinaryJoin,
    /// An empty suffix lowers each arm as an ordinary expression, as C's HostResult arm does; P never passes an empty list.
    ComposedContinuation { eliminators: &'e [EliminatorFrame<'b>] },
}

impl<'a> Lowering<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_borrowed_option_selection(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        present: cranelift_codegen::ir::Value,
        value: cranelift_codegen::ir::Value,
        none: &str,
        some: &str,
        cases: &[crate::RuntimeMatchCase],
        default: &RuntimeTrap,
        parent: SourceParent,
        env: &[LoweringEnvironmentBinding],
        mode: OptionSelectionMode<'_, '_>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let static_origin = parent.static_origin;
        let arms;
        let (mode, after_join) = match mode {
            OptionSelectionMode::OrdinaryJoin => (mode, None),
            OptionSelectionMode::ComposedContinuation { eliminators } => {
                let (arm_suffix, after_join) = self.join_once_suffix(static_origin, eliminators)?;
                arms = arm_suffix;
                (
                    OptionSelectionMode::ComposedContinuation {
                        eliminators: &arms,
                    },
                    after_join,
                )
            }
        };
        let (join_plan, some_block, none_block, merge, construct, arity_error, merge_error) =
            match mode {
                OptionSelectionMode::OrdinaryJoin => {
                    let join_plan = self.consumed_join_plan_token(static_origin)?;
                    let merge = join_plan.has_continuing_predecessor.then(|| builder.create_block());
                    if let Some(merge) = merge {
                        self.append_planned_join_params(builder, merge, &join_plan);
                    }
                    let some_block = builder.create_block();
                    let none_block = builder.create_block();
                    (join_plan, some_block, none_block, merge, "Match",
                     "borrowed Option arity mismatch",
                     "borrowed Option join omitted a merge despite a continuing predecessor")
                }
                OptionSelectionMode::ComposedContinuation { eliminators } => {
                    let join_plan = self.consumed_composed_join_plan_token(static_origin, eliminators)?;
                    let some_block = builder.create_block();
                    let none_block = builder.create_block();
                    let merge = join_plan.has_continuing_predecessor.then(|| builder.create_block());
                    if let Some(merge) = merge {
                        self.append_planned_join_params(builder, merge, &join_plan);
                    }
                    (join_plan, some_block, none_block, merge, "ComputationalMatch",
                     "borrowed Option producer arity mismatch",
                     "join plan omitted a producer BorrowedOption merge despite a continuing predecessor")
                }
            };
        let mut merge_kind = None;
        let mut terminal_trap = None;
        builder.ins().brif(present, some_block, &[], none_block, &[]);
        for (block, symbol, fields) in [
            (some_block, some, vec![Lowered::Int { value, known: None }]),
            (none_block, none, Vec::new()),
        ] {
            builder.switch_to_block(block);
            let case = cases.iter().enumerate().find(|(_, case)| case.constructor == symbol);
            let (arm_origin, lowered) = match case {
                Some((index, case)) => {
                    if case.binders != fields.len() {
                        return Err(unsupported(LoweringCause::PlannerInvariant, construct, arity_error));
                    }
                    let arm_env = env_with(fields, env);
                    let body = self.case_body_occurrence(parent, index, &case.body)?;
                    let lowered = match mode {
                        OptionSelectionMode::OrdinaryJoin => self.lower_expr(builder, body, &arm_env)?,
                        OptionSelectionMode::ComposedContinuation { eliminators } => {
                            self.lower_join_arm(builder, body, &arm_env, eliminators)?
                        }
                    };
                    (body.static_origin, lowered)
                }
                None => match mode {
                    OptionSelectionMode::OrdinaryJoin => {
                        let failure = builder.ins().iconst(types::I64, -1);
                        builder.ins().return_(&[failure]);
                        self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                        continue;
                    }
                    OptionSelectionMode::ComposedContinuation { .. } => (
                        static_origin,
                        LoweringOperand::Specialized(Lowered::Trap(default.clone())),
                    ),
                },
            };
            if matches!(mode, OptionSelectionMode::OrdinaryJoin) {
                match &lowered {
                    LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                        terminal_trap.get_or_insert_with(|| trap.clone());
                    }
                    LoweringOperand::Residual(_) => {}
                    LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
                }
            }
            if self.seal_source_trap_branch(builder, &lowered)? {
                continue;
            }
            let merge = merge.ok_or_else(|| backend_module(LoweringCause::PlannerInvariant, merge_error.to_string()))?;
            self.jump_planned_join_arm(
                builder, merge, &join_plan, arm_origin, lowered, &mut merge_kind, construct,
            )?;
        }
        let Some(merge) = merge else {
            let unreachable_continuation = builder.create_block();
            builder.switch_to_block(unreachable_continuation);
            let trap = match mode {
                OptionSelectionMode::OrdinaryJoin => terminal_trap.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "borrowed Option join omitted both a continuing predecessor and a source \
                         trap".to_string(),
                    )
                })?,
                OptionSelectionMode::ComposedContinuation { .. } => default.clone(),
            };
            return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
        };
        self.finish_planned_join_then(
            builder, merge, &join_plan, merge_kind, construct, after_join,
        )
    }
}

impl<'a> Lowering<'a> {
        #[allow(clippy::too_many_arguments)]
        pub(super) fn lower_dynamic_host_result_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            success: cranelift_codegen::ir::Value,
            error: Lowered,
            ok: Lowered,
            err_constructor: &str,
            ok_constructor: &str,
            cases: &[crate::RuntimeMatchCase],
            default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            // D8: the source traversal consumed the origin-keyed contract before
            // reaching this helper. Reborrow it before creating a block or lowering
            // either arm. The specialized HostResult scrutinee is not a selector
            // for the result representation.
            let join_plan = self.consumed_join_plan_token(static_origin)?;
            let merge = join_plan
                .has_continuing_predecessor
                .then(|| builder.create_block());
            if let Some(merge) = merge {
                #[cfg(test)]
                D8_JOIN_MERGES_CREATED.with(|count| count.set(count.get() + 1));
                self.append_planned_join_params(builder, merge, &join_plan);
                #[cfg(test)]
                if D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get)
                    == JoinConsumptionMutation::DispositionDynamicHostResultMerge
                {
                    self.function_local
                        .dispositioned_join_origins
                        .insert(static_origin);
                }
            }
            let ok_block = builder.create_block();
            let err_block = builder.create_block();
            let mut merge_kind = None;
            builder.ins().brif(success, ok_block, &[], err_block, &[]);
            for (block, constructor, payload) in [
                (ok_block, ok_constructor, ok),
                (err_block, err_constructor, error),
            ] {
                builder.switch_to_block(block);
                let Some((index, case)) = cases
                    .iter()
                    .enumerate()
                    .find(|(_, case)| case.constructor == constructor && case.binders == 1)
                else {
                    let failure = builder.ins().iconst(types::I64, -1);
                    builder.ins().return_(&[failure]);
                    self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                    continue;
                };
                let arm_env = env_with([payload], env);
                let body = self.case_body_occurrence(parent, index, &case.body)?;
                let lowered = self.lower_expr(builder, body, &arm_env)?;
                if self.seal_source_trap_branch(builder, &lowered)? {
                    continue;
                }
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a merge despite a continuing predecessor".to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    &join_plan,
                    body.static_origin,
                    lowered,
                    &mut merge_kind,
                    "Match",
                )?;
            }
            let Some(merge) = merge else {
                let unreachable_continuation = builder.create_block();
                builder.switch_to_block(unreachable_continuation);
                return Ok(LoweringOperand::Specialized(Lowered::Trap(default.clone())));
            };
            self.finish_planned_join(builder, merge, &join_plan, merge_kind, "Match")
        }
}

impl<'a> Lowering<'a> {
        #[allow(clippy::too_many_arguments)]
        pub(super) fn lower_bounded_nat_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            nat: BoundedNatV1,
            structural: bool,
            cases: &[crate::RuntimeMatchCase],
            _default: &RuntimeTrap,
            static_origin_at: SourceParent,
            env: &[LoweringEnvironmentBinding],
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = static_origin_at.static_origin;
            let join_plan = self.consumed_join_plan_token(static_origin)?;
            self.lower_bounded_nat_match_with_plan(
                builder,
                nat,
                structural,
                cases,
                _default,
                static_origin_at,
                env,
                &join_plan,
                None,
            )
        }

        #[allow(clippy::too_many_arguments)]
        fn lower_bounded_nat_match_with_plan(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            nat: BoundedNatV1,
            structural: bool,
            cases: &[crate::RuntimeMatchCase],
            _default: &RuntimeTrap,
            parent: SourceParent,
            env: &[LoweringEnvironmentBinding],
            join_plan: &JoinPlanToken,
            composed_suffix: Option<&[EliminatorFrame<'_>]>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            let static_origin = parent.static_origin;
            let (arm_suffix, after_join) =
                self.join_once_suffix(static_origin, composed_suffix.unwrap_or(&[]))?;
            if let Some(after_join) = after_join {
                if !arm_suffix.is_empty() {
                    return Err(Self::refused_in_arm("selects by a number"));
                }
                return self.lower_bounded_nat_match_with_plan_then_continue(
                    builder, nat, structural, cases, _default, parent, env, after_join,
                );
            }
            let zero = cases.iter().enumerate().find(|(_, case)| {
                case.constructor == self.process_symbols.nat_zero && case.binders == 0
            });
            let suc = cases.iter().enumerate().find(|(_, case)| {
                case.constructor == self.process_symbols.nat_suc && case.binders == 1
            });
            let (Some(zero), Some(suc)) = (zero, suc) else {
                return Err(unsupported(LoweringCause::Fragment,
                    "BoundedNat",
                    "structural Nat match requires exact Zero and Suc predecessor arms",
                ));
            };
            let zero_block = builder.create_block();
            let suc_block = builder.create_block();
            let merge = join_plan
                .has_continuing_predecessor
                .then(|| builder.create_block());
            if let Some(merge) = merge {
                self.append_planned_join_params(builder, merge, join_plan);
            }
            let predecessor = nat.predecessor(builder);
            let is_zero =
                builder
                    .ins()
                    .icmp_imm(cranelift_codegen::ir::condcodes::IntCC::Equal, nat.value, 0);
            builder.ins().brif(is_zero, zero_block, &[], suc_block, &[]);
            let mut merge_kind = None;
            let mut terminal_trap = None;
            for (block, (index, case), predecessor) in [
                (zero_block, zero, None),
                (suc_block, suc, Some(predecessor)),
            ] {
                builder.switch_to_block(block);
                let arm_env = predecessor
                    .map(|predecessor| {
                        vec![if structural {
                            Lowered::StructuralNat(StructuralNatV1 {
                                value: predecessor.value,
                            })
                        } else {
                            Lowered::BoundedNat(predecessor)
                        }]
                    })
                    .unwrap_or_default();
                let mut arm_env = env_with(arm_env, &[]);
                arm_env.extend_from_slice(env);
                let body = self.case_body_occurrence(parent, index, &case.body)?;
                let lowered = self.lower_join_arm(builder, body, &arm_env, &arm_suffix)?;
                match &lowered {
                    LoweringOperand::Specialized(Lowered::Trap(trap)) => {
                        terminal_trap.get_or_insert_with(|| trap.clone());
                    }
                    LoweringOperand::Residual(_) => {}
                    LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => {}
                }
                if self.seal_source_trap_branch(builder, &lowered)? {
                    continue;
                }
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a BoundedNat merge despite a continuing predecessor"
                            .to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    join_plan,
                    body.static_origin,
                    lowered,
                    &mut merge_kind,
                    "BoundedNat",
                )?;
            }
            let Some(merge) = merge else {
                let unreachable = builder.create_block();
                builder.switch_to_block(unreachable);
                let trap = terminal_trap.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "BoundedNat join omitted both a continuing predecessor and a source trap"
                            .to_string(),
                    )
                })?;
                return Ok(LoweringOperand::Specialized(Lowered::Trap(trap)));
            };
            self.finish_planned_join(builder, merge, join_plan, merge_kind, "BoundedNat")
        }
}

impl<'a> Lowering<'a> {
        pub(super) fn lower_dynamic_constructor_match(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            dynamic: DynamicConstructorV1,
            continuation: DynamicConstructorContinuation<'_>,
        ) -> Result<LoweringOperand, CraneliftBackendError> {
            validate_dynamic_constructor_alternatives(
                dynamic
                    .alternatives
                    .iter()
                    .map(|alternative| (alternative.tag, alternative.constructor.as_str())),
            )?;

            let source_default = match continuation {
                DynamicConstructorContinuation::Ordinary { default, .. }
                | DynamicConstructorContinuation::Producer { default, .. } => default,
            };
            let static_origin = match continuation {
                DynamicConstructorContinuation::Ordinary { static_origin, .. }
                | DynamicConstructorContinuation::Producer { static_origin, .. } => static_origin,
            };
            let (arm_suffix, after_join, join_plan) = match continuation {
                DynamicConstructorContinuation::Producer { eliminators, .. } => {
                    let (arm_suffix, after_join) = self.join_once_suffix(static_origin, eliminators)?;
                    let join_plan = self.consumed_composed_join_plan_token(static_origin, &arm_suffix)?;
                    (arm_suffix, after_join, join_plan)
                }
                DynamicConstructorContinuation::Ordinary { .. } => {
                    (std::borrow::Cow::Borrowed(&[][..]), None, self.consumed_join_plan_token(static_origin)?)
                }
            };
            let merge = join_plan.has_continuing_predecessor.then(|| {
                let merge = builder.create_block();
                self.append_planned_join_params(builder, merge, &join_plan);
                merge
            });
            let mut test_block = builder
                .current_block()
                .expect("dynamic constructor match block");
            let mut merge_kind = None;
            for alternative in dynamic.alternatives {
                let arm = builder.create_block();
                let next = builder.create_block();
                if builder.current_block() != Some(test_block) {
                    builder.switch_to_block(test_block);
                }
                let selected = builder.ins().icmp_imm(
                    cranelift_codegen::ir::condcodes::IntCC::Equal,
                    dynamic.discriminator,
                    alternative.tag,
                );
                builder.ins().brif(selected, arm, &[], next, &[]);
                builder.switch_to_block(arm);
                let (cases, default, env, parent) = match continuation {
                    DynamicConstructorContinuation::Ordinary {
                        cases,
                        default,
                        env,
                        static_origin,
                        body_owner,
                    }
                    | DynamicConstructorContinuation::Producer {
                        cases,
                        default,
                        env,
                        static_origin,
                        body_owner,
                        ..
                    } => (cases, default, env, SourceParent { static_origin, body_owner }),
                };
                let (index, case) = match select_dynamic_constructor_case(cases, &alternative, default)?
                {
                    Ok(selected) => selected,
                    Err(_owned_default) => {
                        let failure = builder.ins().iconst(types::I64, -4);
                        builder.ins().return_(&[failure]);
                        self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
                        test_block = next;
                        continue;
                    }
                };
                let arm_env = materialize_dynamic_constructor_env(&alternative, env);
                let body = self.case_body_occurrence(parent, index, &case.body)?;
                let lowered = match continuation {
                    DynamicConstructorContinuation::Ordinary { .. } => {
                        self.lower_expr(builder, body, &arm_env)?
                    }
                    DynamicConstructorContinuation::Producer { .. } => {
                        self.lower_join_arm(builder, body, &arm_env, &arm_suffix)?
                    }
                };
                if self.seal_source_trap_branch(builder, &lowered)? {
                    test_block = next;
                    continue;
                }
                let merge = merge.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "join plan omitted a DynamicConstructor merge despite a continuing \
                         predecessor"
                            .to_string(),
                    )
                })?;
                self.jump_planned_join_arm(
                    builder,
                    merge,
                    &join_plan,
                    body.static_origin,
                    lowered,
                    &mut merge_kind,
                    "DynamicConstructor",
                )?;
                test_block = next;
            }
            builder.switch_to_block(test_block);
            let malformed = builder
                .ins()
                .iconst(types::I64, MALFORMED_DYNAMIC_CONSTRUCTOR_STATUS);
            builder.ins().return_(&[malformed]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            let Some(merge) = merge else {
                let unreachable_continuation = builder.create_block();
                builder.switch_to_block(unreachable_continuation);
                return Ok(LoweringOperand::Specialized(Lowered::Trap(
                    source_default.clone(),
                )));
            };
            self.finish_planned_join_then(
                builder, merge, &join_plan, merge_kind, "DynamicConstructor", after_join,
            )
        }
}

impl<'a> Lowering<'a> {
        /// Take the pre-emission result contract for this exact source join.
        ///
        /// Consumption is recorded before a merge block can be created. A second
        /// call to this method in one generated function is therefore a planner /
        /// lowering disagreement. Legitimate traversal re-entry goes through
        /// [`Self::enter_source_occurrence_plan`] and only reborrows the token.
        pub(super) fn consume_join_plan(
            &mut self,
            origin: StaticOriginId,
        ) -> Result<JoinPlanToken, CraneliftBackendError> {
            let token = self.static_transition_plan.join_plan_token(origin)?;
            if token.origin != origin {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "source join consumed a result plan for a different origin".to_string(),
                ));
            }
            #[cfg(test)]
            match D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get) {
                JoinConsumptionMutation::Exact => {}
                JoinConsumptionMutation::SkipFirst
                    if self.function_local.consumed_join_origins.is_empty() =>
                {
                    return Ok(token);
                }
                JoinConsumptionMutation::DuplicateFirst
                    if self.function_local.consumed_join_origins.is_empty() =>
                {
                    self.function_local.consumed_join_origins.insert(origin);
                }
                JoinConsumptionMutation::SkipFirst
                | JoinConsumptionMutation::DuplicateFirst
                | JoinConsumptionMutation::IncludeStaticallyUnselected
                | JoinConsumptionMutation::OmitFirstStaticallyUnselectedMatchCase
                | JoinConsumptionMutation::OmitSourceMachineComputationalMatchSelection
                | JoinConsumptionMutation::MaterializeFirstUnselectedMatchJoin
                | JoinConsumptionMutation::AttachEntryToFirstMaterializedDead
                | JoinConsumptionMutation::ForceMaterializedDeadOverlapWithEntry
                | JoinConsumptionMutation::DispositionDynamicHostResultMerge => {}
            }
            if !self.function_local.consumed_join_origins.insert(origin) {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "one source join consumed its static result plan more than once".to_string(),
                ));
            }
            Ok(token)
        }
}

impl<'a> Lowering<'a> {
        /// Disposition every planned join in a statically unselected source branch.
        ///
        /// The planner derives the subtree from its validated positional-child
        /// inventory and stops at declared-unit owner boundaries. Lowering supplies
        /// only the exact branch root it proved dead; it maintains no second source
        /// spelling inventory.
        pub(super) fn disposition_statically_unselected_source_subtree(
            &mut self,
            root: StaticOriginId,
            seat: UnselectedRootSeat,
        ) -> Result<(), CraneliftBackendError> {
            self.function_local.static_closeout_pending = true;
            self.function_local.statically_unselected_roots.entry(root).or_insert(seat);
            #[cfg(test)]
            if D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get)
                == JoinConsumptionMutation::IncludeStaticallyUnselected
            {
                return Ok(());
            }
            let joins = self
                .static_transition_plan
                .source_join_origins_in_owner_subtree(root)?;
            for origin in joins {
                // **`RT-MATERIALIZED-DEAD-JOIN-RECONCILE` `D1` -- a join lowering
                // actually CONSUMED is never dispositioned dead.**
                //
                // `finalize_join_disposition` requires `consumed united with
                // dispositioned` to cover `required` and to be DISJOINT, so the
                // two sets are one partition. An origin that lowering emitted and
                // this walk also dispositions lands in both halves: the overlap
                // check passes only because the CFG half runs later, where it
                // surfaces as *"materialized-but-dead source join ... retained a
                // reachable block"* -- a contradiction reported one plane away
                // from where it was created.
                //
                // The reachability of the arm is NOT the question here, and
                // treating it as one is what made two successive re-entry
                // predicates fail in opposite directions. Widening a re-entry
                // predicate to retain this arm removes it from `dispositioned`
                // without adding it to `consumed`, so the SAME partition breaks
                // through the other face -- *"left planned source join ... neither
                // emitted nor statically unselected"* -- and it does so for every
                // genuinely unselected arm in the program, not just this one.
                // MEASURED: the narrowest such widening cost 12 lib regressions
                // and still did not close the witness.
                //
                // Consumption is the authority because it is a FACT lowering
                // already established by emitting the block, not an inference
                // about control flow. Deciding from it makes the partition
                // consistent by construction.
                #[cfg(test)]
                let force_overlap = D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get)
                    == JoinConsumptionMutation::ForceMaterializedDeadOverlapWithEntry;
                #[cfg(not(test))]
                let force_overlap = false;
                if !force_overlap && self.function_local.consumed_join_origins.contains(&origin) {
                    continue;
                }
                self.function_local
                    .dispositioned_join_origins
                    .insert(origin);
            }
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Record one case reached by static `Match` selection.
        ///
        /// `Match` lays its validated positional children out as the scrutinee
        /// followed by every case body. The complete root population comes from the
        /// planner's checked child inventory; lowering supplies only the reached
        /// case index. An empty selection records the default/no-match route.
        ///
        /// This deliberately defers disposition until generated-function closure.
        /// A recursive producer can revisit the same source occurrence and select a
        /// second case, so the emission-reachable population is the union of every
        /// observed selection, not the first constructor seen.
        pub(super) fn disposition_statically_unselected_match_cases(
            &mut self,
            match_origin: StaticOriginId,
            selected_case: Option<usize>,
        ) -> Result<(), CraneliftBackendError> {
            let case_bodies = self
                .static_transition_plan
                .source_match_case_body_origins(match_origin)?;
            let case_count = case_bodies.len();
            if selected_case.is_some_and(|index| index >= case_count) {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "selected source Match case is outside the validated child population".to_string(),
                ));
            }
            #[cfg(test)]
            if matches!(
                D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get),
                JoinConsumptionMutation::MaterializeFirstUnselectedMatchJoin
                    | JoinConsumptionMutation::AttachEntryToFirstMaterializedDead
                    | JoinConsumptionMutation::ForceMaterializedDeadOverlapWithEntry
            ) {
                let mut materialized = None;
                for (index, root) in case_bodies.iter().copied().enumerate() {
                    if selected_case == Some(index) {
                        continue;
                    }
                    if let Some(origin) = self
                        .static_transition_plan
                        .source_join_origins_in_owner_subtree(root)?
                        .into_iter()
                        .next()
                    {
                        materialized = Some(origin);
                        break;
                    }
                }
                if let Some(origin) = materialized {
                    if !self.function_local.consumed_join_origins.contains(&origin) {
                        self.consume_join_plan(origin)?;
                    }
                }
            }
            self.function_local.static_closeout_pending = true;
            let reached = self
                .function_local
                .emission_reachable_match_cases
                .entry(match_origin)
                .or_default();
            if let Some(index) = selected_case {
                reached.insert(index);
            }
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Close every recorded static `Match` selection against its validated
        /// positional-child population.
        /// A planned recursive predecessor makes every case reachable only
        /// when its producer construct is itself reachable; a call written
        /// inside a case this closeout excludes is never emitted and has no
        /// return edge.
        pub(super) fn close_statically_unselected_match_cases(&mut self) -> Result<(), CraneliftBackendError> {
            let mut matches = BTreeMap::new();
            for (&match_origin, reached_cases) in &self.function_local.emission_reachable_match_cases {
                let case_bodies = self
                    .static_transition_plan
                    .source_match_case_body_origins(match_origin)?;
                let owner_ret_only = self.static_transition_plan
                    .owner_fed_match_population(match_origin, self.defining_emission_owner)?;
                // P2: mutate only the closeout consumer to an ordinary answer.
                // The C2 emitter still traps Vis, so an undisposed Vis join is
                // attributable to the missing owner-specific S2 disposition.
                #[cfg(feature = "px8-ds-test-support")]
                let owner_ret_only = owner_ret_only.filter(|_| {
                    !crate::cranelift_backend::planning::force_owner_join_ordinary()
                });
                let final_reachable: BTreeSet<usize> =
                    if let Some(ret) = owner_ret_only {
                        // Every re-entering edge is in the owner witness. A
                        // claimed-dead case whose join was emitted must refuse
                        // before the consumed-skip in subtree disposition.
                        for (index, root) in case_bodies.iter().copied().enumerate() {
                            if index == ret {
                                continue;
                            }
                            for join in self.static_transition_plan
                                .source_join_origins_in_owner_subtree(root)?
                            {
                                // P3: supply the normally-impossible ledger
                                // state at the closure boundary, without
                                // changing the emitter's C2 trap. A natural
                                // Vis-body emission stops earlier on its IH.
                                #[cfg(feature = "px8-ds-test-support")]
                                if FORCE_OWNER_VIS_JOIN_CONSUMED.with(std::cell::Cell::get)
                                    && OWNER_VIS_JOIN_CONSUMPTION_APPLICATIONS.with(|count| {
                                        if count.get() == 0 {
                                            count.set(1);
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                {
                                    self.function_local.consumed_join_origins.insert(join);
                                }
                                if self.function_local.consumed_join_origins.contains(&join) {
                                    return Err(backend_module(LoweringCause::PlannerInvariant,
                                        "an owner-fed Match emitted a non-Ret case body".to_string(),
                                    ));
                                }
                            }
                        }
                        BTreeSet::from([ret])
                    } else {
                        reached_cases.clone()
                    };
                matches.insert(match_origin, (case_bodies, owner_ret_only, final_reachable));
            }

            let calls = self.static_transition_plan.continuation_calls()?;
            loop {
                let mut dead = BTreeSet::new();
                for &root in self.function_local.statically_unselected_roots.keys() {
                    dead.extend(self.static_transition_plan.source_origins_in_owner_subtree(root)?);
                }
                for (case_bodies, _, final_reachable) in matches.values() {
                    for (index, &body) in case_bodies.iter().enumerate() {
                        if !final_reachable.contains(&index) {
                            dead.extend(self.static_transition_plan.source_origins_in_owner_subtree(body)?);
                        }
                    }
                }

                // Only owner-local excluded subtrees contribute to `dead`.
                // Cross-owner producers therefore conservatively stay live.
                let mut changed = false;
                for call in calls.iter() {
                    let producer = call.producer_construct_origin();
                    if dead.contains(&producer)
                        && !self.function_local.lowered_construct_origins.contains(&producer)
                    {
                        continue;
                    }
                    if let Some((bodies, None, final_reachable)) =
                        matches.get_mut(&call.continuation_origin())
                    {
                        if final_reachable.len() < bodies.len() {
                            // M-b GAP: no measured row distinguishes this contribution while consumption
                            // wins (F1, the join closeout and F2 defer to an emitted or lowered item). It
                            // keeps a planned item that is neither emitted nor lowered, in a case reached
                            // through a live call, refused rather than settled StaticallyUnselected.
                            final_reachable.extend(0..bodies.len());
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }

            for (case_bodies, _, final_reachable) in matches.into_values() {
                #[cfg(test)]
                let mut omitted_for_mutation = false;
                for (index, root) in case_bodies.into_iter().enumerate() {
                    if final_reachable.contains(&index) {
                        if let Some(ledger) = &mut self.continuation_candidates {
                            ledger.branch_closeout.reached_case_roots.insert(root);
                        }
                        continue;
                    }
                    #[cfg(test)]
                    if !omitted_for_mutation
                        && D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get)
                            == JoinConsumptionMutation::OmitFirstStaticallyUnselectedMatchCase
                    {
                        omitted_for_mutation = true;
                        continue;
                    }
                    self.disposition_statically_unselected_source_subtree(root, UnselectedRootSeat::MatchCloseout)?;
                }
            }
            if let Some(ledger) = &mut self.continuation_candidates {
                ledger.branch_closeout.witnessed_roots.extend(
                    self.function_local.statically_unselected_roots.iter()
                        .filter(|(_, seat)| WITNESSED_UNSELECTED_SEATS.contains(seat))
                        .map(|(&root, &seat)| (root, seat)),
                );
            }
            self.function_local.static_closeout_pending = false;
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Reborrow a contract after the source traversal has consumed it.
        ///
        /// Merge helpers may be reached long after a computational eliminator was
        /// installed. They do not constitute another source occurrence and must
        /// therefore neither mint nor consume a second contract.
        pub(super) fn consumed_join_plan_token(
            &self,
            origin: StaticOriginId,
        ) -> Result<JoinPlanToken, CraneliftBackendError> {
            if !self.function_local.consumed_join_origins.contains(&origin) {
                return Err(backend_module(LoweringCause::PlannerInvariant, format!(
                    "source join {origin:?} requested its static result plan before consumption",
                )));
            }
            self.static_transition_plan.join_plan_token(origin)
        }

    // Out of line, so the joined value and the continuation's
    // result occupy this frame, not the recursive lowering frame that calls it.
    #[inline(never)]
    pub(super) fn finish_planned_join_then(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        merge: cranelift_codegen::ir::Block,
        join_plan: &JoinPlanToken,
        merge_kind: Option<ScalarMergeKind>,
        join: &'static str,
        after_join: Option<JoinedSuffix<'_, '_>>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let joined = self.finish_planned_join(builder, merge, join_plan, merge_kind, join)?;
        self.continue_joined_operand(builder, joined, after_join)
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn lower_carried_match_then_continue(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        scrutinee: CarriedBoundaryWord,
        cases: &[crate::RuntimeMatchCase],
        borrowed_lane: crate::BorrowedLaneAdmission,
        default: &RuntimeTrap,
        static_origin_at: SourceParent,
        env: &[LoweringEnvironmentBinding],
        arm_suffix: &[EliminatorFrame<'_>],
        after_join: JoinedSuffix<'_, '_>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let arm_suffix = (!arm_suffix.is_empty()).then_some(arm_suffix);
        let joined = self.lower_carried_match(
            builder,
            scrutinee,
            cases,
            borrowed_lane,
            default,
            static_origin_at,
            env,
            arm_suffix,
        )?;
        self.continue_joined_operand(builder, joined, Some(after_join))
    }

    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn lower_bounded_nat_match_with_plan_then_continue(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        nat: BoundedNatV1,
        structural: bool,
        cases: &[crate::RuntimeMatchCase],
        default: &RuntimeTrap,
        static_origin_at: SourceParent,
        env: &[LoweringEnvironmentBinding],
        after_join: JoinedSuffix<'_, '_>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let static_origin = static_origin_at.static_origin;
        let local_join = self.consumed_composed_join_plan_token(static_origin, &[])?;
        let joined = self.lower_bounded_nat_match_with_plan(
            builder,
            nat,
            structural,
            cases,
            default,
            static_origin_at,
            env,
            &local_join,
            None,
        )?;
        self.continue_joined_operand(builder, joined, Some(after_join))
    }

    pub(super) fn continue_joined_operand(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        joined: LoweringOperand,
        after_join: Option<JoinedSuffix<'_, '_>>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        match after_join {
            Some(suffix) if joined_value_continues(&joined) => self
                .lower_computational_match_value_composed(
                    builder,
                    suffix.answer(joined),
                    suffix.frames,
                ),
            _ => Ok(joined),
        }
    }

    /// The answer of an arm at an `AfterJoin` bind, on its way to the join.
    ///
    /// The bind takes the joined answer on the checked route, which sends a word
    /// of no case to the `Ret` case. So a direct answer proves here that its
    /// constructor is in one of the bind's cases, where both routes do the same.
    /// One that is in none takes the bind's default, as it would without the join.
    #[inline(never)]
    pub(super) fn stop_before_join(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        frame: &ComputationalEliminatorFrame<'_>,
        answer: RoutedAnswer,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        let checked = answer.route == SourceComputationalAnswerRoute::CheckedSelectedRecursor;
        let word = match &answer.value {
            LoweringOperand::Specialized(Lowered::Trap(_)) => return Ok(answer.value),
            LoweringOperand::Specialized(Lowered::Constructor { constructor, .. }) => {
                if frame
                    .cases
                    .iter()
                    .any(|case| case.constructor == *constructor)
                {
                    return Ok(answer.value);
                }
                if checked {
                    return Err(Self::refused_in_arm(
                        "hands over a checked constructor of no case",
                    ));
                }
                return Ok(LoweringOperand::Specialized(Lowered::Trap(
                    frame.default.clone(),
                )));
            }
            LoweringOperand::Carried(_) if checked => return Ok(answer.value),
            LoweringOperand::Carried(word) => *word,
            LoweringOperand::Specialized(_) | LoweringOperand::Residual(_) => {
                return Err(Self::refused_in_arm(
                    "hands over a value that is not a constructor",
                ));
            }
        };
        let tag = self.emit_carrier_tag(builder, word)?;
        let known = builder.create_block();
        for index in 0..frame.cases.len() {
            let identity = self
                .static_transition_plan
                .case_constructor_identity(frame.static_origin, index)?
                .tag_abi_word()?;
            let identity = Self::carrier_identity_immediate(builder, identity);
            let next = builder.create_block();
            let hit = builder.ins().icmp(
                cranelift_codegen::ir::condcodes::IntCC::Equal,
                tag,
                identity,
            );
            builder.ins().brif(hit, known, &[], next, &[]);
            builder.switch_to_block(next);
        }
        let missed = LoweringOperand::Specialized(Lowered::Trap(frame.default.clone()));
        if !self.seal_source_trap_branch(builder, &missed)? {
            return Err(Self::refused_in_arm("could not close its default"));
        }
        builder.switch_to_block(known);
        Ok(answer.value)
    }

    /// An arm met its `AfterJoin` bind where only stopping in front of it is
    /// right. Going on would run the bind twice, or not at all.
    pub(super) fn refused_in_arm(what: &'static str) -> CraneliftBackendError {
        backend_module(
            LoweringCause::PlannerInvariant,
            format!("an arm that joins before its bind {what}"),
        )
    }

    pub(super) fn consumed_composed_join_plan_token(
        &self,
        local_origin: StaticOriginId,
        suffix: &[EliminatorFrame<'_>],
    ) -> Result<JoinPlanToken, CraneliftBackendError> {
        let local = self.consumed_join_plan_token(local_origin)?;
        if !self
            .static_transition_plan
            .checked_ih_environment_transport_source_identities()
            .is_empty()
        {
            return self
                .static_transition_plan
                .process_composed_join_plan_token(local.origin);
        }
        let result_origin = frames_run_here(suffix).iter().rev().find_map(|frame| match frame {
            EliminatorFrame::Computational(frame) => Some(frame.static_origin),
            EliminatorFrame::Ordinary(frame) => Some(frame.static_origin),
            EliminatorFrame::Active(active) => frames_run_here(active.pending)
                .iter()
                .rev()
                .find_map(|pending| match pending {
                    EliminatorFrame::Computational(frame) => Some(frame.static_origin),
                    EliminatorFrame::Ordinary(frame) => Some(frame.static_origin),
                    EliminatorFrame::PendingLet(_)
                    | EliminatorFrame::InvocationReturn(_)
                    | EliminatorFrame::Active(_)
                    | EliminatorFrame::AfterJoin(_) => None,
                })
                .or_else(|| active.selected_scope.map(|scope| scope.frame.static_origin)),
            EliminatorFrame::PendingLet(_)
            | EliminatorFrame::InvocationReturn(_)
            | EliminatorFrame::AfterJoin(_) => None,
        });
        match result_origin {
            Some(result_origin) => self
                .static_transition_plan
                .composed_join_plan_token(local.origin, result_origin),
            None => Ok(local),
        }
    }
}

impl<'a> Lowering<'a> {
    /// Splits the suffix a runtime branch's arms would otherwise each lower.
    /// When the suffix may follow the join (below) and the planner gives this
    /// branch's own join the boundary-word lane, the arms lower to that join
    /// and the suffix is lowered once from the joined value, so which arm ran
    /// does not name the code after it. That lane carries each arm's value with its
    /// constructor, so the suffix head still selects by constructor. The
    /// scalar lane does not: it refuses a static constructor, and an ExitCode
    /// status does not record which constructor made it. A branch planned on
    /// the scalar lane keeps the per-arm form.
    ///
    /// The suffix may follow the join under an ordinary eliminator, and under
    /// a computational one at a bracket's acquire dispatch: there one arm
    /// returns the failure and the other settles the bracket, so both hand over
    /// a finished result. Other heads keep the per-arm form, because their
    /// continuation is specialized per producer alternative.
    ///
    /// A bracket whose body performs a step settles in the function that goes on
    /// from the step, and the call of that function is chosen by the head. So the
    /// arms then keep the head as an `AfterJoin` bind: they read it and stop in
    /// front of it, and it runs once, from the joined value.
    ///
    /// A forced join is lowered once before any head. An earlier attempt had
    /// its arms go on into a recursion over the branch's value, and one of them
    /// gave the recursion a constructor where it needs a closure
    /// (`refuse_constructor_in_recursive_field`), or the recursion met a run-time
    /// branch of its own with no planned join behind it (`refuse_missing_scalar_cut`).
    ///
    /// The lane is read from the same token the branch's own join consumes.
    /// A lookup error answers per-arm here and is raised by that consumption.
    #[allow(clippy::type_complexity)]
    pub(super) fn join_once_suffix<'s, 'f>(
        &self,
        origin: StaticOriginId,
        suffix: &'s [EliminatorFrame<'f>],
    ) -> Result<
        (
            std::borrow::Cow<'s, [EliminatorFrame<'f>]>,
            Option<JoinedSuffix<'s, 'f>>,
        ),
        CraneliftBackendError,
    > {
        use std::borrow::Cow;
        let Some(head) = suffix.first() else {
            return Ok((Cow::Borrowed(suffix), None));
        };
        let on_words = || {
            self.consumed_join_plan_token(origin).is_ok_and(|local| {
                self.static_transition_plan
                    .feeding_branch_has_word(origin, local.representation)
                    .unwrap_or(false)
            })
        };
        let is_forced = self.forced_carrier_joins.contains(&origin);
        let joins_before = match head {
            // An arm of an arm: it stops in front of the same bind.
            EliminatorFrame::AfterJoin(_) => return Ok((Cow::Borrowed(suffix), None)),
            EliminatorFrame::Computational(bind) => {
                let here = self.checked_placement_owner(self.emitting_function_owner)?;
                let settles_here = self
                    .bracket_view
                    .settles_acquire_dispatched_at(origin, here);
                if !settles_here && self.settles_further_in(origin, here)? && on_words() {
                    let mut arms = suffix.to_vec();
                    arms[0] = EliminatorFrame::AfterJoin(*bind);
                    let after_join = JoinedSuffix {
                        frames: suffix,
                        arms_stopped: true,
                    };
                    return Ok((Cow::Owned(arms), Some(after_join)));
                }
                joins_before_match(true, settles_here, is_forced)
            }
            EliminatorFrame::Ordinary(_) => joins_before_match(false, false, is_forced),
            EliminatorFrame::PendingLet(_)
            | EliminatorFrame::InvocationReturn(_)
            | EliminatorFrame::Active(_) => is_forced,
        };
        if joins_before && on_words() {
            return Ok((Cow::Borrowed(&[]), Some(JoinedSuffix::direct(suffix))));
        }
        let mut branches = self.arms_with_suffix.borrow_mut();
        if branches.last() != Some(&origin) {
            branches.push(origin);
        }
        drop(branches);
        Ok((Cow::Borrowed(suffix), None))
    }

    /// Whether `origin` dispatches the acquire of a region that settles in a
    /// function emitted from inside `here`, the one lowered now.
    fn settles_further_in(
        &self,
        origin: StaticOriginId,
        here: Option<super::ContinuationEmissionOwner>,
    ) -> Result<bool, CraneliftBackendError> {
        let Some(here) = here else { return Ok(false) };
        for placement in self
            .bracket_view
            .placements_of_acquire_dispatched_at(origin)
        {
            if placement != here
                && self
                    .static_transition_plan
                    .continuation_emission_chain_contains(placement, here)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The refusal of a recursion whose recursive field holds a constructor.
    /// It arises where a run-time branch chose the value and its arms went on
    /// into the recursion, each with its own constructor. The innermost such
    /// branch is recorded, so that the next attempt joins it first and the
    /// recursion runs over a carried word. With no branch left to join, the
    /// refusal stands.
    pub(super) fn refuse_constructor_in_recursive_field(&self) -> CraneliftBackendError {
        let refusal = unsupported(LoweringCause::Fragment,
            "ComputationalMatch",
            "recursive constructor field is not a closure",
        );
        if let (Some(refusals), Some(branch)) =
            (self.refused_scalar_join, self.innermost_open_branch())
        {
            refusals.borrow_mut().record(branch, refusal.clone());
        }
        refusal
    }

    /// The refusal of a run-time branch in a continuation that no planned join ends.
    /// It arises where the arms of an outer branch went on into a fold, and the fold
    /// meets a branch of its own. With the outer branch joined first, the fold runs
    /// over a carried word. That is a last resort: the build may still succeed
    /// without it, from a plan without foresight.
    pub(super) fn refuse_missing_scalar_cut(&self) -> CraneliftBackendError {
        if let (Some(refusals), Some(branch)) =
            (self.refused_scalar_join, self.innermost_open_branch())
        {
            refusals.borrow_mut().record_last_resort(branch);
        }
        unsupported(
            LoweringCause::PlannerInvariant,
            "NativeJoinPlanV1",
            "active checked continuation has no planned scalar cut before its outer suffix",
        )
    }

    /// The innermost run-time branch whose arms went on into what follows it, and
    /// which is not joined first yet.
    fn innermost_open_branch(&self) -> Option<StaticOriginId> {
        self.arms_with_suffix
            .borrow()
            .iter()
            .rev()
            .copied()
            .find(|origin| !self.forced_carrier_joins.contains(origin))
    }

    fn is_exit_code(&self, value: &Lowered) -> bool {
        matches!(value, Lowered::Constructor { constructor, .. }
            if *constructor == self.process_symbols.exit_success
                || *constructor == self.process_symbols.exit_failure)
    }
}

/// The frames of `suffix` that run before an `AfterJoin` bind.
fn frames_run_here<'s, 'f>(suffix: &'s [EliminatorFrame<'f>]) -> &'s [EliminatorFrame<'f>] {
    let is_after = |frame: &EliminatorFrame<'_>| matches!(frame, EliminatorFrame::AfterJoin(_));
    for (index, frame) in suffix.iter().enumerate() {
        match frame {
            EliminatorFrame::AfterJoin(_) => return &suffix[..index],
            // The cursor's own frames hold the bind: nothing behind it runs.
            EliminatorFrame::Active(active) if active.pending.iter().any(is_after) => {
                return &suffix[..=index];
            }
            _ => {}
        }
    }
    suffix
}

pub(super) fn joined_value_continues(joined: &LoweringOperand) -> bool {
    !matches!(
        joined,
        LoweringOperand::Specialized(Lowered::Trap(_) | Lowered::RecursiveBackedge)
    )
}

impl<'a> Lowering<'a> {
    /// The joins that the closing checks of this function ask for.
    fn closed_joins(&self) -> Result<&BTreeSet<StaticOriginId>, CraneliftBackendError> {
        self.function_local.closed_joins.as_ref().ok_or_else(|| {
            backend_module(
                LoweringCause::PlannerInvariant,
                "a function without joins of its own reached a closing check".to_string(),
            )
        })
    }

    /// Settle the joins that were left out behind a trap in an arm that no run reaches: those
    /// of the arm, or all of this function if its own body `unit_body` stands in such an arm.
    /// The arm is then another function's. What was emitted stays emitted.
    fn close_dead_arms(
        &mut self,
        unit_body: Option<StaticOriginId>,
    ) -> Result<(), CraneliftBackendError> {
        if self.function_local.dead_arms.is_empty() {
            return Ok(());
        }
        let whole = match unit_body {
            Some(body) => self.provably_dead_arm_body_for_relay(body)?.is_some(),
            None => false,
        };
        let mut joins = BTreeSet::new();
        if whole {
            joins.extend(self.closed_joins()?.iter().copied());
        } else {
            for arm in &self.function_local.dead_arms {
                let plan = &self.static_transition_plan;
                joins.extend(plan.source_join_origins_in_owner_subtree(*arm)?);
            }
        }
        let local = &mut self.function_local;
        let left_out = joins.difference(&local.consumed_join_origins).copied();
        local.dispositioned_join_origins.extend(left_out);
        Ok(())
    }

    /// Whether this function may not lower `body`, a closure's, in place: it has a join
    /// that the closing check of this function would refuse, or a reference to a
    /// declaration that this function has no target for. Both stand in the body's own unit.
    pub(super) fn belongs_to_its_unit(
        &self,
        body: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let local = &self.function_local;
        if !local.unit_calls.contains_key(&body) {
            return Ok(false);
        }
        let plan = &self.static_transition_plan;
        for origin in plan.source_origins_in_owner_subtree(body)? {
            let closed = local.closed_joins.as_ref();
            let foreign_join = closed.is_some_and(|own| !own.contains(&origin))
                && plan.join_plan_token_if_planned(origin)?.is_some();
            if foreign_join
                || (plan.is_declaration_reference(origin)?
                    && !local.declaration_calls.contains_key(&origin))
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

impl<'a> Lowering<'a> {
        /// Close AC-14 at the generated-function boundary.
        ///
        /// Duplicate consumption already rejects at [`Self::consume_join_plan`].
        /// This equality supplies the missing other direction: every join in the
        /// planner's closed owner partition must either be reached exactly once by
        /// emission or be structurally dispositioned under a statically unselected
        /// branch, and no join owned by another function may appear here.
        pub(super) fn validate_join_plan_consumption(
            &mut self,
            function: PredeclaredFunctionId,
            owner: ContinuationEmissionOwner,
            body_occurrence: StaticOriginId,
        ) -> Result<(), CraneliftBackendError> {
            self.close_statically_unselected_match_cases()?;
            self.close_dead_arms(Some(body_occurrence))?;
            let required = self.closed_joins()?.clone();
            let outcome = self.finalize_join_disposition(&required);
            #[cfg(not(any(test, feature = "checked-ih-realization-observation")))]
            let _ = function;
            #[cfg(any(test, feature = "checked-ih-realization-observation"))]
            if outcome.is_ok() {
                record_checked_ih_realization_observation(
                    CheckedIhRealizationObservation::EmissionJoinCloseout {
                        function: function.observation_ordinal(),
                        body_origin: body_occurrence.observation_ordinal(),
                        required: required
                            .iter()
                            .map(|origin| origin.observation_ordinal())
                            .collect(),
                        consumed: self
                            .function_local
                            .consumed_join_origins
                            .iter()
                            .map(|origin| origin.observation_ordinal())
                            .collect(),
                        dispositioned: self
                            .function_local
                            .dispositioned_join_origins
                            .iter()
                            .map(|origin| origin.observation_ordinal())
                            .collect(),
                    },
                );
            }
            outcome?;
            self.record_locally_unselected_calls(owner)
        }

        /// Keep the unit's detached-result filter and post-closeout tripwire.
        /// Suppressing a local edge is provisional until artifact closeout
        /// confirms the producer was not reached by another emitted body.
        /// `owner` is the emission owner the unit is defined under, from
        /// `abi_unit_emission_owner`, so a closure-argument unit records the
        /// calls it owns under `ClosureArgument(S)`.
        fn record_locally_unselected_calls(
            &mut self,
            owner: ContinuationEmissionOwner,
        ) -> Result<(), CraneliftBackendError> {
            let mut dead_all = BTreeSet::new();
            let mut dead_witnessed = BTreeSet::new();
            for (&root, seat) in &self.function_local.statically_unselected_roots {
                let subtree = self.static_transition_plan.source_origins_in_owner_subtree(root)?;
                if WITNESSED_UNSELECTED_SEATS.contains(seat) {
                    dead_witnessed.extend(subtree.iter().copied());
                }
                dead_all.extend(subtree);
            }
            for identity in self.static_transition_plan.ordinary_continuation_call_identities()? {
                let producer = identity.producer_construct_origin();
                if identity.emission_owner() != owner
                    || !dead_all.contains(&producer)
                    || self.continuation_candidate_is_consumed(&identity)
                    // Provisional, like the pending composed half inside
                    // `continuation_candidate_is_consumed`: a locally settled bracket
                    // transfer is verified against its finished K call by
                    // `verify_recorded_k_transfer_discharges`, or the function is refused
                    // before definition.
                    || self.function_local.pending_k_transfer_discharges.iter()
                        .any(|record| record.identity == identity)
                {
                    continue;
                }
                if self.function_local.lowered_construct_origins.contains(&producer) {
                    return Err(backend_module(
                        LoweringCause::PlannerInvariant,
                        "a continuation call whose producer Construct was lowered in its emission \
                         owner lies in a statically unselected subtree and has no disposition"
                            .to_string(),
                    ));
                }
                if !dead_witnessed.contains(&producer) {
                    return Err(backend_module(
                        LoweringCause::PlannerInvariant,
                        "a planned continuation call lies only under a statically unselected root whose \
                         seat has no witnessed producer; its disposition is unmeasured, so it is refused \
                         rather than settled".to_string(),
                    ));
                }
                self.function_local.statically_unselected_calls.insert(identity);
            }
            if let Some(ledger) = &mut self.continuation_candidates {
                ledger.branch_closeout.locally_unselected_calls.extend(
                    self.function_local.statically_unselected_calls.iter().cloned(),
                );
            }
            self.function_local.unselected_calls_settled = true;
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Close the planned joins lowered by this response-owner function's
        /// own copy of its effect and operation-argument subtrees.
        pub(super) fn validate_response_join_plan_consumption(
            &mut self,
        ) -> Result<(), CraneliftBackendError> {
            self.close_statically_unselected_match_cases()?;
            self.close_dead_arms(None)?;
            let required = self.closed_joins()?.clone();
            let outcome = self.finalize_join_disposition(&required);
            #[cfg(any(test, feature = "checked-ih-realization-observation"))]
            if outcome.is_ok() {
                if let Some(GraftedSpineFunctionScope::Response(id)) =
                    self.function_local.grafted_spine_scope
                {
                    record_checked_ih_realization_observation(
                        CheckedIhRealizationObservation::ResponseJoinCloseout {
                            owner: id.ordinal(),
                            required: required
                                .iter()
                                .map(|origin| origin.observation_ordinal())
                                .collect(),
                            consumed: self
                                .function_local
                                .consumed_join_origins
                                .iter()
                                .map(|origin| origin.observation_ordinal())
                                .collect(),
                            dispositioned: self
                                .function_local
                                .dispositioned_join_origins
                                .iter()
                                .map(|origin| origin.observation_ordinal())
                                .collect(),
                        },
                    );
                }
            }
            outcome
        }
}

impl<'a> Lowering<'a> {
        fn finalize_join_disposition(
            &mut self,
            required: &BTreeSet<StaticOriginId>,
        ) -> Result<(), CraneliftBackendError> {
            // `D2b` — OBSERVATION ONLY. Records the three sets at the instant the
            // guard reads them, so a control can assert the accounting rather than
            // infer it from a refusal message. It removes nothing, adds nothing and
            // changes no result.
            #[cfg(test)]
            LRC_D2B_JOIN_OBSERVATION.with(|cell| {
                cell.borrow_mut().push((
                    required.clone(),
                    self.function_local.consumed_join_origins.clone(),
                    self.function_local.dispositioned_join_origins.clone(),
                ));
            });
            #[cfg(test)]
            {
                let mutation = D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get);
                if matches!(
                    mutation,
                    JoinConsumptionMutation::OmitSourceMachineComputationalMatchSelection
                ) && self
                    .function_local
                    .consumed_join_origins
                    .is_disjoint(&self.function_local.dispositioned_join_origins)
                {
                    if let Some(origin) = self
                        .function_local
                        .consumed_join_origins
                        .iter()
                        .next()
                        .copied()
                    {
                        self.function_local
                            .dispositioned_join_origins
                            .insert(origin);
                    }
                }
            }

            let mut covered = self.function_local.consumed_join_origins.clone();
            covered.extend(
                self.function_local
                    .dispositioned_join_origins
                    .iter()
                    .copied(),
            );
            if let Some(origin) = covered.difference(&required).next() {
                return Err(backend_module(LoweringCause::PlannerInvariant, format!(
                    "source join {origin:?} was classified outside its owning function",
                )));
            }
            if let Some(origin) = required.difference(&covered).next() {
                return Err(backend_module(LoweringCause::PlannerInvariant, format!(
                    "function left planned source join {origin:?} neither emitted nor statically unselected",
                )));
            }
            if self.function_local.join_disposition_finalized {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "generated function finalized its source join disposition more than once"
                        .to_string(),
                ));
            }
            self.function_local.final_reachable_join_origins = required
                .difference(&self.function_local.dispositioned_join_origins)
                .copied()
                .collect();
            self.function_local.join_disposition_finalized = true;
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// Validate the materialized-but-dead half of the final join disposition
        /// against the completed function CFG.
        ///
        /// A consumed token with no recorded merge block is metadata-only
        /// materialization and has no CFG repair obligation. Every recorded block
        /// for an origin later classified dead must be unreachable from entry,
        /// have no live predecessor, and contribute no block parameter to a
        /// reachable instruction. The ordinary Cranelift verifier subsequently
        /// closes the remaining SSA dominance and use-def obligations.
        pub(super) fn validate_materialized_dead_join_cfg(
            &self,
            func: &Function,
        ) -> Result<(), CraneliftBackendError> {
            let required = self.closed_joins()?;
            if !self.function_local.join_disposition_finalized {
                return Err(backend_module(LoweringCause::FinishedCode,
                    "generated function checked materialized joins before final disposition"
                        .to_string(),
                ));
            }
            let mut final_covered = self.function_local.final_reachable_join_origins.clone();
            final_covered.extend(
                self.function_local
                    .dispositioned_join_origins
                    .iter()
                    .copied(),
            );
            if final_covered != *required
                || !self
                    .function_local
                    .final_reachable_join_origins
                    .is_disjoint(&self.function_local.dispositioned_join_origins)
            {
                return Err(backend_module(LoweringCause::FinishedCode,
                    "generated function has an incomplete or overlapping final join disposition"
                        .to_string(),
                ));
            }
            let cfg = ControlFlowGraph::with_function(func);
            let entry = func
                .layout
                .entry_block()
                .ok_or_else(|| backend_module(LoweringCause::FinishedCode, "generated function has no entry block".to_string()))?;
            let mut reachable = BTreeSet::from([entry]);
            let mut pending = vec![entry];
            while let Some(block) = pending.pop() {
                for successor in cfg.succ_iter(block) {
                    if reachable.insert(successor) {
                        pending.push(successor);
                    }
                }
            }

            let overlap = self
                .function_local
                .consumed_join_origins
                .intersection(&self.function_local.dispositioned_join_origins)
                .copied()
                .collect::<Vec<_>>();
            for origin in overlap {
                if !required.contains(&origin) {
                    return Err(backend_module(LoweringCause::FinishedCode, format!(
                        "materialized-but-dead source join {origin:?} escaped its owning function",
                    )));
                }
                let blocks = self
                    .function_local
                    .materialized_join_blocks
                    .get(&origin)
                    .into_iter()
                    .flat_map(|blocks| blocks.iter().copied())
                    .collect::<Vec<_>>();
                #[cfg(test)]
                let blocks = match D8_JOIN_CONSUMPTION_MUTATION.with(std::cell::Cell::get) {
                    JoinConsumptionMutation::AttachEntryToFirstMaterializedDead
                    | JoinConsumptionMutation::ForceMaterializedDeadOverlapWithEntry
                    | JoinConsumptionMutation::OmitSourceMachineComputationalMatchSelection => {
                        let mut blocks = blocks;
                        blocks.push(entry);
                        blocks
                    }
                    JoinConsumptionMutation::Exact
                    | JoinConsumptionMutation::SkipFirst
                    | JoinConsumptionMutation::DuplicateFirst
                    | JoinConsumptionMutation::IncludeStaticallyUnselected
                    | JoinConsumptionMutation::OmitFirstStaticallyUnselectedMatchCase
                    | JoinConsumptionMutation::MaterializeFirstUnselectedMatchJoin
                    | JoinConsumptionMutation::DispositionDynamicHostResultMerge => blocks,
                };
                for block in blocks {
                    if reachable.contains(&block) {
                        return Err(backend_module(LoweringCause::FinishedCode, format!(
                            "materialized-but-dead source join {origin:?} retained a reachable block",
                        )));
                    }
                    if cfg
                        .pred_iter(block)
                        .any(|predecessor| reachable.contains(&predecessor.block))
                    {
                        return Err(backend_module(LoweringCause::FinishedCode, format!(
                            "materialized-but-dead source join {origin:?} retained a live predecessor",
                        )));
                    }
                    let params = func.dfg.block_params(block);
                    for reachable_block in &reachable {
                        for inst in func.layout.block_insts(*reachable_block) {
                            if func
                                .dfg
                                .inst_args(inst)
                                .iter()
                                .any(|argument| params.contains(argument))
                            {
                                return Err(backend_module(LoweringCause::FinishedCode, format!(
                                    "materialized-but-dead source join {origin:?} retained a reachable use",
                                )));
                            }
                        }
                    }
                }
            }
            Ok(())
        }
}

impl<'a> Lowering<'a> {
        /// ⭐ **A JOIN — `§2h` calls branch/join forwarding phase-bearing, so the
        /// arm arrives as a [`LoweringOperand`] and the phase boundary is taken
        /// HERE, once, rather than at each of the callers.**
        ///
        /// ⚠ the tagged native scalar join merges `(tag, payload)` lanes of a native scalar. A carried
        /// boundary word has no such pair, so it fails closed via
        /// [`LoweringOperand::specialized_join_arm`] — ⛔ a *pending* boundary, not
        /// a final one; see that method for why the distinction is kept.
        pub(super) fn merge_scalar_branch(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            join_plan: &JoinPlanToken,
            lowered: LoweringOperand,
            construct: &'static str,
        ) -> Result<(NativeScalarPairV1, ScalarMergeKind), CraneliftBackendError> {
            if join_plan.representation != JoinResultRepresentation::NativeScalarPair {
                return Err(backend_module(LoweringCause::PlannerInvariant,
                    "carrier-result join reached a native-only scalar merge consumer".to_string(),
                ));
            }
            self.merge_scalar_operand(builder, lowered, None, Some(join_plan.origin), construct)
        }
}

impl<'a> Lowering<'a> {
        /// Consume one scalar-valued operand at a private typed CFG boundary.
        ///
        /// The surrounding source join may use `CarrierWord` storage. Once the
        /// consumer has established the scalar kind from a specialized arm, a
        /// carried sibling can be decoded back to that exact kind without changing
        /// constructor meaning. This is intentionally separate from
        /// [`Self::merge_scalar_branch`]: callers that own an ordinary source join
        /// must still obey its planned representation.
        pub(super) fn merge_scalar_operand(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            lowered: LoweringOperand,
            required_kind: Option<ScalarMergeKind>,
            join_origin: Option<StaticOriginId>,
            construct: &'static str,
        ) -> Result<(NativeScalarPairV1, ScalarMergeKind), CraneliftBackendError> {
            self.scalar_operand_refused = false;
            if let LoweringOperand::Carried(word) = lowered {
                let required_kind = required_kind.ok_or_else(|| {
                    backend_module(LoweringCause::PlannerInvariant,
                        "a carried scalar reached an untyped private merge consumer".to_string(),
                    )
                })?;
                if required_kind == ScalarMergeKind::StructuralNat {
                    // A carried Nat is lawfully either immediate or
                    // represented (a `Suc` of a carried field is always
                    // represented). The scalar pair admits only the immediate
                    // encoding, so this join must be a carrier-word join; the
                    // refusal feeds back through
                    // compile_with_scalar_join_feedback.
                    self.scalar_operand_refused = true;
                    return Err(unsupported(LoweringCause::Fragment,
                        construct,
                        "a carried structural Nat may be represented, so it cannot enter a scalar merge",
                    ));
                }
                let boundary_tag = builder
                    .ins()
                    .band_imm(word.word, crate::boundary_value::BOUNDARY_TAG_MASK as i64);
                let (expected_tag, native_tag) = match required_kind {
                    ScalarMergeKind::Int => (
                        BoundaryTag::ImmediateInt,
                        Self::carrier_small_marker(builder),
                    ),
                    ScalarMergeKind::Bool => (
                        BoundaryTag::ImmediateBool,
                        builder.ins().iconst(types::I64, 0),
                    ),
                    ScalarMergeKind::StructuralNat => {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            construct,
                            "carried StructuralNat past the scalar refusal",
                        ));
                    }
                    ScalarMergeKind::ExitCode => (
                        BoundaryTag::ImmediateExitStatus,
                        builder.ins().iconst(types::I64, 0),
                    ),
                    ScalarMergeKind::RecursiveBackedge => {
                        return Err(unsupported(LoweringCause::PlannerInvariant,
                            construct,
                            "a carried word cannot mint a recursive-backedge control marker",
                        ));
                    }
                };
                Self::require_i64(builder, boundary_tag, expected_tag as i64);
                let payload = self.emit_carrier_scalar(builder, word)?;
                return Ok((
                    NativeScalarPairV1 {
                        tag: native_tag,
                        payload,
                    },
                    required_kind,
                ));
            }
            let lowered = lowered.specialized_join_arm(construct)?;
            // An exit code becomes the process status only in the root unit. A
            // status cannot be read back as the constructor: `Failure 0` and
            // `Failure 1` have the same one. In every other unit the scalar lanes
            // refuse the code, and the join is planned again as a carrier word.
            // The root of a checked program is one call of its entry and holds no
            // join; only hand-built bodies have one there. Terminal result
            // origins are selected for the root unit alone.
            let in_root_unit = !self.function_local.terminal_result_origins.is_empty();
            if required_kind == Some(ScalarMergeKind::ExitCode) {
                let lowered = self.unwrap_terminal_ret(lowered);
                let zero_tag = builder.ins().iconst(types::I64, 0);
                return match lowered {
                    Lowered::RecursiveBackedge => Ok((
                        NativeScalarPairV1 {
                            tag: zero_tag,
                            payload: builder.ins().iconst(types::I64, 0),
                        },
                        ScalarMergeKind::RecursiveBackedge,
                    )),
                    Lowered::ProcessExitStatus { value } => Ok((
                        NativeScalarPairV1 {
                            tag: zero_tag,
                            payload: value,
                        },
                        ScalarMergeKind::ExitCode,
                    )),
                    _ if !self.process_object => Err(unsupported(LoweringCause::Fragment,
                        construct,
                        "checked ExitCode join is unavailable outside process-object lowering",
                    )),
                    lowered @ Lowered::Constructor { .. }
                        if in_root_unit && self.is_exit_code(&lowered) => Ok((
                        NativeScalarPairV1 {
                            tag: zero_tag,
                            payload: self.emit_process_exit_status(builder, lowered)?,
                        },
                        ScalarMergeKind::ExitCode,
                    )),
                    lowered if self.is_exit_code(&lowered) => {
                        self.scalar_operand_refused = true;
                        Err(unsupported(LoweringCause::Fragment,
                            construct,
                            "an exit code reached a scalar join outside the root unit",
                        ))
                    }
                    // The encoder would answer a malformed status for anything
                    // else, and the program would build and always fail here.
                    _ => {
                        self.scalar_operand_refused = true;
                        Err(unsupported(LoweringCause::Fragment,
                            construct,
                            "a value that is no exit code reached a join planned for the exit status",
                        ))
                    }
                };
            }
            // A Ret arm is unwrapped only at a result-position join, and only
            // when its payload is the process exit. The unit's root status is
            // not the property: a nonroot declaration can answer the process
            // exit through a tail call. Any other Ret refuses here, and the
            // scalar refusal feeds back to a carrier-word join.
            let ret_carries_exit = match &lowered {
                Lowered::Constructor { constructor, args, .. }
                    if constructor == &self.process_symbols.itree_ret && args.len() == 1 =>
                {
                    match &args[0] {
                        ConstructorField::Specialized(Lowered::ProcessExitStatus { .. }) => true,
                        ConstructorField::Specialized(Lowered::Constructor {
                            constructor: inner, ..
                        }) => {
                            *inner == self.process_symbols.exit_success
                                || *inner == self.process_symbols.exit_failure
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            let exit_terminal_join = self.has_checked_root_exit_representation()
                && ret_carries_exit
                && join_origin.is_some_and(|origin| {
                    self.function_local.terminal_result_origins.contains(&origin)
                });
            let checked_root_exit_representation = self.has_checked_root_exit_representation();
            let lowered = if exit_terminal_join {
                self.unwrap_terminal_ret(lowered)
            } else {
                lowered
            };
            let zero_tag = builder.ins().iconst(types::I64, 0);
            #[cfg(any(test, feature = "dasm-c2-observation"))]
            let observation = if DASM_C2_SCALAR_MERGE_OBSERVATION_ENABLED.get() {
                let observed_operand_kind = lowered_value_kind(&lowered);
                let observed_constructor = match &lowered {
                    Lowered::Constructor { constructor, .. } => Some(constructor.clone()),
                    _ => None,
                };
                Some((observed_operand_kind, observed_constructor))
            } else {
                None
            };
            let result = match lowered {
                Lowered::RecursiveBackedge => Ok((
                    NativeScalarPairV1 {
                        tag: zero_tag,
                        payload: builder.ins().iconst(types::I64, 0),
                    },
                    ScalarMergeKind::RecursiveBackedge,
                )),
                Lowered::Int { value, known } => Ok((
                    NativeScalarPairV1 {
                        tag: self.native_int_tag(builder, value, known)?,
                        payload: value,
                    },
                    ScalarMergeKind::Int,
                )),
                Lowered::Bool { value, .. } => Ok((
                    NativeScalarPairV1 {
                        tag: zero_tag,
                        payload: value,
                    },
                    ScalarMergeKind::Bool,
                )),
                Lowered::StructuralNat(nat) => Ok((
                    NativeScalarPairV1 {
                        tag: zero_tag,
                        payload: nat.value,
                    },
                    ScalarMergeKind::StructuralNat,
                )),
                Lowered::Constructor {
                    constructor, args, ..
                } if args.is_empty()
                    && (constructor == self.process_symbols.bool_true
                        || constructor == self.process_symbols.bool_false) =>
                {
                    Ok((
                        NativeScalarPairV1 {
                            tag: zero_tag,
                            payload: builder.ins().iconst(
                                types::I64,
                                i64::from(constructor == self.process_symbols.bool_true),
                            ),
                        },
                        ScalarMergeKind::Bool,
                    ))
                }
                Lowered::ProcessExitStatus { value } => Ok((
                    NativeScalarPairV1 {
                        tag: zero_tag,
                        payload: value,
                    },
                    ScalarMergeKind::ExitCode,
                )),
                lowered
                    if checked_root_exit_representation
                        && in_root_unit
                        && self.is_exit_code(&lowered) =>
                {
                    Ok((
                        NativeScalarPairV1 {
                            tag: zero_tag,
                            payload: self.emit_process_exit_status(builder, lowered)?,
                        },
                        ScalarMergeKind::ExitCode,
                    ))
                },
                _ => {
                    self.scalar_operand_refused = true;
                    Err(unsupported(LoweringCause::Fragment,
                        construct,
                        "dynamic arms must produce scalar Int or Bool values",
                    ))
                },
            };
            #[cfg(any(test, feature = "dasm-c2-observation"))]
            if let Some((observed_operand_kind, observed_constructor)) = observation {
                dasm_c2_record_scalar_merge(DasmC2ScalarMergeObservation {
                    construct,
                    operand_kind: observed_operand_kind,
                    constructor: observed_constructor,
                    admitted: result.is_ok(),
                });
            }
            result
        }
}

impl<'a> Lowering<'a> {
        fn record_scalar_merge_kind(
            construct: &'static str,
            expected: &mut Option<ScalarMergeKind>,
            kind: ScalarMergeKind,
        ) -> Result<(), CraneliftBackendError> {
            if kind == ScalarMergeKind::RecursiveBackedge {
                return Ok(());
            }
            match expected {
                Some(expected) if *expected != kind => Err(unsupported(LoweringCause::Fragment,
                    construct,
                    "dynamic native arms disagree on scalar result kind",
                )),
                Some(_) => Ok(()),
                None => {
                    *expected = Some(kind);
                    Ok(())
                }
            }
        }
}

impl LoweringOperand {
        /// ⭐ **A BRANCH/JOIN ARM's typed phase boundary — deliberately a distinct
        /// method from [`Self::specialized_at`], because it records a distinct
        /// fact.**
        ///
        /// `§2h` names *"branch/join forwarding"* phase-bearing, so a join is ⛔
        /// **not** a specialized-only leaf: the reason a `Carried` fails closed here
        /// is not *"this surface reads a template"* but *"this join merges native
        /// scalar lanes and `C1` has not built a carried lane for it."* ⇒ Every call
        /// of this method is an **inventory entry** for the join work, and
        /// `grep`ping the name is how that inventory is read back.
        ///
        /// ⚠ Collapsing the two into one helper would be the cheaper diff and the
        /// worse artifact: it would erase, at exactly the sites that need it, the
        /// difference between a boundary that is *final* and one that is *pending*.
        fn specialized_join_arm(self, join: &'static str) -> Result<Lowered, CraneliftBackendError> {
            match self {
                LoweringOperand::Specialized(lowered) => Ok(lowered),
                LoweringOperand::Carried(_) => Err(unsupported(LoweringCause::PlannerInvariant,
                    "BoundaryCarrier",
                    format!(
                        "{join} merges native scalar lanes and has no carried lane; a boundary word \
                         cannot cross it until that join carries the phase"
                    ),
                )),
                LoweringOperand::Residual(_) => Err(
                    CraneliftBackendError::ResidualRepresentationRequired {
                        site: "a native scalar join",
                    },
                ),
            }
        }
}

impl<'a> Lowering<'a> {
        /// ⭐ Takes the **operand**, not a template, and needs no phase boundary:
        /// *"is this branch a trap?"* has a total answer in both phases. A carried
        /// boundary word is never a trap — `Lowered::Trap` is a compile-time
        /// refusal, and the producer refuses to transfer one — so the `Carried`
        /// case answers `false` and the branch is left unsealed, which is the same
        /// answer any non-trap specialized value gets.
        pub(super) fn seal_source_trap_branch(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            lowered: &LoweringOperand,
        ) -> Result<bool, CraneliftBackendError> {
            let trap = match lowered {
                LoweringOperand::Specialized(Lowered::Trap(trap)) => trap,
                LoweringOperand::Residual(_) => return Ok(false),
                LoweringOperand::Specialized(_) | LoweringOperand::Carried(_) => return Ok(false),
            };
            let status = self.emit_current_trap(builder, trap)?;
            builder.ins().return_(&[status]);
            self.record_checked_frame_terminal(builder, FrameTerminalKind::Abort)?;
            Ok(true)
        }
}

impl<'a> Lowering<'a> {
        pub(super) fn emit_current_trap(
            &mut self,
            builder: &mut FunctionBuilder<'_>,
            trap: &RuntimeTrap,
        ) -> Result<cranelift_codegen::ir::Value, CraneliftBackendError> {
            let identity = self.static_transition_plan.trap_identity(trap)?;
            match self.function_local.trap_exit {
                Some(TrapExitAuthority::UnitFrame { slots, trap_offset }) => {
                    #[cfg(test)]
                    let identity_word =
                        match TRAP_IDENTITY_MUTATION.with(std::cell::Cell::get) {
                            TrapIdentityMutation::Exact => identity.abi_word(),
                            TrapIdentityMutation::Zero => 0,
                            TrapIdentityMutation::Substitute => identity
                                .abi_word()
                                .checked_add(1)
                                .expect("planner trap identity fits below i64::MAX"),
                        };
                    #[cfg(not(test))]
                    let identity_word = identity.abi_word();
                    #[cfg(test)]
                    px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::PlannedTrapEmitted {
                        trap: trap.clone(),
                        seat: PlannedTrapSeat::UnitTrapWord,
                        planned_identity: identity.abi_word(),
                        emitted_word: identity_word,
                    });
                    let word = builder.ins().iconst(types::I64, identity_word);
                    builder
                        .ins()
                        .store(MemFlags::trusted(), word, slots, trap_offset);
                    Ok(builder.ins().iconst(types::I64, 0))
                }
                Some(TrapExitAuthority::Root {
                    process_sentinel,
                    source_authorized: true,
                }) => {
                    if process_sentinel {
                        #[cfg(test)]
                        px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::PlannedTrapEmitted {
                            trap: trap.clone(),
                            seat: PlannedTrapSeat::RootProcessSentinel,
                            planned_identity: identity.abi_word(),
                            emitted_word: -4,
                        });
                        Ok(builder.ins().iconst(types::I64, -4))
                    } else {
                        let token = (identity.abi_word()
                            << crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT)
                            | crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG;
                        #[cfg(test)]
                        px8tr_record_trap_provenance(Px8trTrapProvenanceEvent::PlannedTrapEmitted {
                            trap: trap.clone(),
                            seat: PlannedTrapSeat::RootTrapToken,
                            planned_identity: identity.abi_word(),
                            emitted_word: token,
                        });
                        let word = builder.ins().iconst(types::I64, identity.abi_word());
                        let shifted = builder.ins().ishl_imm(
                            word,
                            crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT,
                        );
                        Ok(builder.ins().bor_imm(
                            shifted,
                            crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG,
                        ))
                    }
                }
                None => Err(backend_module(LoweringCause::PlannerInvariant,
                    "trap branch has no generated-unit TrapWord lane".to_string(),
                )),
                Some(TrapExitAuthority::Root {
                    source_authorized: false,
                    ..
                }) => Err(backend_module(LoweringCause::PlannerInvariant,
                    "generated function has no source-trap authority".to_string(),
                )),
            }
        }
}

impl FunctionLocalRefs {
    pub(super) fn bind_unit_trap_frame(
        &mut self,
        slots: cranelift_codegen::ir::Value,
        trap_offset: i32,
    ) -> Result<(), CraneliftBackendError> {
        if self.trap_exit.is_some() {
            return Err(backend_module(LoweringCause::PlannerInvariant,
                "unit trap frame was bound to a function without unit authority".to_string(),
            ));
        }
        self.trap_exit = Some(TrapExitAuthority::UnitFrame { slots, trap_offset });
        Ok(())
    }

    pub(super) fn bind_pending_vis_frame(
        &mut self,
        protocol: Option<&PendingVisRecordProtocol>,
        owner: PendingVisFrameOwner,
        slots: cranelift_codegen::ir::Value,
        base_bytes: u32,
    ) -> Result<(), CraneliftBackendError> {
        if let Some(region) = protocol.map(|protocol| protocol.frame_region(owner, base_bytes))
            .transpose()?.flatten() {
            if self.pending_vis_frame.is_some() {
                return Err(backend_module(LoweringCause::PlannerInvariant, "pending-Vis activation frame was bound twice".to_string()));
            }
            self.pending_vis_frame = Some(PendingVisFrame { slots, region });
        }
        Ok(())
    }
}

