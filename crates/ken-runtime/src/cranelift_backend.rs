//! Cranelift backend for the runtime IR seed.
//!
//! This module deliberately keeps the native boundary narrow. Cranelift code
//! returns scalar `i64` values directly and aggregate observations through an
//! opaque token table decoded by this Rust layer. Native addresses, object
//! layout, allocation order, ABI details, and Cranelift internals never become
//! Ken-observable meaning.
//!
//! This file holds no test material — that lives in the two gated child
//! modules below. What remains is facade surface (module declarations and
//! re-exports) plus the two inherent `impl` blocks at the foot of the file,
//! which are production code on `surface`'s own types and are reached from
//! `artifact::api`.
//!
//! # Test-only helpers are not public production API
//!
//! `emit_process_entrypoint_object_with_cranelift` is a test-only helper, and
//! that it is not reachable from outside this crate is asserted by
//! `ken-cli/tests/px4b_native_production.rs`, in
//! `naked_process_ir_helpers_are_not_public_production_api`. That test asks
//! the *compiler* the question, by compiling probe snippets against this
//! crate's built rlib; a source-text assertion on the declaration would only
//! test its spelling and would break on every relocation.
//!
//! Both reachable paths are covered there. `lib.rs` re-exports this module
//! with a `pub use cranelift_backend::*`, so a widened item would surface at
//! the crate root as well as under the module path, and a check on one path
//! alone would miss the other:
//!
//! ```text
//! use ken_runtime::cranelift_backend::emit_process_entrypoint_object_with_cranelift as _;   // must not compile
//! use ken_runtime::emit_process_entrypoint_object_with_cranelift as _;                      // must not compile
//! use ken_runtime::cranelift_backend::emit_runtime_ir_object_with_cranelift as _;           // positive control
//! ```
//!
//! These fences are `text` on purpose: they remain illustrations and do not
//! appear in CI's workspace doctest population. The executable form lives in
//! the test named above, which runs in the sharded lane.

use std::collections::{BTreeMap, BTreeSet};

use crate::RuntimeProgram;

pub(crate) mod artifact;
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub use artifact::{
    with_scalar_join_feedback_attempts, without_join_foresight, ScalarJoinFeedbackObservation,
};
pub(crate) mod compiled;
mod grafted_spine_control_graph;
mod lowering;
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub use lowering::units::{with_template_only_override_observations, TemplateOnlyOverrideObservation};
pub(crate) mod planning;
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub use planning::{with_planning_work, PlanningWork};

#[cfg(feature = "px8-ds-test-support")]
pub use planning::with_forced_carrier_match_joins;
pub(crate) mod surface;

#[cfg(test)]
mod test_objects;
#[cfg(test)]
mod test_support;

// The facade preserves the exact pre-existing `ken_runtime::<name>` surface.
// Re-exporting an already-exported name at its established visibility does not
// widen it.
pub(crate) use artifact::api::{
    emit_bound_process_program_object_with_cranelift, emit_library_export_object_with_cranelift,
    emit_runtime_ir_object_with_authority,
    run_process_expr_with_cranelift, run_runtime_ir_report_with_authority,
};
// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — the synthetic compilation
// entrypoints. ⛔ `#[cfg(test)]`, so these names do not exist in a production
// build and no production path can reach lowering through them.
pub use artifact::api::{
    emit_runtime_ir_object_with_cranelift, reject_program_blockers,
    run_example_with_interpreter_observation, run_example_with_seed_observation,
    run_ken_checked_proof_erasure_example_with_interpreter_observation, run_nc6_seed_examples,
    run_nc8_validated_seed_examples, run_runtime_ir_report_with_cranelift,
    run_validated_example_with_interpreter_observation,
};
#[cfg(test)]
pub(crate) use artifact::api::{
    emit_synthetic_runtime_ir_object_with_cranelift, run_synthetic_runtime_ir_report_with_cranelift,
};

