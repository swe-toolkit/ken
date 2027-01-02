//! Pre-emission planning for the Cranelift backend: native-join and
//! oriented-subcontinuation plan extraction from checked-package metadata,
//! the checked-marker census, and transport validation.
//!
//! RT-SPLIT slice 2 of 7. Pure move out of the flat `cranelift_backend`
//! module; no logic, signature, or rename changes. No CLIF emission lives
//! here. Depends only on `surface`.

use crate::cranelift_backend::surface::LoweringCause;
use std::collections::{BTreeMap, BTreeSet};

use super::surface::{backend, unsupported, BackendFailure, CraneliftBackendError};
use crate::{RuntimeDeclaration, RuntimeDeclarationKind, RuntimeExpr, RuntimeProgram};

mod static_transition;
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub use static_transition::{with_planning_work, PlanningWork};
pub(in crate::cranelift_backend) use static_transition::{direct_children, CallView};
pub(in crate::cranelift_backend) use static_transition::{peel_checked_bracket_operation, ClosureArgumentOwnerFamily, ClosureArgumentScope, ClosureArgumentSpecializationId, ClosureArgumentTemplateOverrides, PlannedClosureArgumentSpecialization};
pub(in crate::cranelift_backend) use static_transition::{ClosureArgumentFlowApplication, ClosureArgumentFlowRole};
#[cfg(test)]
pub(in crate::cranelift_backend) use static_transition::answer_places;

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) use static_transition::observe_static_run_words;
#[cfg(feature = "px8-ds-test-support")]
pub use static_transition::{
    with_forced_carrier_match_joins,
    with_recursive_residual_disposition_census, RecursiveResidualDispositionCensus,
    with_recursive_residual_disposition_mutation, RecursiveResidualDispositionMutation,
    checked_ih_continuation_inheritance_mutation_is_exact,
    checked_ih_generated_entry_admission_mutation_is_exact,
    checked_ih_generated_entry_arrival_mutation_is_exact,
    checked_ih_generated_entry_confluence_mutation_is_exact,
    composed_return_forward_ret_authority_mutation_is_exact,
    retained_result_closure_proof_mutation_applied,
    retained_result_closure_proof_mutation_is_exact,
    bracket_ordinary_owner_mutation_is_exact,
    static_response_context_demand_mutation_is_exact,
    suppressed_execute_then_resume_response_is_exact,
    with_checked_ih_continuation_inheritance_mutation,
    with_checked_ih_continuation_inheritance_observations,
    with_checked_ih_generated_entry_admission_mutation,
    with_checked_ih_generated_entry_admission_observations,
    with_checked_ih_generated_entry_arrival_mutation,
    with_checked_ih_generated_entry_confluence_mutation,
    with_checked_ih_generated_entry_observations,
    with_composed_return_forward_edge_collapsibility_observations,
    with_owner_fed_join_forced_ordinary,
    with_selected_pending_call_admissions, with_selected_pending_match_emissions,
    PendingRefusal, SelectedPendingCallAdmissionObservation,
    SelectedPendingCallCandidateObservation, SelectedPendingCalleeObservation,
    SelectedPendingCallOutcomeObservation, SelectedPendingMatchEmissionKind,
    SelectedPendingMatchEmissionObservation,
    with_composed_return_forward_ret_authority_mutation,
    with_composed_return_forward_ret_role_witnesses, with_retained_result_closure_proof_mutation,
    with_bracket_ordinary_owner_mutation,
    with_forced_response_infeasibility, ForcedResponseInfeasibility,
    with_static_response_context_demand_mutation, with_static_response_feasibility_diagnostics,
    with_producer_alternative_reader_negative_observations,
    ProducerAlternativeReaderNegativeObservation,
    CheckedIhTransportReaderNegativeObservation,
    with_pending_checked_ret_sink_applications,
    with_closure_argument_owner_refusal_families,
    with_boundary_environment_owner_refusal_observations, BoundaryEnvironmentOwnerRefusalObservation,
    with_suppressed_closure_argument_continuation_reissue,
    with_template_only_capturing_worker_consumers_ignored,
    with_aggregate_ownership_meet_root_companion,
    with_aggregate_ownership_meet_refusal_observations, AggregateOwnershipMeetRefusalObservation,
    with_static_formal_run_observations, StaticFormalRunObservation,
    with_closure_argument_response_row_observations, ClosureArgumentResponseRowObservation,
    with_static_run_word_mutation, StaticRunWordMutation, StaticRunWordObservations, StaticRunWordSite,
    with_per_emitter_availability_diagnostics, PerEmitterAvailabilityDiagnostic,
    PerEmitterCaptureDiagnostic, PerEmitterMaterializationDiagnostic, PerEmitterOwnerDiagnostic,
    with_suppressed_execute_then_resume_response, with_suppressed_relay_promotion,
    with_mixed_relay_refusal_observations, MixedRelayRefusalObservation,
    with_forced_underived_owner,
    with_region_exit_owner_observations, RegionExitOwnerObservation, RegionExitPlane,
    with_worker_prefix_deferrals,
    CheckedIhContinuationInheritanceMutation, CheckedIhContinuationInheritanceObservation,
    CheckedIhGeneratedEntryAdmissionMutation, CheckedIhGeneratedEntryAdmissionObservation,
    CheckedIhGeneratedEntryArrivalMutation, CheckedIhGeneratedEntryConfluenceMutation,
    CheckedIhGeneratedEntryObservation, ComposedReturnForwardEdgeCollapsibilityObservation,
    ComposedReturnForwardRetAuthorityMutation,
    ComposedReturnForwardRetAuthorityObservation, ComposedReturnForwardRetCoordinateObservation,
    ComposedReturnForwardRetRoleWitnessObservation,
    DeferredResponseObservation, RetainedResultClosureProofMutation,
    StaticResponseCaptureObservation, StaticResponseContextDemandMutation,
    StaticResponseFeasibilityDiagnostic, StaticResponseFeasibilityObservation,
    StaticResponseOwnerObservation, StaticResponseInfeasibleObservation,
    ReturnedVisMemberObservation, ReturnedVisProtocolObservation, WorkerPrefixDeferral,
};

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) use static_transition::{
    checked_ih_generated_entry_arrival_mutation, composed_return_forward_ret_authority_mutation,
    discharge_forward_edge_sealed_observations,
    record_checked_ih_generated_entry_governed_validation,
    record_checked_ih_generated_entry_installed,
    record_checked_ih_generated_entry_ordinary_continuation,
    record_checked_ih_generated_entry_raw_arrival, record_checked_ih_generated_entry_reached,
    record_composed_return_forward_edge_collapsibility,
    record_composed_return_forward_ret_authority,
    record_composed_return_forward_ret_role_witness,
    force_owner_join_ordinary, record_selected_pending_match_emission,
    take_composed_return_forward_ret_population_mutation,
};

