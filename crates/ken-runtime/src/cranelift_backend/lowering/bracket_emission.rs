//! One checked in-place settlement sequence shared by both Construct arms.
//! `perform_response_at_source` supplies the existing host effect; the ledger
//! binds it to the authenticated S and exit ports. The settlement returns the
//! lexical K for its caller to lower: the expression arm lowers it directly,
//! and the producer arm hands it to the producer trampoline, so K is never
//! lowered under the producer stack or nested inside the settlement's frames.

use cranelift_frontend::FunctionBuilder;

use super::super::planning::StaticOriginId;
use super::core::ContinuationDirectEmissionSeat;
use super::{
    AggregateOccurrenceId, BracketSettlement, BracketSettlementMode, ClosureArgumentSpecializationId,
    Lowering, LoweringEnvironmentBinding, LoweringOperand,
};
use crate::cranelift_backend::surface::{backend_module, CraneliftBackendError, LoweringCause};
use crate::RuntimeExpr;

impl Lowering<'_> {
    /// A root Deferred settlement returns an ordinary Vis to the driver. A
    /// pending-Vis frame cannot forward it: the only lawful return in this
    /// position is an issued T1 exit, which is consumed in place instead.
    pub(super) fn require_deferred_settlement_driver(
        &self,
    ) -> Result<(), CraneliftBackendError> {
        if self.function_local.pending_vis_frame.is_some() {
            return Err(backend_module(
                LoweringCause::Fragment,
                "a root Deferred bracket settlement would return a Vis without a pending-Vis member or bracket exit".to_string(),
            ));
        }
        Ok(())
    }

    /// Main's root-Deferred pending-Vis refusal, applied on the local route.
    /// A root Deferred bracket that settles locally through its verified K
    /// sits in the same refusal domain as the driver return: no local
    /// transfer is established inside a pending-Vis frame.
    pub(super) fn require_root_deferred_local_settlement(
        &self,
        region: &BracketSettlement,
    ) -> Result<(), CraneliftBackendError> {
        if matches!(region.mode(), BracketSettlementMode::Deferred)
            && !region.is_nested()
            && self.function_local.pending_vis_frame.is_some()
            && !Self::unowned_root_deferred_settles_locally(region)
        {
            return Err(backend_module(
                LoweringCause::Fragment,
                "a root Deferred bracket settlement cannot settle locally inside a pending-Vis frame".to_string(),
            ));
        }
        Ok(())
    }

    /// A root Deferred region that no response owner returns settles at its
    /// source like a nested one: nothing outside the region waits on its
    /// settlement, so a surrounding pending-Vis frame cannot be bypassed. The
    /// frame is there for another effect: a loop's function has one when it is
    /// called after steps whose effects an owner performs. The predicate keys
    /// on the empty owner set, not on where K is placed or how it is entered;
    /// a pending-Vis owner that returns the region keeps the refusal above.
    fn unowned_root_deferred_settles_locally(region: &BracketSettlement) -> bool {
        region.mode() == BracketSettlementMode::Deferred
            && !region.is_nested()
            && region.response_owners().is_empty()
    }

    pub(super) fn settle_bracket_at_source(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        region: &BracketSettlement,
        lowered_args: &[LoweringOperand],
    ) -> Result<
        (StaticOriginId, super::core::ResponseKEntry, Vec<LoweringEnvironmentBinding>),
        CraneliftBackendError,
    > {
        let row = region.row().cloned().ok_or_else(|| {
            Self::bracket_error("an InPlace bracket settlement has no validated response row")
        })?;
        let local_settlement = region.mode() == BracketSettlementMode::InPlace
            || (region.mode() == BracketSettlementMode::Deferred && region.is_nested())
            || Self::unowned_root_deferred_settles_locally(region)
            || region.k_transfer_pair().is_some();
        if !local_settlement || row.vis_origin() != region.settlement() || lowered_args.len() != 2 {
            return Err(Self::bracket_error(
                "a bracket settlement has no exact binary Construct and row",
            ));
        }
        if self
            .static_transition_plan
            .response_disposition_at_operation_root(region.settlement())
            .is_some()
        {
            return Err(Self::bracket_error(
                "a marked S acquired an ordinary operation-root disposition",
            ));
        }
        // The effect-only authority bind is proved for this checked shape,
        // not for a future effect that could lower an owner-sensitive input.
        let effect = self
            .retained_body_occurrence(row.effect_origin())?
            .expr
            .clone();
        let swept = matches!(&effect, RuntimeExpr::Effect { operation, capability: None, args, .. }
            if *operation == ken_host::HostOpV1::ResourceRelease
                && args.iter().all(|arg| matches!(arg, RuntimeExpr::Var(_))));
        if row.operation() != ken_host::HostOpV1::ResourceRelease || !swept {
            return Err(Self::bracket_error(
                "an InPlace S host effect is outside the R8-swept ResourceRelease shape",
            ));
        }
        self.bracket_ledger.consume_settlement(
            region.id(),
            region.mode(),
            region.body_exit(),
            region.settlement(),
        )?;
        let placement = self.checked_placement_owner(self.emitting_function_owner)?
            .ok_or_else(|| Self::bracket_error(
                "a marked S effect claim has no emitting Function owner"))?;
        if region.k_placement() != Some(placement) {
            return Err(Self::bracket_error(
                "a marked S effect claim is outside its K call's emission placement"));
        }
        if self
            .bracket_effect_claim
            .replace((region.id(), row.effect_origin(), placement))
            .is_some()
        {
            return Err(Self::bracket_error(
                "an InPlace S effect claim is already open",
            ));
        }
        let settled = self.perform_response_at_source(
            builder,
            region.settlement(),
            lowered_args,
            row.operation_root_origin(),
            row.effect_origin(),
            row.operation(),
            None,
            Some((row.base_owner(), row.effect_source_owner())),
        );
        let unclaimed = self.bracket_effect_claim.take().is_some();
        let (body, entry, k_env) = settled?;
        if unclaimed {
            return Err(Self::bracket_error(
                "an InPlace S effect claim was not consumed by its effect",
            ));
        }
        // A worker-entered K is returned with its entry; the caller enters W
        // through its declared target (Architect evt_451eaeftmzhkr, B).
        let settled = (body, entry, k_env);
        self.bracket_ledger
            .consume_outcome_merge(region.id(), region.outcome_merge())?;
        self.bracket_ledger
            .consume_resume(region.id(), region.resume())?;
        Ok(settled)
    }

    /// Enter a worker-entered bracket K through W's declared target with K's
    /// parameter, then W's captures, as the unit-less P1 drive arm does.
    pub(super) fn enter_bracket_k_worker(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        region: &BracketSettlement,
        worker: ClosureArgumentSpecializationId,
        boundary_environment: Option<AggregateOccurrenceId>,
        body: StaticOriginId,
        k_env: Vec<LoweringEnvironmentBinding>,
    ) -> Result<LoweringOperand, CraneliftBackendError> {
        if region.k_transfer_claims().is_some() {
            return Err(Self::bracket_error("a worker-entered bracket K also names a context transfer"));
        }
        let k_inputs = k_env.into_iter().map(|binding| match binding {
            LoweringEnvironmentBinding::Value(value) => Ok(value),
            LoweringEnvironmentBinding::StaticWorker(_) => Err(Self::bracket_error(
                "a worker-entered bracket K environment contains a non-value binding")),
        }).collect::<Result<Vec<_>, _>>()?;
        self.invoke_specialized_closure(builder, boundary_environment, Some(worker), body, &k_inputs)
    }

    pub(super) fn transfer_bracket_k(
        &mut self,
        builder: &mut FunctionBuilder<'_>,
        region: &BracketSettlement,
        body: StaticOriginId,
        k_env: &[LoweringEnvironmentBinding],
        settlement_env: &[LoweringEnvironmentBinding],
    ) -> Result<Option<LoweringOperand>, CraneliftBackendError> {
        let Some(claims) = region.k_transfer_claims() else { return Ok(None) };
        if !region.row().is_some_and(|row| row.k_body_origin() == body) {
            return Err(Self::bracket_error("a bracket transfer does not name its exact K body"));
        }
        let inputs = k_env.iter().map(|binding| match binding {
            LoweringEnvironmentBinding::Value(value) => Ok(value.clone()),
            LoweringEnvironmentBinding::StaticWorker(_) => Err(Self::bracket_error(
                "a bracket K transfer contains a non-value binding")),
        }).collect::<Result<Vec<_>, _>>()?;
        let pair = region.k_transfer_pair().ok_or_else(||
            Self::bracket_error("a bracket K transfer has no checked causal identity"))?;
        self.call_declared_context_at_seat(
            builder, pair, body, &inputs,
            ContinuationDirectEmissionSeat {
                producer_result_origin: pair.0.producer_result_origin(),
                emission_origin: region.settlement(),
            },
            region.k_placement(), claims, settlement_env,
        ).map(Some)
    }

    /// Reconcile the finished call stream with S's checked transfer pairs.
    /// Until this gate succeeds, the pending records can only suppress a
    /// detached residual locally; they cannot authorize a published function.
    pub(super) fn verify_recorded_k_transfer_discharges(
        &mut self,
        func: &cranelift_codegen::ir::Function,
        bundle: &super::units::UnitBundle,
        emission_owner: super::ContinuationEmissionOwner,
    ) -> Result<(), CraneliftBackendError> {
        use cranelift_codegen::ir::{ExternalName, InstructionData};
        use std::collections::{BTreeMap, BTreeSet};

        // The regions this Function's emission instance lowers (step 7).
        let pairs: Vec<_> = self.bracket_view.regions_at(Some(emission_owner))
            .filter_map(BracketSettlement::k_transfer_pair).collect();
        let pending = std::mem::take(&mut self.function_local.pending_k_transfer_discharges);
        let carried = std::mem::take(&mut self.function_local.carried_invocation_emissions);
        if pairs.is_empty() && pending.is_empty() && carried.is_empty() {
            return Ok(());
        }
        let targets = pairs.iter().map(|(_, context)| {
            bundle.context(*context).ok_or_else(||
                Self::bracket_error("a checked bracket K context was not declared"))
        }).collect::<Result<BTreeSet<_>, _>>()?;
        let mut carried_insts = BTreeSet::new();
        for (record, inst) in &carried {
            if self.static_transition_plan.carried_invocation_context_in(
                Some(emission_owner), record.continuation_origin, record.recursive_position, record.body_origin,
            )? != Some(record.context) {
                return Err(Self::bracket_error("a carried-invocation context call does not resolve to its planner binding"));
            }
            let callee = bundle.context(record.context).ok_or_else(||
                Self::bracket_error("a carried-invocation context was not declared"))?;
            if func.layout.inst_block(*inst).is_none()
                || Self::decode_direct_callee(func, *inst)? != callee
            {
                return Err(Self::bracket_error("a carried-invocation record does not name its finished context call"));
            }
            carried_insts.insert(*inst);
        }
        let mut calls = BTreeMap::new();
        for block in func.layout.blocks() {
            for inst in func.layout.block_insts(block) {
                let InstructionData::Call { func_ref, .. } = func.dfg.insts[inst] else { continue };
                let ExternalName::User(name) = func.dfg.ext_funcs[func_ref].name else { continue };
                // Imported helpers can be in another namespace. Only module
                // function names can name a generated context.
                if func.params.user_named_funcs()[name].namespace != 0 {
                    continue;
                }
                let callee = Self::decode_direct_callee(func, inst)?;
                if targets.contains(&callee) && !carried_insts.contains(&inst) {
                    calls.insert(inst, callee);
                }
            }
        }
        let mut verified = BTreeMap::new();
        for record in pending {
            if carried_insts.contains(&record.inst) {
                return Err(Self::bracket_error("a bracket K context call is claimed by two relations"));
            }
            if pairs.iter().filter(|(identity, context)|
                *identity == &record.identity && *context == record.context).count() != 1
            {
                return Err(Self::bracket_error("a recorded bracket K discharge has no unique planner transfer pair"));
            }
            let callee = bundle.context(record.context).ok_or_else(||
                Self::bracket_error("a recorded bracket K context was not declared"))?;
            if calls.remove(&record.inst) != Some(callee) {
                return Err(Self::bracket_error("a recorded bracket K discharge does not name its finished context call"));
            }
            if emission_owner != record.identity.emission_owner() {
                return Err(Self::bracket_error("a recorded bracket K discharge belongs to another emitter"));
            }
            verified.insert(record.inst, record.identity);
        }
        if !calls.is_empty() {
            return Err(Self::bracket_error("a finished bracket K context call has no recorded discharge"));
        }
        for (inst, identity) in &verified {
            self.record_checked_call_token_inst(
                func, super::frame_validation::FrameEventKind::Activation, identity, *inst,
            )?;
            self.record_checked_call_token_inst(
                func, super::frame_validation::FrameEventKind::Receipt, identity, *inst,
            )?;
            if let Some(ledger) = self.continuation_candidates.as_mut() {
                ledger.settle(identity, super::units::CandidateDisposition::ContextTransfer)?;
            }
        }
        self.function_local.k_transfer_discharges = verified;
        Ok(())
    }

    pub(super) fn bracket_error(message: &str) -> CraneliftBackendError {
        backend_module(LoweringCause::PlannerInvariant, message.to_string())
    }
}