// `with_px8ds_retired_flat_order` is bare `pub` and reached cross-CRATE as
// `ken_runtime::with_px8ds_retired_flat_order` through `lib.rs:39`. Moving it
// into the private `lowering` module severs that path, and neither
// `-p ken-runtime` build config can observe the break — only the consumer can.
#[cfg(feature = "px8-ds-test-support")]
pub use lowering::joins::with_owner_vis_join_consumed;
#[cfg(feature = "px8-ds-test-support")]
pub use lowering::units::{
    result_contract_layer_mutation_is_exact, retained_unit_call_target_mutation_is_exact,
    static_response_caller_retarget_mutation_is_exact,
    static_response_owner_body_mutation_is_exact, with_capturing_worker_definition_observations,
    with_context_transfer_settlement_observations, with_generated_result_path_proof_mutation,
    with_pending_vis_nonmember_mutation, with_relay_owner_coverage_refusal_observations,
    with_result_contract_layer_mutation, with_retained_unit_call_target_mutation,
    with_rt_seed_response_metadata_observations, with_static_response_caller_retarget_mutation,
    with_static_response_owner_body_mutation, CapturingWorkerDefinitionObservation,
    ContextTransferSettlementObservation, GeneratedResultPathProofMutation,
    PendingVisNonmemberMutation, RelayOwnerCoverageRefusalObservation, ResultContractLayerMutation,
    RetainedUnitCallTargetMutation, StaticResponseCallerRetargetMutation,
    StaticResponseOwnerBodyMutation,
};
#[cfg(feature = "casl-closure-argument-lexical-shift")]
pub use lowering::with_closure_argument_lexical_index_shift;
#[cfg(feature = "px8-ds-test-support")]
pub use lowering::{
    with_residual_lowering_counters, ResidualLoweringCounters,
    with_labelled_dispatch_observations, LabelledDispatchObservation,
    with_settlement_footprint_sequence, SettlementFootprintEvent,
    with_recursive_residual_match_guard_observations,
    with_plain_native_unit_ir_observations,
    with_transfer_helper_observations, TransferHelperObservation,
    with_self_tail_call_observations, SelfTailCallObservation,
    with_tail_call_cycle_observations, CycleCallObservation, TailCallCycleObservation,
    with_kept_loop_call_observations,
    with_frame_slot_observations, FrameSlotObservation,
    RecursiveResidualMatchGuardMutation, RecursiveResidualMatchGuardObservation,
    checked_ih_direct_application_mutation_is_exact,
    composed_return_ret_sink_mutation_is_exact,
    with_checked_ih_direct_application_mutation,
    with_checked_ih_fresh_result_route_emission_observations,
    with_carried_binder_field_observation, CarriedBinderFieldObservation, CarriedBinderFieldSite,
    with_composed_return_ret_assessments, with_composed_return_ret_sink_mutation,
    with_px8ds_retired_flat_order,
    CheckedIhDirectApplicationMutation, CheckedIhDirectApplicationObservation,
    CheckedIhFreshResultRouteEmissionObservation, CheckedIhFreshResultRouteObservationMutation,
    CheckedIhFreshResultRoutePairingLeg, ComposedReturnRetSinkMutation,
    ComposedReturnRetSinkObservation,
};
#[cfg(feature = "px8-ds-test-support")]
pub use grafted_spine_control_graph::{
    with_grafted_spine_validation_mutation, GraftedSpineActualLoweringObservation,
    GraftedSpineObservedTerminal, GraftedSpineValidationMutation,
    GraftedSpineValidationObservation,
};

#[cfg(feature = "px8-ds-test-support")]
pub use lowering::source::{
    checked_ih_generated_entry_capsule_mutation_is_exact,
    with_checked_ih_generated_entry_capsule_mutation,
    CheckedIhGeneratedEntryCapsuleMutation,
};