pub(super) use static_transition::{build_static_continuation_fusion_plan, CarriedRecursorKey};
/// Fixture re-export so the lowering-side reconcile controls can plan a real
/// checked-IH captured environment instead of duplicating its fixture.
#[cfg(test)]
pub(in crate::cranelift_backend) use static_transition::{
    contspec_activation_owned_worker_captures_fixture, statically_unselected_if_fixture,
    unbuilt_rest_tests,
};
pub(in crate::cranelift_backend) use static_transition::{
    CaptureRun, MaterializationKind, PerEmitterCaptureClaim, TransportCarriedClaim,
    ProducerAlternativeSet, ProducerResultResolution,
    FusionComposedEdge, FusionCompositionLayer, FusionOwnedOuterRealization, FusionRegionClaim,
    FusionRegionClaimLedger, PendingVisFrameOwner, PendingVisFrameRegion,
    PendingVisRecordProtocol, PendingVisRelay, PendingVisRelayKey, PendingVisRelayResume,
    ResponseOwnerSettlement, BracketSettlement,
    BracketSettlementControlView,
    BracketSettlementId, BracketSettlementMode, PlannedHandlerResumptionCall,
    PlannedResumptionExecution, PlannedResumptionParameter,
};
/// `D2f` — the fused region's identity and its joined view, in PRODUCTION.
///
/// Deliberately **not** in the `#[cfg(test)]` block below, and that is the
/// whole distinction between this line and the next one. The emitter declares
/// one target per `StaticContinuationFusionId` and defines its body from a
/// `StaticContinuationFusionView`, so both names are needed on the real compile.
/// An ungated *use* of a `cfg(test)`-gated re-export is an unresolved import in
/// the production build that the test profile cannot see — the trap this file
/// warns about three times below.
pub(in crate::cranelift_backend) use static_transition::{
    StaticContinuationFusionId, StaticContinuationFusionView,
};
/// `D2f` Deliverable 0 — the resolved plane's observation types, so a control
/// downstream of a production compile can state which key resolved.
#[cfg(any(test, feature = "r3-4b-observation"))]
pub(in crate::cranelift_backend) use static_transition::{
    StaticContinuationFusionDescriptor, StaticContinuationFusionKey, StaticContinuationFusionPlan,
};
/// `D2f` Deliverable 0 — THE shared checked-witness fixture constructor.
#[cfg(test)]
pub(in crate::cranelift_backend) use static_transition::{
    d2j_checked_fixture_under, d2j_installed_plan_under, r3_fusion_claim_consumptions,
    reset_r3_fusion_claim_consumptions, with_fusion_claim_parameter_mutation,
    with_fusion_producer_capture_mutation, D2jCause, FusionClaimParameterMutation,
    FusionProducerCaptureMutation, D2J_DECLARATION,
};
pub(super) use static_transition::{
    plan_static_transition_graph_with_symbols,
    plan_static_transition_graph_with_symbols_and_forced_carrier,
};
#[cfg(test)]
pub(super) use static_transition::{
    contspec_nested_fixture, governed_nested_resource_bracket,
    governed_nested_resource_bracket_answering, plan_static_transition_graph,
    take_continuation_required_consumer_observations, with_c4_disabled_for_independent_control,
    PlannedResultFieldKindForTest,
    RequiredConsumerProjectionDisposition, ScaleBPlanCensus,
};
pub(super) use static_transition::{
    dead_arm_effect_trap, sleep_deadline_domain_trap, malformed_dynamic_constructor_trap, planned_partiality_trap,
    BoolMatchCaseOrdinals, CaseEmissionStatus, ConstructorIdentity, DeclarationCallTargetClass,
    joins_before_match, match_joins_before_let_body, produces_deforestable_aggregate_with_ih,
    requires_heterogeneous_deforestation, JoinPlanToken,
    JoinResultRepresentation, StaticOriginId, StaticTransitionPlan, SynthesizedConstructorRole,
    WordJoins,
    resource_kind_role, SynthesizedFixedConstructorRole,
};
// `RT-CONTSPEC-ACTIVATE` `D1` — the activation projection's facade route.
// Namespace re-exports only: no wrapper, no derivation, no second authority.
// `RT-DECL-CLOSURE-PORT` `D7` — the aggregate ownership lane, read by the
// carrier producers. Namespace re-export only.
pub(super) use static_transition::{
    AggregateOccurrenceId, BoundaryClosureEnvironment, CheckedIhCapabilityInheritance,
    CheckedIhContinuationInheritanceView, CheckedIhEnvironmentTransport,
    CheckedIhTransportResolution, CheckedIhForwardRetPlanProof, CheckedIhFreshResultDestination,
    StrictRetSinkStatus,
    CheckedIhFreshResultRoute, CheckedIhGeneratedEntryAccess,
    CheckedIhGeneratedEntryAdmission, CheckedIhGeneratedEntryProjection,
    CheckedIhGeneratedEntryRoute,
    CheckedIhImmediateKBindingLocator,
    CheckedIhKAvailabilityDomain, CheckedIhTransportInputDestination,
    CheckedIhTransportConsumerSeat,
    FieldIdentity, PlannedAggregateAllocation, PlannedAggregateShape, PlannedAggregateOwnership,
    RecursiveResidualDisposition, RecursiveCarrierBoxedStore, RecursiveCarrierChild,
    RecursiveCarrierMemberSchema, RecursiveCarrierRole, RecursiveCarrierStore,
    RecursiveCarrierStoreKind, RecursiveCarrierSlot, RecursiveCarrierVariant,
    RecursiveResidualChildKind, PlannedReferentLifetime, SynthesizedAggregateNode, SynthesizedAggregatePath,
    SynthesizedAggregateRoot,
};
// `RT-DECL-CLOSURE-PORT` `D7` — the host-effect semantic-seat authority, read
// by the effect emitter. Namespace re-export only.
pub(super) use static_transition::{
    host_effect_seat_contract_of, EffectSeatConstructorPath, EffectSeatNeed,
    EffectSeatOperation, EffectSeatPhase, EffectSeatSlot, PlannedEffectSeat,
    PlannedEffectSeatField,
    represented_unavailable_lane, CRANELIFT_HOST_EFFECT_CONSUMERS_V1,
};
#[cfg(test)]
pub(super) use static_transition::{set_effect_seat_plan_mutation, EffectSeatPlanMutation};
pub(super) use static_transition::{
    ContinuationCallIdentity, ContinuationCallView, ContinuationContextId,
    ResolvedContinuationCallee,
    ContinuationConsumingOccurrence, ContinuationEmissionOwner,
    ContinuationInputView, RequiredConsumerProjection, DirectOuterProjection,
    CheckedIhPostCallConsumer, CheckedIhPostCallConsumerStep,
    ContinuationOrdinaryEnvelopeRole, ContinuationResultEdge,
    ContinuationWorkerCaptureSource, ClosureCaptureWord,
    // `RT-CONTSRC-PRODUCER-LOCAL` `D1` — the closed coordinate sum reaches
    // lowering because the emission resolver must MATCH on it; there is no
    // accessor that answers "which ABI position" without the domain.
    ContinuationAvailabilityViews, ContinuationEnvironmentClaim, ContinuationFrameIdentity,
    ContinuationSourceCoordinate,
    ContinuationSourceSlotAuthority,
    ContinuationSpecializationId, DeferredResponseRow, DeferredResponseSubCase,
    ResponseDisposition, RelayHostResponseArm,
    StaticResponseContinuation, StaticResponseContinuationId,
    StaticResponseArgumentBinding, StaticResponseEffectInput, StaticResponseEnvironmentBinding, StaticResponseFrameSource, StaticResponseOwnerId,
    StaticResponseOwnerSpecialization, StaticResponseSite,
    // `RT-LEXICAL-RECURSOR-CONSUMERS` `D2e` — the checked binder layout reaches
    // lowering's test targets so its control can compare the authority against
    // the prefix production actually assembled, rather than against its own
    // recomputation of the same rule. Namespace re-export only.
    CheckedCaseBinderLayout, CheckedCaseBinderRole, CheckedIhBinding,
    // `RT-CONTSRC-PRODUCER-LOCAL` `D3b` — the emission consumer's fail-closed
    // check that it is indexing where the coordinate actually sits.
    verify_current_lexical_availability,
    verify_predeclared_entry_frame_membership,
    ContinuationUnitView,
    // `RT-CONTSRC-PRODUCER-LOCAL` `D7a` — the planner-issued composed worker
    // view, reached from a computational frame's own coordinates. Namespace
    // re-export only: no wrapper, no derivation, no second authority.
    ComposedWorkerRouteEligibility,
};
// `RT-CONTSRC-PRODUCER-LOCAL` `D7a2` reconciliation controls. ⛔ `#[cfg(test)]`
// on the RE-EXPORT as well as on the items: an ungated re-export of a
// `cfg(test)` item is an unresolved import in the PRODUCTION build, which the
// test profile cannot see.
#[cfg(test)]
pub(super) use static_transition::{
    set_composed_call_target_defect, set_continuation_descent_owner_duplication, set_envelope_defect, EnvelopeDefect,
    with_continuation_consuming_eliminator_seed_mutated,
    with_continuation_consuming_occurrence_seed_mutated,
    with_required_consumer_projection_mutation, ComposedCallTargetDefect,
    RequiredConsumerProjectionMutation,
};

