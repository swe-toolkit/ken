//! Emission facts that cannot ride along when a carried body is outlined.
//!
//! The new unit receives none of these facts. This is a projection of the
//! installed plan, not permission to copy a fact or re-run its issuer.

#[cfg(feature = "checked-ih-realization-observation")]
pub(super) mod observe;
#[cfg(feature = "checked-ih-realization-observation")]
pub use observe::{
    CarriedBracketOwnerObservation, CarriedOwnerFactObservation, CarriedOwnerObservation,
    with_carried_bracket_owner_observations, with_carried_owner_observations,
};

use super::aggregates::{AggregateOccurrenceProducer, SynthesizedAggregateRole};
use super::selected_pending_calls::PendingCallAdmission;
use super::*;

/// Declaration order is the tie-break within one source origin.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum OwnerKeyedFamily {
    NonPredeclaredEmission,
    BoundaryClosureEnvironment,
    BracketSettlement,
    DetachedResultEdge,
    DeferredResponse,
    ClosureArgumentWorker,
    ClosureArgumentTarget,
    ContinuationCall,
    ContinuationPlacement,
    RequiredConsumer,
    ImmediateBridge,
    Response,
    HandlerResumption,
    PendingCall,
    PendingVis,
    Relay,
    Fusion,
    SynthesizedAggregate,
    RecursiveCarrier,
    CheckedIhTransport,
    CheckedIhGeneratedEntry,
    CheckedIhPostCall,
    PerEmitterMaterialization,
}