// `RT-MATCH-RECURSOR-CONSUMERS` 4a: the cross-crate census surface, reached as
// `ken_runtime::{with_match_recursor_census, MatchRecursorCensusRow}` through
// `lib.rs`. Same reachability caveat as the item above -- only a consumer can
// observe a break in this path, so the `ken-cli`/`ken-verify`/`ken-elaborator`
// census suites are what keep it honest.
// `RT-CAPTURE-PROJECTION-GROW` `D1` — the worker-prefix deferral ledger.
#[cfg(feature = "px8-ds-test-support")]
pub use planning::{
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
pub use lowering::{
    with_pending_vis_caller_payload_observations, with_pending_vis_owner_frame_observations,
    with_returned_vis_capture_observations, PendingVisCallerPayloadObservation,
    PendingVisOwnerFrameObservation, ReturnedVisCaptureObservation,
};
#[cfg(feature = "px8-ds-test-support")]
pub use lowering::calls::with_placeholder_nonowner_target_mutation;

#[cfg(feature = "px8-ds-test-support")]
pub use lowering::core::{
    dropped_bracket_return_clauses, handler_owned_deferred_response_mutation_is_exact,
    with_branched_scrutinee_unit_body_match_branch_entry_suppressed,
    with_branched_scrutinee_unit_body_route1, with_handler_owned_deferred_response_mutation,
    with_match_recursor_census, with_exit_code_case_of_case_route_count,
    with_detached_result_seat_refusals, DetachedResultSeatRefusalObservation,
    with_producer_alternative_answer_observations, ProducerAlternativeAnswerObservation,
    BranchedScrutineeUnitBodyRoute1, HandlerOwnedDeferredResponseMutation,
    MatchRecursorCensusRow,
};

// `RT-4B-OBSERVATION-FEATURE-GATE`: the existing D2f observer, reachable by
// governed cross-crate controls only when its isolated default-off feature is
// enabled. These items are doc-hidden and explicitly unsupported as production
// API at their declarations.
#[cfg(feature = "r3-4b-observation")]
pub use lowering::core::{
    d2f_gate_observation_scope, D2fGateArrival, D2fGateObservationScope,
};

// `RT-DYNAMIC-ARM-SCALAR-MERGE` `c2`: the real D5 package control's isolated,
// default-off view of general scalar-merge decisions. The declarations are
// doc-hidden and explicitly unsupported as production API.
//
// Keep this compiled-feature fact adjacent to the feature-gated re-export it
// mirrors: one `ken-runtime` feature resolution feeds both predicates here.
// Moving either into another crate would reopen cross-crate feature-resolution
// drift.
/// Whether this `ken-runtime` build includes the D5 observation entry point.
///
/// This fact stays available in both configurations so cross-crate controls
/// can detect dependency feature unification without widening the gated
/// observation facade.
#[doc(hidden)]
pub const DASM_C2_OBSERVATION_COMPILED: bool = cfg!(feature = "dasm-c2-observation");

#[cfg(feature = "dasm-c2-observation")]
pub use lowering::joins::{
    dasm_c2_scalar_merge_observation_scope, DasmC2ScalarMergeObservation,
    DasmC2ScalarMergeObservationScope,
};

#[cfg(feature = "checked-ih-realization-observation")]
pub use lowering::{
    checked_ih_realization_observation_scope, CheckedIhMatchRefusalSite,
    CheckedIhRealizationObservation, CheckedIhRealizationObservationScope,
};

// `RT-MATCH-RECURSOR-CONSUMERS` 4a.1: the child-process transport of that same
// recorder, and the one item in this pair that is deliberately NOT gated.
//
// The gate is on this crate's feature and the call site is in `ken-cli`'s
// binary, which has no feature of its own to test -- it receives
// `px8-ds-test-support` only through a `[dev-dependencies]` edge, which enables
// the feature on this crate's unit without defining any `cfg` visible to
// `ken-cli`'s sources. A gated re-export would leave the call site unwritable in
// the default build. The behaviour, not the item, is what the feature gates:
// with it off the function is a direct call to its argument.
pub use lowering::core::with_child_match_recursor_census;

// ⛔ This list is DERIVED, not authored: it is exactly the set of module-level
// bare-`pub` items in `surface.rs`, enumerated mechanically and checked for set
// equality in BOTH directions. A name dropped here vanishes from
// `ken_runtime::*` via `lib.rs:39` and can still compile green across the whole
// workspace — most of these names have no in-repo consumer at all, so the
// compiler is not a net for this edit. `NativeSeedEnvironment::{empty,
// nc5_seed, insert}` are impl METHODS, not module items, and correctly do not
// appear.
//
// `backend_module` is listed separately because a glob re-exports
// restricted-visibility items too: it is `pub(crate)` in `surface`, so
// enumerating only bare-`pub` declarations silently drops it.
// `native_int_clif.rs:14`, a SIBLING of this module, imports it as
// `crate::cranelift_backend::backend_module` — the compiler caught that one
// only because it happens to have an in-crate consumer, which is luck, not a
// net.
pub(crate) use surface::backend_module;
pub use surface::{
    BackendFailure, CraneliftBackendError, CraneliftObjectArtifact, CraneliftRunReport,
    InterpreterOracleObservation, NativeArtifactIdentity, NativeDifferentialReport,
    NativeDifferentialStage, NativeDifferentialVerdict, NativeEvidenceFact, NativeFidelity,
    NativeRunEvidence, NativeRuntimeIrComparisonReport, NativeRuntimeIrComparisonVerdict,
    LoweringCause, NativeSeedEnvironment, NativeToolchainReport, NativeTrustReport,
    UnsupportedLowering, ValidatedNativeRunError,
};

// Test-only facade surface. These re-exports carry names to consumers OUTSIDE
// this module — `object_linker_packaging`, a crate-root sibling, reaches every
// one of them — so they are surface, not test content, and they cannot move
// into the gated child modules that declare them.
//
// ⛔ The `#[cfg(test)]` gate is deliberate, not an artifact to clean up. The
// build asymmetry here is bidirectional: an UNGATED `use` warns as unused in
// the library build, and deleting it breaks the test build. Neither
// configuration's diagnostics are authority on their own, so the decision is
// taken over the INTERSECTION of both — gate rather than choose a side.
#[cfg(test)]
pub(crate) use lowering::{
    scale_b_record_boundary_value, scale_b_record_native_int, CarriedComputationalLoopEdge,
    CarriedLoopEdgeClassification, NativeIntLoweringMutation, PlannedTrapSeat,
    Px8trTrapProvenanceEvent,
    SelectedTicketGateMutation, with_selected_ticket_gate_mutation,
    NATIVE_INT_LOWERING_MUTATION,
};
#[cfg(test)]
pub(crate) use test_objects::{
    emit_process_entrypoint_object_with_cranelift, emit_px8tr_nested_post_effect_object,
};
// `Px8trNestedRouteObject` was nameable at `crate::cranelift_backend::
// Px8trNestedRouteObject` before the move. Spelling the declaration
// `pub(crate)` at its new home does NOT preserve that reach, because the module
// holding it is private — the type surface would narrow even though the
// visibility keyword is unchanged. This re-export preserves the pre-existing
// path. It is kept separate from the block above so the `allow` covers only
// this one intentionally path-preserving import: the absence of a named
// consumer today is evidence that nothing currently reaches it, not authority
// to remove the way anything could.
#[cfg(test)]
#[allow(unused_imports)] // Preserve the pre-existing nameable crate-private type path.
pub(crate) use test_objects::Px8trNestedRouteObject;

impl NativeArtifactIdentity {
    fn from_program(program: &RuntimeProgram) -> Self {
        Self {
            package_identity: program.package_identity.clone(),
            core_semantic_hash: program.core_semantic_hash,
            runtime_artifact_hash: program.artifact_hash,
        }
    }
}

impl NativeRunEvidence {
    fn seed_example() -> Self {
        let mut evidence = Self::default();
        evidence.unavailable.insert(
            "package/core/runtime artifact identity unavailable for standalone seed example"
                .to_string(),
        );
        evidence.evidence_sources.insert(
            "backend".to_string(),
            "compiled Cranelift JIT run".to_string(),
        );
        evidence
    }

    fn from_program(program: &RuntimeProgram) -> Self {
        let mut evidence = Self {
            package_identity: Some(program.package_identity.clone()),
            core_semantic_hash: Some(program.core_semantic_hash),
            runtime_artifact_hash: Some(program.artifact_hash),
            evidence_sources: BTreeMap::new(),
            unavailable: BTreeSet::new(),
        };
        evidence.evidence_sources.insert(
            "package_identity".to_string(),
            "RuntimeProgram.package_identity from the exact runtime artifact".to_string(),
        );
        evidence.evidence_sources.insert(
            "core_semantic_hash".to_string(),
            "RuntimeProgram.core_semantic_hash from the exact runtime artifact".to_string(),
        );
        evidence.evidence_sources.insert(
            "runtime_artifact_hash".to_string(),
            "RuntimeProgram.artifact_hash from the exact runtime artifact".to_string(),
        );
        evidence.evidence_sources.insert(
            "backend".to_string(),
            "compiled Cranelift JIT run".to_string(),
        );
        evidence
    }
}