// `D3b` stage-2 controls. ⛔ `#[cfg(test)]` on the RE-EXPORT as well as on the
// items themselves: an ungated re-export of a `cfg(test)` item is an unresolved
// import in the PRODUCTION build, which the test profile cannot see. Caught by
// checking `-p ken-runtime` separately from `--profile test`.
#[cfg(test)]
pub(in crate::cranelift_backend) use static_transition::{
    d3b_publish_without_finalization, d3b_refinalize, D3bFinalizationPerturbation,
};
#[cfg(test)]
pub(super) use static_transition::with_last_io_error_role_omitted;
// `RT-FNSPLIT-B2A-S` `AC-4` — the route counters behind
// `every_origin_to_expression_resolution_goes_through_the_single_route`.
// ⛔ `#[cfg(test)]`: these are probe infrastructure and must not be reachable
// from production, where a caller could reset the window mid-compile and make
// the differential read whatever it liked.
#[cfg(test)]
pub(super) use static_transition::{
    ac4_note_route_invocation, ac4_open_route_window, ac4_route_counts,
};
// `RT-FNSPLIT-B2F` `D1`/`D2` — the emitter's read-only view of the validated
// function-unit population, plus the closed vocabulary its slots are described
// in. ⛔ `AbiPlane`, `AbiDescriptor`, `build_abi_plane` and `AbiPlane::validate`
// are deliberately NOT re-exported: the emitter reads a unit, and can neither
// construct the plane nor reach the pre-emission validator to bypass it.
pub(super) use static_transition::{
    AbiCaptureProvenance, AbiCarrier, AbiFrameHeader, AbiOwnership, AbiProcessParameter,
    AbiRootIngress, AbiSlot, AbiSlotKind, AbiStorageOwner, AbiUnitDefinition,
    expected_capture_slot, EmittableCallKind, PredeclaredFunctionId, DefiningUnit, EffectiveInstance,
    PhysicalOwner, SourceBodyOwner,
};

pub(super) fn native_join_plan_for_program(
    program: &RuntimeProgram,
) -> Result<Option<crate::NativeJoinPlanV1>, CraneliftBackendError> {
    let candidates = program
        .erased_core
        .metadata
        .checked_core
        .metadata
        .values()
        .filter(|bytes| bytes.starts_with(crate::NATIVE_JOIN_PLAN_V1_HEADER))
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [] => Ok(None),
        [bytes] => crate::NativeJoinPlanV1::decode(bytes)
            .map(Some)
            .map_err(|reason| unsupported(LoweringCause::Admission, "NativeJoinPlanV1", reason)),
        _ => Err(unsupported(LoweringCause::Admission,
            "NativeJoinPlanV1",
            "checked package contains multiple native join plans",
        )),
    }
}

pub(super) fn oriented_subcontinuation_plan_for_program(
    program: &RuntimeProgram,
) -> Result<Option<crate::OrientedSubcontinuationPlanV1>, CraneliftBackendError> {
    let candidates = program
        .erased_core
        .metadata
        .checked_core
        .metadata
        .values()
        .filter(|bytes| bytes.starts_with(crate::ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER))
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [] => Ok(None),
        [bytes] => {
            let plan = crate::OrientedSubcontinuationPlanV1::decode(bytes).map_err(|reason| {
                unsupported(LoweringCause::Admission, "OrientedSubcontinuationPlanV1", reason)
            })?;
            require_recursion_groups(program, &plan)?;
            Ok(Some(plan))
        }
        _ => Err(unsupported(LoweringCause::Admission,
            "OrientedSubcontinuationPlanV1",
            "checked package contains multiple oriented subcontinuation plans",
        )),
    }
}