impl StaticTransitionPlan<'_> {
    pub(super) fn owner_keyed_facts_at(
        &self,
        origin: StaticOriginId,
    ) -> Result<
        impl Iterator<Item = (OwnerKeyedFamily, ContinuationEmissionOwner)>,
        CraneliftBackendError,
    > {
        use ContinuationEmissionOwner::{Fusion, Predeclared, Specialization};
        use OwnerKeyedFamily as F;
        // Deliberately exhaustive. A new field must be classified at this
        // boundary before it can hide an emission dependency from outlining.
        let StaticTransitionPlan {
            abi: _,
            closure_arguments: _,
            selected_pending_calls,
            k_call_placements,
            handler_resumptions,
            required_consumer_projections,
            immediate_bridge_realizations,
            continuation_contexts: _,
            bracket_rows,
            static_response_continuations,
            static_response_deferred,
            pending_vis_settlements,
            relay_drive_pairs,
            relay_routes,
            fusion_owned_bodies,
            fusion_composed_calls,
            fusion_outer_realizations,
            aggregate_ownership,
            recursive_residual_dispositions,
            recursive_carrier_boxed_stores,
            producer_alternative_sets,
            recursive_carrier_slots,
            checked_ih_environment_transports,
            per_emitter_materializations,
            unclassified_materializations,
            // Base source/ABI authority, drafts, or consumed only through
            // the checked projections above (not a second placement source).
            process_symbols: _,
            ineligible_carried_recursors: _,
            entries: _,
            planned_entry_bodies: _,
            nodes: _,
            edges: _,
            stores: _,
            store_depths: _,
            evidence: _,
            planned_helpers: _,
            semantic_sources: _,
            semantic_material: _,
            semantic: _,
            root_entry: _,
            root_ingress: _,
            root_occurrence: _,
            declaration_occurrences: _,
            declaration_entries: _,
            declaration_call_targets: _,
            trap_catalog: _,
            source_occurrences: _,
            join_results: _,
            case_emissions: _,
            occurrence_authorities: _,
            continuation_specializations: _,
            continuation_specialization_calls: _,
            bracket_settlements: _,
            static_response_plan_installed: _,
            static_response_infeasible: _,
            static_response_phase_a: _,
            static_continuation_fusions: _,
            fusion_bodies_installed: _,
            pre_schema_transport_sources: _,
            pre_schema_relay_promotions: _,
            preselected_response_callers: _,
            checked_ih_continuation_inheritances: _,
            checked_ih_generated_entry_confluences: _,
            checked_ih_generated_entry_accesses: _,
            checked_ih_transport_application_inputs: _,
            host_effect_seats: _,
            checked_ih_post_call_consumers,
        } = self;
        let mut facts = BTreeSet::new();
        let mut add = |seat, family, owner| {
            if seat == origin {
                facts.insert((family, owner));
            }
        };

        // Only non-Predeclared containment is itself an emission fact. Raw
        // source membership is the authority for the hoist's source walk.
        let emission_owners = emission_owners_containing(self, origin)?;
        for &owner in &emission_owners {
            if !matches!(owner, Predeclared(_)) {
                add(origin, F::NonPredeclaredEmission, owner);
            }
        }
        for context in self.continuation_contexts()? {
            if occurrence_subtree_contains(self, context.worker_body_origin(), origin)? {
                add(
                    origin,
                    F::NonPredeclaredEmission,
                    Specialization(context.enclosing_specialization()),
                );
            }
        }
        for (&body, region) in fusion_owned_bodies {
            if occurrence_subtree_contains(self, body, origin)? {
                add(origin, F::NonPredeclaredEmission, Fusion(region.fusion()));
            }
        }

        for row in bracket_rows.values() {
            if row.vis_origin() == origin {
                add(
                    origin,
                    F::BracketSettlement,
                    self.k_emission_placement(row.k_identity())?,
                );
            }
        }
        for row in static_response_deferred {
            if row.vis_origin() == origin {
                // This accessor takes the selected-response witness first and
                // falls back to the ordinary deferred handler derivation.
                if let Some(owner) = self.admitted_deferred_handler_owner(row)? {
                    add(origin, F::DeferredResponse, owner);
                }
            }
        }
        let mut detached_owners = BTreeSet::new();
        for call in self.continuation_calls()? {
            if call.producer_construct_origin() == origin || call.producer_result_origin() == origin
            {
                let owner = call.emission_owner();
                add(origin, F::ContinuationCall, owner);
                detached_owners.insert(owner);
            }
        }
        for owner in detached_owners {
            for edge in self.continuation_result_edges_owned_by(owner)? {
                add(edge.producer_construct_origin, F::DetachedResultEdge, owner);
                add(edge.producer_result_origin, F::DetachedResultEdge, owner);
            }
        }
        for (identity, _) in k_call_placements {
            if identity.producer_construct_origin() == origin
                || identity.producer_result_origin() == origin
            {
                add(
                    origin,
                    F::ContinuationPlacement,
                    self.k_emission_placement(identity)?,
                );
            }
        }
        for identity in required_consumer_projections.keys() {
            add(
                identity.producer_construct_origin(),
                F::RequiredConsumer,
                identity.emission_owner(),
            );
            add(
                identity.producer_result_origin(),
                F::RequiredConsumer,
                identity.emission_owner(),
            );
        }
        for (identity, bridge) in immediate_bridge_realizations {
            add(
                bridge.producer_construct_origin(),
                F::ImmediateBridge,
                identity.emission_owner(),
            );
        }
        for row in static_response_continuations {
            add(row.vis_origin(), F::Response, row.base_owner());
            add(row.effect_origin(), F::Response, row.base_owner());
        }
        for row in handler_resumptions {
            add(row.row.0, F::HandlerResumption, row.emission_owner);
        }
        if let Some(PendingCallAdmission::ValidatedResponseOwner(witness)) =
            selected_pending_calls.get(&origin)
        {
            for owner in witness.closure_argument_owner_records() {
                add(origin, F::PendingCall, owner);
            }
        }
        if let Some(protocol) = &pending_vis_settlements.protocol {
            for row in protocol.members.values() {
                add(row.vis_origin(), F::PendingVis, row.base_owner());
                add(row.effect_origin(), F::PendingVis, row.base_owner());
            }
            for key in protocol.relays.keys() {
                add(key.origin, F::PendingVis, key.owner);
            }
        }
        for &(seat, owner) in relay_drive_pairs.keys() {
            add(seat, F::Relay, owner);
        }
        for (seat, owner, _) in relay_routes.keys() {
            add(*seat, F::Relay, *owner);
        }
        for row in fusion_composed_calls.values() {
            add(row.producer_construct_origin, F::Fusion, row.emission_owner);
            add(
                row.consumer_continuation_origin,
                F::Fusion,
                row.emission_owner,
            );
        }
        for row in fusion_outer_realizations.values() {
            add(row.producer_body, F::Fusion, row.emission_owner);
            add(row.selected_case_body, F::Fusion, row.emission_owner);
        }
        for row in aggregate_ownership {
            let AggregateOccurrenceProducer::SynthesizedUse {
                owner,
                seat,
                path: _,
                role,
            } = row.producer
            else {
                continue;
            };
            if seat != origin {
                continue;
            }
            match role {
                SynthesizedAggregateRole::BoundaryClosureEnvironment => {
                    let environment = self.boundary_closure_crossing_environment(owner, seat);
                    #[cfg(feature = "px8-ds-test-support")]
                    if environment.is_err() {
                        super::closure_arguments::extend_boundary_environment_owner_refusal(
                            "boundary_closure_crossing_environment",
                            "owner_keyed_facts_at",
                        );
                    }
                    if environment?.is_some() {
                        add(seat, F::BoundaryClosureEnvironment, owner);
                    }
                }
                SynthesizedAggregateRole::CheckedIhCapturedEnvironment => {
                    // The lexical closure origin is the capture schema's source
                    // anchor, not the force's emission occurrence. The force
                    // is covered by its materialization and transport records.
                }
                SynthesizedAggregateRole::Constructor(_)
                | SynthesizedAggregateRole::UnitBoundaryEnvironment
                | SynthesizedAggregateRole::RecursivePositionResidual
                | SynthesizedAggregateRole::KContextUnitAnswerRet => {
                    add(seat, F::SynthesizedAggregate, owner)
                }
            }
        }
        for row in recursive_residual_dispositions {
            add(row.parent, F::RecursiveCarrier, row.owner);
        }
        for row in recursive_carrier_boxed_stores {
            add(row.parent, F::RecursiveCarrier, row.owner);
        }
        for row in producer_alternative_sets {
            add(row.result, F::RecursiveCarrier, row.emission_owner);
        }
        for slot in recursive_carrier_slots {
            for edge in &slot.edges {
                add(edge.origin, F::RecursiveCarrier, edge.owner);
            }
        }
        for row in checked_ih_environment_transports {
            add(row.seat(), F::CheckedIhTransport, row.source_owner());
            add(
                row.destination_construct_origin(),
                F::CheckedIhTransport,
                row.destination_owner(),
            );
        }
        for &owner in &self.checked_ih_entry_owners_at(origin) {
            add(origin, F::CheckedIhGeneratedEntry, owner);
        }
        for row in checked_ih_post_call_consumers {
            for step in row.consumers().iter().chain(row.selected_case_exits()) {
                add(
                    step.occurrence().eliminator_origin(),
                    F::CheckedIhPostCall,
                    step.placement(),
                );
                add(
                    step.occurrence().body_origin(),
                    F::CheckedIhPostCall,
                    step.placement(),
                );
                add(
                    step.demanded_body_origin(),
                    F::CheckedIhPostCall,
                    step.placement(),
                );
            }
        }
        for row in per_emitter_materializations {
            add(row.emission_origin, F::PerEmitterMaterialization, row.owner);
        }
        for row in unclassified_materializations {
            add(
                row.construct_origin,
                F::PerEmitterMaterialization,
                row.owner,
            );
        }
        for (family, owner) in self.closure_argument_owner_facts_at(origin, &emission_owners)? {
            add(origin, family, owner);
        }
        Ok(facts.into_iter())
    }
}