/// Every recursive call that the plan checks names a group of the program, and
/// its callee is a member of that group. The program's own record lists every
/// member. The plan's rows do not: a member whose calls all go to functions
/// without an oriented frame has none.
///
/// The caller is not checked. A row names the declaration that holds the
/// marker, and a lifted thunk body is no member.
fn require_recursion_groups(
    program: &RuntimeProgram,
    plan: &crate::OrientedSubcontinuationPlanV1,
) -> Result<(), CraneliftBackendError> {
    let refuse = |reason| {
        unsupported(LoweringCause::PlannerInvariant, "OrientedSubcontinuationPlanV1", reason)
    };
    let groups = &program.erased_core.metadata.checked_core.recursion_metadata;
    for call in &plan.recursive_calls {
        let Some(group) = groups.get(&call.recursion_group) else {
            return Err(refuse(
                "checked recursive invocation names a recursion group the program does not have",
            ));
        };
        if !group.group_members.contains(&call.callee) {
            return Err(refuse(
                "checked recursive invocation's callee is not a recursive member of its own \
                 recursion group",
            ));
        }
        if call.scc_index != group.scc_index as u64 {
            return Err(refuse("checked recursion group disagrees about its scc index"));
        }
        // The codes erasure's caller gives a row
        // (`CheckedRecursiveInvocationSeed`).
        let admission = match group.admission {
            crate::RuntimeRecursionAdmission::AcceptedStructural => Some(1),
            crate::RuntimeRecursionAdmission::AcceptedSizeChange => Some(2),
            crate::RuntimeRecursionAdmission::NonRecursive
            | crate::RuntimeRecursionAdmission::Rejected => None,
        };
        if admission != Some(call.admission) {
            return Err(refuse("checked recursion group disagrees about its admission"));
        }
    }
    Ok(())
}

/// Coverage for the two plan extractors that bridge checked-package metadata
/// to the planning validators.
///
/// Measured before the RT-SPLIT slice-2 move: neutering either extractor to
/// return `Ok(None)` unconditionally left all 293 lib tests green. The
/// validators downstream *are* covered -- neutering
/// `validate_oriented_subcontinuation_transport`,
/// `require_exact_marker_locations`, `planned_marker_locations_for_declaration`
/// or any of the three collectors each turns the suite red -- but they are
/// exercised by tests that hand-build a plan and call them directly. Nothing
/// covered the step that *produces* that plan from a program's metadata, so
/// the metadata-to-plan wiring was unverified in both directions: a program
/// carrying a plan could be read as carrying none, and the multi-plan and
/// decode-failure rejections could stop firing, all without a red test.
///
/// The round-trip assertions are what make this more than a smoke test: each
/// extractor must return *the plan that was encoded*, not merely some plan, so
/// `Ok(None)` and "return a default" are both excluded.
#[cfg(test)]
mod plan_extraction_tests {
    use super::*;
    use crate::{ErasedExecutableCore, RuntimeMetadata};

    fn program_with_checked_metadata(entries: &[(&str, Vec<u8>)]) -> RuntimeProgram {
        let mut metadata = RuntimeMetadata::default();
        for (symbol, bytes) in entries {
            metadata
                .checked_core
                .metadata
                .insert((*symbol).to_string(), bytes.clone());
        }
        RuntimeProgram {
            package_identity: "module:fixture::planning".to_string(),
            core_semantic_hash: 1,
            artifact_hash: 2,
            erased_core: ErasedExecutableCore {
                symbols: BTreeSet::new(),
                metadata,
            },
            declarations: Vec::new(),
            examples: Vec::new(),
        }
    }

    fn native_join_plan() -> crate::NativeJoinPlanV1 {
        let site_id = 7;
        let declaration = "decl:fixture::Main::main".to_string();
        let checked_occurrence_path = vec![1, 2];
        let checked_result_type_fingerprint = 11;
        crate::NativeJoinPlanV1 {
            representation_rule_version: crate::NativeJoinPlanV1::REPRESENTATION_RULE_VERSION,
            sites: vec![crate::NativeJoinPlanSiteV1 {
                site_id,
                declaration: declaration.clone(),
                checked_occurrence_path: checked_occurrence_path.clone(),
                checked_result_type_fingerprint,
                // Derived, not a literal: `decode` rejects a site whose
                // binding fingerprint is not exactly this function of the
                // other four fields, so a hand-picked constant makes the
                // fixture undecodable rather than merely unrealistic.
                occurrence_binding_fingerprint:
                    crate::compiler_private_join_occurrence_binding_fingerprint(
                        site_id,
                        &declaration,
                        &checked_occurrence_path,
                        checked_result_type_fingerprint,
                    ),
                runtime_frame_fingerprint: 17,
                answer_kind: crate::NativeJoinAnswerKindV1::Int,
            }],
        }
    }

    fn oriented_plan() -> crate::OrientedSubcontinuationPlanV1 {
        crate::OrientedSubcontinuationPlanV1 {
            representation_rule_version:
                crate::OrientedSubcontinuationPlanV1::REPRESENTATION_RULE_VERSION,
            frames: Vec::new(),
            recursive_calls: Vec::new(),
            computational_ih_slots: Vec::new(),
            computational_ih_calls: Vec::new(),
        }
    }

    #[test]
    fn native_join_plan_absent_when_no_metadata_carries_the_header() {
        // The discriminating half: unrelated metadata must not be mistaken for
        // a plan, so this is not vacuously None.
        let program = program_with_checked_metadata(&[(
            "decl:fixture::Other",
            b"SomeOtherMetadataV1\0payload".to_vec(),
        )]);
        assert_eq!(native_join_plan_for_program(&program).unwrap(), None);
    }

    #[test]
    fn native_join_plan_round_trips_the_encoded_plan() {
        let plan = native_join_plan();
        let program =
            program_with_checked_metadata(&[("decl:fixture::Main", plan.canonical_bytes())]);
        assert_eq!(
            native_join_plan_for_program(&program).unwrap(),
            Some(plan),
            "the extractor must return the plan that was encoded, not merely some plan"
        );
    }

    #[test]
    fn native_join_plan_rejects_two_plans_in_one_package() {
        let bytes = native_join_plan().canonical_bytes();
        let program = program_with_checked_metadata(&[
            ("decl:fixture::A", bytes.clone()),
            ("decl:fixture::B", bytes),
        ]);
        let err = native_join_plan_for_program(&program).unwrap_err();
        assert_eq!(
            err,
            unsupported(LoweringCause::Admission,
                "NativeJoinPlanV1",
                "checked package contains multiple native join plans"
            )
        );
    }

    #[test]
    fn native_join_plan_surfaces_a_decode_failure_rather_than_dropping_it() {
        // Header present so the entry is selected, payload truncated so decode
        // must fail: this is the arm that distinguishes "no plan" from
        // "unreadable plan", and conflating them would silently disable native
        // join lowering.
        let mut bytes = crate::NATIVE_JOIN_PLAN_V1_HEADER.to_vec();
        bytes.extend_from_slice(&[0x00, 0x01]);
        let program = program_with_checked_metadata(&[("decl:fixture::Main", bytes)]);
        let err = native_join_plan_for_program(&program).unwrap_err();
        assert!(
            matches!(&err, CraneliftBackendError::Unsupported(u) if u.construct == "NativeJoinPlanV1"),
            "expected an Unsupported(NativeJoinPlanV1) decode failure, got {err:?}"
        );
    }

    #[test]
    fn oriented_plan_absent_when_no_metadata_carries_the_header() {
        let program = program_with_checked_metadata(&[(
            "decl:fixture::Other",
            b"SomeOtherMetadataV1\0payload".to_vec(),
        )]);
        assert_eq!(
            oriented_subcontinuation_plan_for_program(&program).unwrap(),
            None
        );
    }

    #[test]
    fn oriented_plan_round_trips_the_encoded_plan() {
        let plan = oriented_plan();
        let program =
            program_with_checked_metadata(&[("decl:fixture::Main", plan.canonical_bytes())]);
        assert_eq!(
            oriented_subcontinuation_plan_for_program(&program).unwrap(),
            Some(plan),
            "the extractor must return the plan that was encoded, not merely some plan"
        );
    }

    #[test]
    fn oriented_plan_rejects_two_plans_in_one_package() {
        let bytes = oriented_plan().canonical_bytes();
        let program = program_with_checked_metadata(&[
            ("decl:fixture::A", bytes.clone()),
            ("decl:fixture::B", bytes),
        ]);
        let err = oriented_subcontinuation_plan_for_program(&program).unwrap_err();
        assert_eq!(
            err,
            unsupported(LoweringCause::Admission,
                "OrientedSubcontinuationPlanV1",
                "checked package contains multiple oriented subcontinuation plans"
            )
        );
    }

    #[test]
    fn oriented_plan_surfaces_a_decode_failure_rather_than_dropping_it() {
        let mut bytes = crate::ORIENTED_SUBCONTINUATION_PLAN_V1_HEADER.to_vec();
        bytes.extend_from_slice(&[0x00, 0x01]);
        let program = program_with_checked_metadata(&[("decl:fixture::Main", bytes)]);
        let err = oriented_subcontinuation_plan_for_program(&program).unwrap_err();
        assert!(
            matches!(&err, CraneliftBackendError::Unsupported(u) if u.construct == "OrientedSubcontinuationPlanV1"),
            "expected an Unsupported(OrientedSubcontinuationPlanV1) decode failure, got {err:?}"
        );
    }

    // The recursion groups of a plan against the program's own record.
    //
    // Promise class: durable invariant.
    // MEASURED: a plan with one checked call loads when the record lists the
    // callee, also when the callee has no row of its own. It is refused, each
    // time by the text of that fact, when the call names a group without a
    // record, when the record leaves the callee out, and when index or
    // admission differ. CLAIMED: a plan altered on its way to the backend does
    // not reach lowering with a callee outside its group. THE GAP: the compiler
    // makes the plan's group name and the record from one source, so a wrong
    // group from the compiler is not seen here.

    const A: &str = "decl:fixture::planning::a";
    const B: &str = "decl:fixture::planning::b";
    const GROUP: &str = "meta:fixture::planning::group";

    fn answer() -> crate::CheckedAnswerInterfaceV1 {
        let mut bytes = crate::CHECKED_ANSWER_INTERFACE_V1_HEADER.to_vec();
        bytes.push(1);
        crate::CheckedAnswerInterfaceV1::new(bytes).unwrap()
    }

    /// A plan in which only `a` has an oriented frame. `callers` each call `a`,
    /// and nothing that `a` itself calls has a row.
    fn plan_of_calls_to_a(callers: &[&str]) -> crate::OrientedSubcontinuationPlanV1 {
        let mut frame = crate::OrientedSubcontinuationFramePlanV1 {
            frame_id: 5,
            segment_site_id: 5,
            declaration: A.to_string(),
            checked_occurrence_path: vec![0],
            semantic_position: 5,
            host_match_ordinal: None,
            input_interface: answer(),
            output_interface: answer(),
            runtime_frame_fingerprint: 17,
            occurrence_binding_fingerprint: 0,
            control_witness: crate::OrientedControlWitnessV1::DistinguishedRoot,
        };
        frame.occurrence_binding_fingerprint =
            crate::compiler_private_oriented_occurrence_binding_fingerprint(&frame);
        let recursive_calls = callers
            .iter()
            .enumerate()
            .map(|(id, caller)| {
                let mut call = crate::CheckedRecursiveInvocationTemplateV1 {
                    call_template_id: id as u64,
                    declaration: caller.to_string(),
                    checked_occurrence_path: vec![1, id as u64],
                    callee: A.to_string(),
                    level_instantiation: Vec::new(),
                    recursion_group: GROUP.to_string(),
                    scc_index: 3,
                    admission: 2,
                    arity: 1,
                    local_telescope: Vec::new(),
                    result_interface: answer(),
                    callee_segments: vec![crate::CheckedCalleeSegmentV1 {
                        segment_site_id: 5,
                        frame_templates: vec![5],
                    }],
                    caller_interface: answer(),
                    runtime_marker_locations: vec![crate::CheckedRuntimeMarkerLocationV1 {
                        declaration: caller.to_string(),
                        runtime_path: vec![1, id as u64],
                    }],
                    occurrence_binding_fingerprint: 0,
                };
                call.occurrence_binding_fingerprint =
                    crate::compiler_private_recursive_call_binding_fingerprint(&call);
                call
            })
            .collect();
        crate::OrientedSubcontinuationPlanV1 {
            frames: vec![frame],
            recursive_calls,
            ..oriented_plan()
        }
    }

    /// `plan` with its first call edited and bound again, so that only the
    /// comparison with the program can refuse it.
    fn edited(
        mut plan: crate::OrientedSubcontinuationPlanV1,
        edit: fn(&mut crate::CheckedRecursiveInvocationTemplateV1),
    ) -> crate::OrientedSubcontinuationPlanV1 {
        let call = &mut plan.recursive_calls[0];
        edit(call);
        call.occurrence_binding_fingerprint =
            crate::compiler_private_recursive_call_binding_fingerprint(call);
        plan
    }

    /// The program's record of one group holds `members`, at index 3, accepted
    /// by size change.
    fn load(
        plan: &crate::OrientedSubcontinuationPlanV1,
        members: &[&str],
    ) -> Result<Option<crate::OrientedSubcontinuationPlanV1>, CraneliftBackendError> {
        let mut program =
            program_with_checked_metadata(&[("decl:fixture::Main", plan.canonical_bytes())]);
        program.erased_core.metadata.checked_core.recursion_metadata.insert(
            GROUP.to_string(),
            crate::RuntimeRecursionAuditMetadata {
                group_members: members.iter().map(|member| member.to_string()).collect(),
                admission: crate::RuntimeRecursionAdmission::AcceptedSizeChange,
                scc_index: 3,
                lowerability: crate::RuntimeLowerabilityStatus::Supported,
            },
        );
        oriented_subcontinuation_plan_for_program(&program)
    }

    #[test]
    fn a_member_without_a_row_of_its_own_is_a_member() {
        let plan = plan_of_calls_to_a(&[B]);
        assert!(plan.recursive_calls.iter().all(|call| call.declaration != A));
        assert_eq!(load(&plan, &[A, B]).unwrap(), Some(plan));
    }

    #[test]
    fn a_call_that_disagrees_with_the_programs_group_is_refused() {
        type Edit = fn(&mut crate::CheckedRecursiveInvocationTemplateV1);
        let rename: Edit = |call| call.recursion_group = "meta:fixture::elsewhere".to_string();
        let keep: Edit = |_| {};
        let no_group =
            "checked recursive invocation names a recursion group the program does not have";
        let rows: [(&str, &[&str], Edit, &[&str], &str); 5] = [
            ("group renamed, called by the other member", &[B, A], rename, &[A, B], no_group),
            ("group renamed, called by itself", &[A], rename, &[A], no_group),
            (
                "callee left out of the record",
                &[B, A],
                keep,
                &[B],
                "checked recursive invocation's callee is not a recursive member of its own \
                 recursion group",
            ),
            (
                "index",
                &[B, A],
                |call| call.scc_index = 7,
                &[A, B],
                "checked recursion group disagrees about its scc index",
            ),
            (
                "admission",
                &[B, A],
                |call| call.admission = 9,
                &[A, B],
                "checked recursion group disagrees about its admission",
            ),
        ];
        for (label, callers, edit, members, reason) in rows {
            let exact = plan_of_calls_to_a(callers);
            assert_eq!(load(&exact, &[A, B]).unwrap(), Some(exact.clone()), "{label}: unaltered");
            assert_eq!(
                load(&edited(exact, edit), members).unwrap_err(),
                unsupported(
                    LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    reason
                ),
                "{label}"
            );
        }
    }
}

pub(super) fn collect_checked_subcontinuation_frames(
    expr: &RuntimeExpr,
    frames: &mut BTreeMap<u64, u64>,
) -> Result<(), CraneliftBackendError> {
    match expr {
        RuntimeExpr::CheckedSubcontinuationFrame { frame_id, body } => {
            let RuntimeExpr::ComputationalMatch { cases, default, .. } = body.as_ref() else {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "checked subcontinuation marker does not wrap a computational frame",
                ));
            };
            let fingerprint =
                crate::compiler_private_computational_match_frame_fingerprint(cases, default);
            if frames.insert(*frame_id, fingerprint).is_some() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "Runtime IR repeats a checked subcontinuation frame marker",
                ));
            }
            collect_checked_subcontinuation_frames(body, frames)
        }
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. }
        | RuntimeExpr::Project { record: body, .. }
        | RuntimeExpr::Closure { body, .. } => collect_checked_subcontinuation_frames(body, frames),
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            for capture in captures {
                collect_checked_subcontinuation_frames(capture, frames)?;
            }
            collect_checked_subcontinuation_frames(body, frames)
        }
        RuntimeExpr::Let { value, body } => {
            collect_checked_subcontinuation_frames(value, frames)?;
            collect_checked_subcontinuation_frames(body, frames)
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            collect_checked_subcontinuation_frames(scrutinee, frames)?;
            collect_checked_subcontinuation_frames(then_expr, frames)?;
            collect_checked_subcontinuation_frames(else_expr, frames)
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            for arg in args {
                collect_checked_subcontinuation_frames(arg, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            collect_checked_subcontinuation_frames(scrutinee, frames)?;
            for case in cases {
                collect_checked_subcontinuation_frames(&case.body, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            collect_checked_subcontinuation_frames(scrutinee, frames)?;
            for case in cases {
                collect_checked_subcontinuation_frames(&case.body, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::Record { fields } => {
            for (_, value) in fields {
                collect_checked_subcontinuation_frames(value, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::Call { callee, args } => {
            collect_checked_subcontinuation_frames(callee, frames)?;
            for arg in args {
                collect_checked_subcontinuation_frames(arg, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::Effect {
            capability, args, ..
        } => {
            if let Some(capability) = capability {
                collect_checked_subcontinuation_frames(&capability.value, frames)?;
            }
            for arg in args {
                collect_checked_subcontinuation_frames(arg, frames)?;
            }
            Ok(())
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => Ok(()),
    }
}

#[derive(Default)]
pub(super) struct CheckedOrientedMarkerSets {
    pub(super) recursive_calls: BTreeMap<(u64, Vec<u64>), BTreeSet<Vec<u64>>>,
    pub(super) computational_ih_slots: BTreeMap<(u64, Vec<u64>), BTreeSet<Vec<u64>>>,
    pub(super) computational_ih_calls: BTreeMap<(u64, Vec<u64>), BTreeSet<Vec<u64>>>,
}

impl CheckedOrientedMarkerSets {
    fn extend_from(&mut self, other: &Self) {
        for (key, paths) in &other.recursive_calls {
            self.recursive_calls
                .entry(key.clone())
                .or_default()
                .extend(paths.iter().cloned());
        }
        for (key, paths) in &other.computational_ih_slots {
            self.computational_ih_slots
                .entry(key.clone())
                .or_default()
                .extend(paths.iter().cloned());
        }
        for (key, paths) in &other.computational_ih_calls {
            self.computational_ih_calls
                .entry(key.clone())
                .or_default()
                .extend(paths.iter().cloned());
        }
    }
}

pub(super) fn collect_checked_oriented_markers(
    expr: &RuntimeExpr,
    markers: &mut CheckedOrientedMarkerSets,
    root: &str,
    runtime_path: &mut Vec<u64>,
) -> Result<(), CraneliftBackendError> {
    match expr {
        RuntimeExpr::CheckedRecursiveInvocation {
            call_template_id,
            checked_occurrence_path,
            body,
        } => {
            if !markers
                .recursive_calls
                .entry((*call_template_id, checked_occurrence_path.clone()))
                .or_default()
                .insert(runtime_path.clone())
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    format!(
                        "Runtime IR root {root} repeats checked recursive-call marker {call_template_id} at the same structural path {runtime_path:?}"
                    ),
                ));
            }
            collect_checked_oriented_child(body, markers, root, runtime_path, 0)
        }
        RuntimeExpr::CheckedComputationalIHSlots {
            slot_template_ids,
            checked_occurrence_paths,
            body,
        } => {
            if slot_template_ids.len() != checked_occurrence_paths.len() {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    "computational IH slot marker identity/location arity differs",
                ));
            }
            for (slot_template_id, checked_occurrence_path) in
                slot_template_ids.iter().zip(checked_occurrence_paths)
            {
                if !markers
                    .computational_ih_slots
                    .entry((*slot_template_id, checked_occurrence_path.clone()))
                    .or_default()
                    .insert(runtime_path.clone())
                {
                    return Err(unsupported(LoweringCause::PlannerInvariant,
                        "OrientedSubcontinuationPlanV1",
                        format!(
                            "Runtime IR root {root} repeats checked computational-IH slot marker {slot_template_id} at the same structural path {runtime_path:?}"
                        ),
                    ));
                }
            }
            collect_checked_oriented_child(body, markers, root, runtime_path, 0)
        }
        RuntimeExpr::CheckedComputationalIHInvocation {
            call_template_id,
            checked_occurrence_path,
            body,
            ..
        } => {
            if !markers
                .computational_ih_calls
                .entry((*call_template_id, checked_occurrence_path.clone()))
                .or_default()
                .insert(runtime_path.clone())
            {
                return Err(unsupported(LoweringCause::PlannerInvariant,
                    "OrientedSubcontinuationPlanV1",
                    format!(
                        "Runtime IR root {root} repeats checked computational-IH call marker {call_template_id} at the same structural path {runtime_path:?}"
                    ),
                ));
            }
            collect_checked_oriented_child(body, markers, root, runtime_path, 0)
        }
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. } => {
            collect_checked_oriented_child(body, markers, root, runtime_path, 0)
        }
        RuntimeExpr::Project { record, .. } => {
            collect_checked_oriented_child(record, markers, root, runtime_path, 1)
        }
        RuntimeExpr::Closure { body, .. } => {
            collect_checked_oriented_child(body, markers, root, runtime_path, 2)
        }
        RuntimeExpr::LexicalClosure { captures, body, .. } => {
            for (index, capture) in captures.iter().enumerate() {
                collect_checked_oriented_child(
                    capture,
                    markers,
                    root,
                    runtime_path,
                    10 + index as u64,
                )?;
            }
            collect_checked_oriented_child(body, markers, root, runtime_path, 3)
        }
        RuntimeExpr::Let { value, body } => {
            collect_checked_oriented_child(value, markers, root, runtime_path, 0)?;
            collect_checked_oriented_child(body, markers, root, runtime_path, 1)
        }
        RuntimeExpr::If {
            scrutinee,
            then_expr,
            else_expr,
        } => {
            collect_checked_oriented_child(scrutinee, markers, root, runtime_path, 0)?;
            collect_checked_oriented_child(then_expr, markers, root, runtime_path, 1)?;
            collect_checked_oriented_child(else_expr, markers, root, runtime_path, 2)
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            for (index, arg) in args.iter().enumerate() {
                collect_checked_oriented_child(arg, markers, root, runtime_path, index as u64)?;
            }
            Ok(())
        }
        RuntimeExpr::Match {
            scrutinee, cases, ..
        } => {
            collect_checked_oriented_child(scrutinee, markers, root, runtime_path, 0)?;
            for (index, case) in cases.iter().enumerate() {
                collect_checked_oriented_child(
                    &case.body,
                    markers,
                    root,
                    runtime_path,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            collect_checked_oriented_child(scrutinee, markers, root, runtime_path, 0)?;
            for (index, case) in cases.iter().enumerate() {
                collect_checked_oriented_child(
                    &case.body,
                    markers,
                    root,
                    runtime_path,
                    1 + index as u64,
                )?;
            }
            Ok(())
        }
        RuntimeExpr::Record { fields } => {
            for (index, (_, value)) in fields.iter().enumerate() {
                collect_checked_oriented_child(value, markers, root, runtime_path, index as u64)?;
            }
            Ok(())
        }
        RuntimeExpr::Call { callee, args } => {
            collect_checked_oriented_child(callee, markers, root, runtime_path, 0)?;
            for (index, arg) in args.iter().enumerate() {
                collect_checked_oriented_child(arg, markers, root, runtime_path, 1 + index as u64)?;
            }
            Ok(())
        }
        RuntimeExpr::Effect {
            capability, args, ..
        } => {
            if let Some(capability) = capability {
                collect_checked_oriented_child(&capability.value, markers, root, runtime_path, 0)?;
            }
            for (index, arg) in args.iter().enumerate() {
                collect_checked_oriented_child(arg, markers, root, runtime_path, 1 + index as u64)?;
            }
            Ok(())
        }
        RuntimeExpr::Value(_)
        | RuntimeExpr::Var(_)
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. }
        | RuntimeExpr::Trap(_) => Ok(()),
    }
}

fn collect_checked_oriented_child(
    expr: &RuntimeExpr,
    markers: &mut CheckedOrientedMarkerSets,
    root: &str,
    runtime_path: &mut Vec<u64>,
    edge: u64,
) -> Result<(), CraneliftBackendError> {
    runtime_path.push(edge);
    let result = collect_checked_oriented_markers(expr, markers, root, runtime_path);
    runtime_path.pop();
    result
}

fn planned_marker_locations_for_declaration(
    plan: &crate::OrientedSubcontinuationPlanV1,
    declaration: &str,
) -> CheckedOrientedMarkerSets {
    let mut expected = CheckedOrientedMarkerSets::default();
    for call in &plan.recursive_calls {
        if call.declaration == declaration {
            expected.recursive_calls.insert(
                (call.call_template_id, call.checked_occurrence_path.clone()),
                call.runtime_marker_locations
                    .iter()
                    .map(|location| location.runtime_path.clone())
                    .collect(),
            );
        }
    }
    for slot in &plan.computational_ih_slots {
        if slot.declaration == declaration {
            expected.computational_ih_slots.insert(
                (slot.slot_template_id, slot.checked_occurrence_path.clone()),
                slot.runtime_marker_locations
                    .iter()
                    .map(|location| location.runtime_path.clone())
                    .collect(),
            );
        }
    }
    for call in &plan.computational_ih_calls {
        if call.declaration == declaration {
            expected.computational_ih_calls.insert(
                (call.call_template_id, call.checked_occurrence_path.clone()),
                call.runtime_marker_locations
                    .iter()
                    .map(|location| location.runtime_path.clone())
                    .collect(),
            );
        }
    }
    expected
}

fn require_exact_marker_locations(
    declaration: &str,
    actual: &CheckedOrientedMarkerSets,
    expected: &CheckedOrientedMarkerSets,
) -> Result<(), CraneliftBackendError> {
    if actual.recursive_calls != expected.recursive_calls {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            format!(
                "checked recursive-call Runtime occurrences differ in declaration {declaration}"
            ),
        ));
    }
    if actual.computational_ih_slots != expected.computational_ih_slots {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            format!(
                "checked computational-IH slot Runtime occurrences differ in declaration {declaration}"
            ),
        ));
    }
    if actual.computational_ih_calls != expected.computational_ih_calls {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            format!(
                "checked computational-IH call Runtime occurrences differ in declaration {declaration}"
            ),
        ));
    }
    Ok(())
}

pub(super) fn validate_oriented_subcontinuation_transport(
    expr: &RuntimeExpr,
    declarations: &BTreeMap<&str, &RuntimeDeclaration>,
    plan: Option<&crate::OrientedSubcontinuationPlanV1>,
) -> Result<(), CraneliftBackendError> {
    let mut markers = BTreeMap::new();
    let mut entry_nonframe_markers = CheckedOrientedMarkerSets::default();
    let mut nonframe_markers = CheckedOrientedMarkerSets::default();
    let mut declaration_nonframe_markers = Vec::new();
    collect_checked_subcontinuation_frames(expr, &mut markers)?;
    collect_checked_oriented_markers(
        expr,
        &mut entry_nonframe_markers,
        "<entry>",
        &mut Vec::new(),
    )?;
    nonframe_markers.extend_from(&entry_nonframe_markers);
    for (symbol, declaration) in declarations.iter() {
        if let RuntimeDeclarationKind::Transparent { body } = &declaration.kind {
            collect_checked_subcontinuation_frames(body, &mut markers)?;
            let mut declaration_markers = CheckedOrientedMarkerSets::default();
            collect_checked_oriented_markers(
                body,
                &mut declaration_markers,
                symbol,
                &mut Vec::new(),
            )?;
            nonframe_markers.extend_from(&declaration_markers);
            declaration_nonframe_markers.push((*symbol, declaration_markers));
        }
    }
    let markers_are_empty = markers.is_empty()
        && nonframe_markers.recursive_calls.is_empty()
        && nonframe_markers.computational_ih_slots.is_empty()
        && nonframe_markers.computational_ih_calls.is_empty();
    match (markers_are_empty, plan) {
        (true, None) => return Ok(()),
        (false, None) => {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "checked subcontinuation markers have no checked plan metadata",
            ));
        }
        (true, Some(plan))
            if plan.frames.is_empty()
                && plan.recursive_calls.is_empty()
                && plan.computational_ih_slots.is_empty()
                && plan.computational_ih_calls.is_empty() =>
        {
            return Ok(())
        }
        (true, Some(_)) => {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "checked plan has no Runtime frame markers",
            ));
        }
        (false, Some(_)) => {}
    }
    let plan = plan.expect("nonempty marker set has a plan");
    plan.validate()
        .map_err(|reason| unsupported(LoweringCause::PlannerInvariant, "OrientedSubcontinuationPlanV1", reason))?;
    if !entry_nonframe_markers.recursive_calls.is_empty()
        || !entry_nonframe_markers.computational_ih_slots.is_empty()
        || !entry_nonframe_markers.computational_ih_calls.is_empty()
    {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            "checked recursive/IH marker escaped its declaration into the entry expression",
        ));
    }
    for (declaration, markers) in &declaration_nonframe_markers {
        let expected = planned_marker_locations_for_declaration(plan, declaration);
        require_exact_marker_locations(declaration, markers, &expected)?;
    }
    if markers.len() != plan.frames.len() {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            "checked plan and Runtime marker sets differ",
        ));
    }
    for frame in &plan.frames {
        let Some(fingerprint) = markers.remove(&frame.frame_id) else {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "checked plan frame marker is missing or transplanted",
            ));
        };
        if fingerprint != frame.runtime_frame_fingerprint {
            return Err(unsupported(LoweringCause::PlannerInvariant,
                "OrientedSubcontinuationPlanV1",
                "checked plan frame fingerprint is stale",
            ));
        }
    }
    if !markers.is_empty() {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            "Runtime frame marker has no checked plan entry",
        ));
    }
    let plan_recursive_calls = plan
        .recursive_calls
        .iter()
        .map(|call| (call.call_template_id, call.checked_occurrence_path.clone()))
        .collect::<BTreeSet<_>>();
    let plan_ih_slots = plan
        .computational_ih_slots
        .iter()
        .map(|slot| (slot.slot_template_id, slot.checked_occurrence_path.clone()))
        .collect::<BTreeSet<_>>();
    let plan_ih_calls = plan
        .computational_ih_calls
        .iter()
        .map(|call| (call.call_template_id, call.checked_occurrence_path.clone()))
        .collect::<BTreeSet<_>>();
    let runtime_recursive_calls = nonframe_markers
        .recursive_calls
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    let runtime_ih_slots = nonframe_markers
        .computational_ih_slots
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    let runtime_ih_calls = nonframe_markers
        .computational_ih_calls
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    if runtime_recursive_calls != plan_recursive_calls
        || runtime_ih_slots != plan_ih_slots
        || runtime_ih_calls != plan_ih_calls
    {
        return Err(unsupported(LoweringCause::PlannerInvariant,
            "OrientedSubcontinuationPlanV1",
            "checked plan and Runtime recursive/IH marker sets differ",
        ));
    }
    Ok(())
}
