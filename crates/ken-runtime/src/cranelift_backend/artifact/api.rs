//! Outward runners, preflight, differential/report orchestration, and the
//! object-emission entrypoints (RT-SPLIT §10.1/§10.2).
//!
//! Moved verbatim from `cranelift_backend.rs` in slice 6. §10.5 cuts
//! `artifact::api` BEFORE the artifact internals: these callers must be
//! descendants of `artifact` before its private operations move down, or the
//! move would need transitional widenings merely so the residual parent could
//! reach into its child. They consume the still-residual operations through
//! `super::…`; when slice 7 moves those declarations into `artifact/mod.rs`
//! the scaffold imports disappear and THIS FILE DOES NOT CHANGE.

#[cfg(test)]
mod tests;

use crate::cranelift_backend::surface::LoweringCause;
use std::collections::BTreeMap;

use cranelift_module::Linkage;

use crate::{
    KenCheckedProofErasureBoundaryReport, ProofErasureBoundaryWitnessError,
    ProofErasureBoundaryWitnessStage, RuntimeArtifactCertificate, RuntimeArtifactIdentity,
    RuntimeArtifactValidationError, RuntimeArtifactValidationReport, RuntimeDeclarationKind,
    RuntimeEffectBoundary, RuntimeExample, RuntimeExpr, RuntimeIrRunReport,
    RuntimeIrTargetIdentity, RuntimeLowerabilityStatus, RuntimeProgram, RuntimeValue, fnv1a_64,
    proof_erasure_boundary_facts_from_program, proof_erasure_witness_error,
    validate_supported_runtime_artifact_certificate,
};

// Owner-named sibling imports (§10.3: `artifact::api -> artifact, planning,
// surface`). Never through the facade.
use crate::cranelift_backend::lowering::core::{
    compile_program_expr_into_object_module, RootAdapter,
};
use crate::cranelift_backend::lowering::library_export::{argument_count, define_library_entry};
use crate::cranelift_backend::planning::{
    native_join_plan_for_program, oriented_subcontinuation_plan_for_program,
};
use crate::cranelift_backend::surface::{
    CraneliftBackendError, CraneliftObjectArtifact, CraneliftRunReport,
    InterpreterOracleObservation, NativeArtifactIdentity, NativeDifferentialReport,
    NativeDifferentialStage, NativeDifferentialVerdict, NativeEvidenceFact, NativeFidelity,
    NativeRunEvidence, NativeRuntimeIrComparisonReport, NativeRuntimeIrComparisonVerdict,
    NativeSeedEnvironment, NativeToolchainReport, NativeTrustReport, ValidatedNativeRunError,
    backend_module, unsupported,
};

// ⛔ TRANSITIONAL: these six still live in the residual parent and arrive in
// `artifact/mod.rs` in slice 7, at which point this import is DELETED and the
// rest of this file is untouched (§10.5).
use super::{
    compile_expr, compile_expr_with_declarations_and_process_input, compile_program_expr,
    compile_program_expr_object, compile_with_scalar_join_feedback, native_platform_target_name,
    new_object_module, program_admission,
};

pub fn run_nc6_seed_examples(
    program: &RuntimeProgram,
) -> Result<Vec<CraneliftRunReport>, CraneliftBackendError> {
    reject_program_blockers(program)?;
    let env =
        NativeSeedEnvironment::nc5_seed(crate::boundary_resource_profile::starter_smoke_profile());
    program
        .examples
        .iter()
        .map(|example| run_example_with_seed_observation(example, &env))
        .collect()
}
pub fn run_nc8_validated_seed_examples(
    program: &RuntimeProgram,
    certificate: &RuntimeArtifactCertificate,
) -> Result<Vec<CraneliftRunReport>, ValidatedNativeRunError> {
    let validation = validate_supported_runtime_artifact_certificate(program, certificate)?;
    // `D1b-role-c1`: admit FIRST, then the residual subset check. The order is
    // structural, not stylistic -- the residual check's permission is exactly
    // the set admission proved, so it cannot run before that proof exists.
    let admission = program_admission(program)?;
    reject_admitted_program_blockers(program, admission.compilation())?;
    let env =
        NativeSeedEnvironment::nc5_seed(crate::boundary_resource_profile::starter_smoke_profile());
    program
        .examples
        .iter()
        .map(|example| {
            let mut report = run_example_native(
                Some((program, admission.compilation())),
                example,
                &env,
                NativeFidelity::F0NativeExample,
                NativeRunEvidence::from_program(program),
                Some(validation.clone()),
                None,
            )?;
            if report.observation == example.observation {
                report.trust.fidelity = NativeFidelity::F1SeedObservationAgreement;
            }
            Ok(report)
        })
        .collect()
}
pub fn run_example_with_interpreter_observation(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
) -> NativeDifferentialReport {
    run_example_with_interpreter_observation_and_reports(program, example, env, oracle, None, None)
}
pub fn run_validated_example_with_interpreter_observation(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    certificate: &RuntimeArtifactCertificate,
) -> Result<NativeDifferentialReport, RuntimeArtifactValidationError> {
    let validation = validate_supported_runtime_artifact_certificate(program, certificate)?;
    Ok(run_example_with_interpreter_observation_and_validation(
        program,
        example,
        env,
        oracle,
        Some(validation),
    ))
}

/// Run a **synthetic** hand-built program through the validated differential
/// lane against an explicitly supplied authority.
///
/// ⛔ `#[cfg(test)]`; see `run_synthetic_runtime_ir_report_with_cranelift`.
#[cfg(test)]
pub(crate) fn run_synthetic_validated_example_with_interpreter_observation(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    certificate: &RuntimeArtifactCertificate,
    authority: &crate::NativeProcessSymbols,
) -> Result<NativeDifferentialReport, RuntimeArtifactValidationError> {
    let validation = validate_supported_runtime_artifact_certificate(program, certificate)?;
    Ok(run_example_with_interpreter_observation_with_authority(
        program,
        example,
        env,
        oracle,
        Some(validation),
        None,
        authority,
    ))
}
pub fn run_ken_checked_proof_erasure_example_with_interpreter_observation(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    proof_erasure_boundary: KenCheckedProofErasureBoundaryReport,
) -> Result<NativeDifferentialReport, ProofErasureBoundaryWitnessError> {
    let artifact = RuntimeArtifactIdentity::from_program(program);
    if proof_erasure_boundary.artifact != artifact {
        return Err(proof_erasure_witness_error(
            ProofErasureBoundaryWitnessStage::WitnessIdentity,
            "artifact_identity",
            format!(
                "Ken-checked proof-erasure report identity {:?} does not match RuntimeProgram identity {:?}",
                proof_erasure_boundary.artifact, artifact
            ),
        ));
    }
    let recomputed_facts = proof_erasure_boundary_facts_from_program(program);
    if let Some(lane) =
        proof_erasure_boundary_report_mismatch_lane(&proof_erasure_boundary, &recomputed_facts)
    {
        return Err(proof_erasure_witness_error(
            ProofErasureBoundaryWitnessStage::WitnessMismatch,
            lane,
            "Ken-checked proof-erasure report facts do not match the RuntimeProgram lanes",
        ));
    }

    Ok(run_example_with_interpreter_observation_and_reports(
        program,
        example,
        env,
        oracle,
        None,
        Some(proof_erasure_boundary),
    ))
}
/// Package-backed differential run. ⛔ Fails closed on the checked authority
/// **before** the example is lowered and before planning.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`: the refusal is reported at
/// `BoundaryPreflight` rather than `NativeLoweringOrExecution`, because the
/// authority is now resolved ahead of lowering rather than inside it. That is a
/// deliberate stage change, stated here because a reader of the report sees it.
pub fn run_runtime_ir_report_with_cranelift(
    program: &RuntimeProgram,
    run_report: RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
) -> NativeRuntimeIrComparisonReport {
    let admission = match program_admission(program) {
        Ok(admission) => admission,
        Err(err) => {
            return runtime_ir_comparison_error_report(
                NativeArtifactIdentity::from_program(program),
                run_report,
                err,
                NativeDifferentialStage::BoundaryPreflight,
            );
        }
    };
    run_runtime_ir_report_with_authority(program, run_report, env, admission.compilation())
}

/// Compile a **synthetic** hand-built program against an explicitly supplied
/// authority.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`. ⛔ `#[cfg(test)]` is the
/// boundary: this item does not exist in a production build, so no production
/// path can name it, and the `authority` argument is required so a caller
/// cannot omit it and inherit a default. Synthetic programs are entitled to
/// legacy spellings because their IR is minted in the `prelude::` namespace —
/// but they must **say so**, which is the whole point of this entrypoint.
#[cfg(test)]
pub(crate) fn run_synthetic_runtime_ir_report_with_cranelift(
    program: &RuntimeProgram,
    run_report: RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    authority: &crate::NativeProcessSymbols,
) -> NativeRuntimeIrComparisonReport {
    run_runtime_ir_report_with_authority(
        program,
        run_report,
        env,
        crate::synthetic_admitted_compilation(authority),
    )
}

/// The shared body. ⛔ Reachable only with an **already resolved** authority,
/// which arrives paired with the trust it was admitted on. The only production
/// producer of that pair is `program_admission`, which fails closed; the only
/// other is the `#[cfg(test)]` synthetic constructor.
pub(crate) fn run_runtime_ir_report_with_authority(
    program: &RuntimeProgram,
    run_report: RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> NativeRuntimeIrComparisonReport {
    let artifact = NativeArtifactIdentity::from_program(program);
    let example = match runtime_ir_report_example(program, &run_report) {
        Ok(example) => example,
        Err(err) => {
            return runtime_ir_comparison_error_report(
                artifact,
                run_report,
                err,
                NativeDifferentialStage::BoundaryPreflight,
            );
        }
    };

    if let Err(err) = reject_admitted_program_blockers(program, admitted) {
        return runtime_ir_comparison_error_report(
            artifact,
            run_report,
            err,
            NativeDifferentialStage::BoundaryPreflight,
        );
    }

    match run_example_native(
        Some((program, admitted)),
        example,
        env,
        NativeFidelity::F0NativeExample,
        NativeRunEvidence::from_program(program),
        None,
        None,
    ) {
        Ok(mut native) => {
            if native.observation == run_report.observation.observation {
                native.trust.fidelity = NativeFidelity::F1RuntimeIrEvaluatorAgreement;
                NativeRuntimeIrComparisonReport {
                    example: example.name.clone(),
                    artifact,
                    runtime_ir: run_report,
                    native: Some(native),
                    verdict: NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement {
                        stage: NativeDifferentialStage::RuntimeIrNativeCompare,
                    },
                    cause: None,
                }
            } else {
                NativeRuntimeIrComparisonReport {
                    example: example.name.clone(),
                    artifact,
                    verdict: NativeRuntimeIrComparisonVerdict::Mismatch {
                        stage: NativeDifferentialStage::RuntimeIrNativeCompare,
                        runtime_ir: run_report.observation.observation.clone(),
                        native: native.observation.clone(),
                    },
                    runtime_ir: run_report,
                    native: Some(native),
                    cause: Some(LoweringCause::Backend),
                }
            }
        }
        Err(err) => runtime_ir_comparison_error_report(
            artifact,
            run_report,
            err,
            NativeDifferentialStage::NativeLoweringOrExecution,
        ),
    }
}
/// Package-backed object emission. ⛔ Fails closed on the checked authority
/// before lowering. See `run_runtime_ir_report_with_cranelift`.
pub fn emit_runtime_ir_object_with_cranelift(
    program: &RuntimeProgram,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    entry_symbol: impl Into<String>,
) -> Result<CraneliftObjectArtifact, CraneliftBackendError> {
    let admission = program_admission(program)?;
    emit_runtime_ir_object_with_authority(
        program,
        run_report,
        env,
        entry_symbol,
        admission.compilation(),
    )
}

/// Emit an object for a **synthetic** hand-built program against an explicitly
/// supplied authority. ⛔ `#[cfg(test)]`; see
/// `run_synthetic_runtime_ir_report_with_cranelift`.
#[cfg(test)]
pub(crate) fn emit_synthetic_runtime_ir_object_with_cranelift(
    program: &RuntimeProgram,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    entry_symbol: impl Into<String>,
    authority: &crate::NativeProcessSymbols,
) -> Result<CraneliftObjectArtifact, CraneliftBackendError> {
    emit_runtime_ir_object_with_authority(
        program,
        run_report,
        env,
        entry_symbol,
        crate::synthetic_admitted_compilation(authority),
    )
}

/// The shared body. ⛔ See `run_runtime_ir_report_with_authority`.
pub(crate) fn emit_runtime_ir_object_with_authority(
    program: &RuntimeProgram,
    run_report: &RuntimeIrRunReport,
    env: &NativeSeedEnvironment,
    entry_symbol: impl Into<String>,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> Result<CraneliftObjectArtifact, CraneliftBackendError> {
    let entry_symbol = entry_symbol.into();
    let example = runtime_ir_report_example(program, run_report)?;
    reject_admitted_program_blockers(program, admitted)?;

    let compiled = compile_program_expr_object(
        program,
        &example.ir,
        env,
        &entry_symbol,
        admitted,
    )?;
    let verifier_passed = compiled.verifier_passed;
    // `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — the emitted object rests on
    // the assumptions admission validated, so the artifact must SAY so. Dropping
    // them here would ship an artifact whose own trust record understates what
    // it depends on.
    let assumptions = with_admitted_trust(compiled.assumptions.clone(), admitted);
    let unsupported = compiled.unsupported.clone();
    let trap_catalog = compiled.trap_catalog().to_vec();
    let object_bytes = compiled
        .module
        .finish()
        .emit()
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    let object_hash = fnv1a_64(&object_bytes);

    Ok(CraneliftObjectArtifact {
        example: example.name.clone(),
        entry_symbol,
        object_bytes,
        object_hash,
        platform_target: native_platform_target_name(),
        backend_name: "Cranelift object".to_string(),
        verifier_passed,
        trap_catalog,
        assumptions,
        unsupported,
    })
}
pub(crate) fn emit_bound_process_program_object_with_cranelift(
    program: &RuntimeProgram,
    entrypoint: &RuntimeExpr,
    symbols: &crate::NativeProcessSymbols,
    entry_symbol: impl Into<String>,
) -> Result<CraneliftObjectArtifact, CraneliftBackendError> {
    let entry_symbol = entry_symbol.into();
    reject_program_blockers(program)?;
    require_constructor_digests(symbols)?;
    let binder_ih_fields = crate::CheckedBinderIhFields::for_program(program);
    let native_join_plan = native_join_plan_for_program(program)?;
    let oriented_subcontinuation_plan = oriented_subcontinuation_plan_for_program(program)?;
    let mut source_exprs = BTreeMap::new();
    let compiled = compile_with_scalar_join_feedback(|forced, refused| {
        compile_program_expr_into_object_module(
            new_object_module("ken-runtime-bound-process-entrypoint")?,
            &entry_symbol,
            Linkage::Export,
            entrypoint,
            &NativeSeedEnvironment::empty(
                crate::boundary_resource_profile::starter_smoke_profile(),
            ),
            program
                .declarations
                .iter()
                .map(|declaration| (declaration.symbol.as_str(), declaration))
                .collect(),
            None,
            RootAdapter::Process(&program.erased_core.metadata.library_functions),
            symbols,
            &binder_ih_fields,
            native_join_plan.clone(),
            oriented_subcontinuation_plan.clone(),
            forced,
            refused,
            &mut source_exprs,
        )
    })?;
    let verifier_passed = compiled.verifier_passed;
    let assumptions = compiled.assumptions.clone();
    let unsupported = compiled.unsupported.clone();
    let trap_catalog = compiled.trap_catalog().to_vec();
    let object_bytes = compiled
        .module
        .finish()
        .emit()
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    let object_hash = fnv1a_64(&object_bytes);
    Ok(CraneliftObjectArtifact {
        example: "checked-native-program".to_string(),
        entry_symbol,
        object_bytes,
        object_hash,
        platform_target: native_platform_target_name(),
        backend_name: "Cranelift checked process object".to_string(),
        verifier_passed,
        trap_catalog,
        assumptions,
        unsupported,
    })
}
/// Objects that are linked together compare the numbers of their constructors, and
/// without the digests a number would be one object's own.
fn require_constructor_digests(
    symbols: &crate::NativeProcessSymbols,
) -> Result<(), CraneliftBackendError> {
    match symbols.constructor_digests {
        Some(_) => Ok(()),
        None => Err(unsupported(
            LoweringCause::Admission,
            "constructor-digests",
            "the program has no digests of its constructors' names",
        )),
    }
}
/// One export as one object. The export is called like any other declaration, so
/// the module differs from an executable's only above its root unit.
pub(crate) fn emit_library_export_object_with_cranelift(
    program: &RuntimeProgram,
    target: &str,
    native_name: &str,
    shape: &crate::LibraryExportShape,
) -> Result<Vec<u8>, CraneliftBackendError> {
    reject_program_blockers(program)?;
    let symbols = crate::native_authority_for_program(program).map_err(|error| {
        unsupported(LoweringCause::Admission, "checked-role-authority", error.to_string())
    })?;
    require_constructor_digests(&symbols)?;
    let call = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::DeclarationRef { symbol: target.to_string() }),
        args: (0..argument_count(shape)?).map(RuntimeExpr::Var).collect(),
    };
    let binder_ih_fields = crate::CheckedBinderIhFields::for_program(program);
    let native_join_plan = native_join_plan_for_program(program)?;
    let oriented_subcontinuation_plan = oriented_subcontinuation_plan_for_program(program)?;
    let seed_env =
        NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
    let mut source_exprs = BTreeMap::new();
    let mut compiled = compile_with_scalar_join_feedback(|forced, refused| {
        compile_program_expr_into_object_module(
            new_object_module(native_name)?,
            "ken_library_export",
            Linkage::Local,
            &call,
            &seed_env,
            program
                .declarations
                .iter()
                .map(|declaration| (declaration.symbol.as_str(), declaration))
                .collect(),
            None,
            RootAdapter::Library(shape, &program.erased_core.metadata.library_functions),
            &symbols,
            &binder_ih_fields,
            native_join_plan.clone(),
            oriented_subcontinuation_plan.clone(),
            forced,
            refused,
            &mut source_exprs,
        )
    })?;
    let entry = compiled.entry();
    define_library_entry(&mut compiled.module, native_name, entry)?;
    compiled
        .module
        .finish()
        .emit()
        .map_err(|error| backend_module(LoweringCause::Backend, error.to_string()))
}
fn proof_erasure_boundary_report_mismatch_lane(
    report: &KenCheckedProofErasureBoundaryReport,
    recomputed: &crate::ProofErasureBoundaryFacts,
) -> Option<&'static str> {
    if report.facts.runtime_declaration_targets != recomputed.runtime_declaration_targets {
        return Some("runtime_declaration_targets");
    }
    if report.facts.record_field_statuses != recomputed.record_field_statuses {
        return Some("record_field_statuses");
    }
    if report.facts.checked_core_record_field_statuses
        != recomputed.checked_core_record_field_statuses
    {
        return Some("checked_core_record_field_statuses");
    }
    if report.facts.lowerability != recomputed.lowerability {
        return Some("lowerability");
    }
    if report.facts.unsupported != recomputed.unsupported {
        return Some("unsupported");
    }
    if report.facts.obligations != recomputed.obligations {
        return Some("obligations");
    }
    if report.facts.obligation_metadata != recomputed.obligation_metadata {
        return Some("obligation_metadata");
    }
    if report.facts.assumptions != recomputed.assumptions {
        return Some("assumptions");
    }
    if report.facts.assumption_trust_metadata != recomputed.assumption_trust_metadata {
        return Some("assumption_trust_metadata");
    }
    if report.facts.trusted_base_delta != recomputed.trusted_base_delta {
        return Some("trusted_base_delta");
    }
    None
}
fn run_example_with_interpreter_observation_and_validation(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    artifact_validation: Option<RuntimeArtifactValidationReport>,
) -> NativeDifferentialReport {
    run_example_with_interpreter_observation_and_reports(
        program,
        example,
        env,
        oracle,
        artifact_validation,
        None,
    )
}
fn run_example_with_interpreter_observation_and_reports(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    artifact_validation: Option<RuntimeArtifactValidationReport>,
    ken_checked_proof_erasure_boundary: Option<KenCheckedProofErasureBoundaryReport>,
) -> NativeDifferentialReport {
    let artifact = NativeArtifactIdentity::from_program(program);

    if oracle.artifact != artifact {
        return oracle_identity_mismatch_report(example, artifact, oracle);
    }

    // `D1b-role-c1`, Architect ruling `evt_m763kh1qmez8`: admission runs BEFORE
    // the residual subset check, because that check's permission is exactly the
    // set admission proved. The oracle-identity guard still precedes both, so a
    // program refused by it is still refused for that reason.
    let admission = match program_admission(program) {
        Ok(admission) => admission,
        Err(err) => return differential_error_report(example, artifact, oracle, err, true),
    };

    if let Err(err) = reject_admitted_program_blockers(program, admission.compilation()) {
        return differential_error_report(example, artifact, oracle, err, true);
    }

    run_example_differential_with_authority(
        program,
        example,
        env,
        oracle,
        artifact,
        artifact_validation,
        ken_checked_proof_erasure_boundary,
        admission.compilation(),
    )
}

/// The **synthetic** counterpart: same guards, then the same shared tail
/// against an explicitly supplied authority.
///
/// ⛔ `#[cfg(test)]`. The two guards are repeated rather than hoisted because
/// hoisting them would mean passing the authority as an `Option` and branching
/// on its absence, which is the implicit fallback this node deletes. Repeating
/// six lines under a test-only cfg is the smaller cost; the lowering tail
/// itself is shared, not duplicated.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn run_example_with_interpreter_observation_with_authority(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    artifact_validation: Option<RuntimeArtifactValidationReport>,
    ken_checked_proof_erasure_boundary: Option<KenCheckedProofErasureBoundaryReport>,
    authority: &crate::NativeProcessSymbols,
) -> NativeDifferentialReport {
    let artifact = NativeArtifactIdentity::from_program(program);

    if oracle.artifact != artifact {
        return oracle_identity_mismatch_report(example, artifact, oracle);
    }

    // The synthetic lane was never admitted, so it checks against its OWN
    // explicit empty admitted set -- equivalent to the raw empty-trust rule,
    // and stated as a comparison rather than assumed.
    let admitted = crate::synthetic_admitted_compilation(authority);
    if let Err(err) = reject_admitted_program_blockers(program, admitted) {
        return differential_error_report(example, artifact, oracle, err, true);
    }

    run_example_differential_with_authority(
        program,
        example,
        env,
        oracle,
        artifact,
        artifact_validation,
        ken_checked_proof_erasure_boundary,
        crate::synthetic_admitted_compilation(authority),
    )
}

#[allow(clippy::too_many_arguments)]
fn run_example_differential_with_authority(
    program: &RuntimeProgram,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    oracle: InterpreterOracleObservation,
    artifact: NativeArtifactIdentity,
    artifact_validation: Option<RuntimeArtifactValidationReport>,
    ken_checked_proof_erasure_boundary: Option<KenCheckedProofErasureBoundaryReport>,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> NativeDifferentialReport {
    match run_example_native(
        Some((program, admitted)),
        example,
        env,
        NativeFidelity::F0NativeExample,
        NativeRunEvidence::from_program(program),
        artifact_validation,
        ken_checked_proof_erasure_boundary,
    ) {
        Ok(mut native) => {
            if native.observation == oracle.observation {
                native.trust.fidelity = NativeFidelity::F1InterpreterDifferentialAgreement;
                NativeDifferentialReport {
                    example: example.name.clone(),
                    artifact,
                    oracle,
                    native: Some(native),
                    verdict: NativeDifferentialVerdict::F1InterpreterAgreement {
                        stage: NativeDifferentialStage::InterpreterNativeCompare,
                    },
                }
            } else {
                NativeDifferentialReport {
                    example: example.name.clone(),
                    artifact,
                    verdict: NativeDifferentialVerdict::Mismatch {
                        stage: NativeDifferentialStage::InterpreterNativeCompare,
                        interpreter: oracle.observation.clone(),
                        native: native.observation.clone(),
                    },
                    oracle,
                    native: Some(native),
                }
            }
        }
        Err(err) => differential_error_report(example, artifact, oracle, err, false),
    }
}
/// The raw/seed/synthetic backend-subset check.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`. ⛔ This form is for programs
/// that were **never admitted** — the seed lane, and hand-built synthetic
/// fixtures. It keeps the package-level empty-trust rule, because nothing has
/// proved anything about trust metadata on these paths. A package-backed
/// compile must not reach it: use `reject_admitted_program_blockers`, which is
/// reachable only with the admission token.
pub fn reject_program_blockers(program: &RuntimeProgram) -> Result<(), CraneliftBackendError> {
    reject_unadmitted_package_trust(program)?;
    reject_residual_program_blockers(program)
}

/// The package-level trust rule for a program nothing has admitted.
fn reject_unadmitted_package_trust(program: &RuntimeProgram) -> Result<(), CraneliftBackendError> {
    if !program.erased_core.metadata.assumptions.is_empty()
        || !program
            .erased_core
            .metadata
            .assumption_trust_metadata
            .is_empty()
        || !program.erased_core.metadata.trusted_base_delta.is_empty()
    {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeProgram",
            "package carries trust metadata outside the supported native subset",
        ));
    }
    Ok(())
}

/// The residual backend-subset check for a program admission has **proved**.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`, Architect ruling
/// `evt_m763kh1qmez8`. Trust provenance has exactly one owner —
/// `NativeProgramAdmission` — so the coarse "any non-empty trust metadata"
/// refusal is dropped here rather than duplicated: on an admitted package it
/// was a strictly weaker duplicate whose emptiness condition contradicts the
/// real compiler-owned pre-source floor.
///
/// ⛔ **This is not an unchecked deletion.** The permission granted is exactly
/// the set admission proved, and nothing wider: the program's own assumption
/// keys must equal `admitted_trust`. Reaching this function requires the
/// indivisible authority+admitted-trust token, so no path can grant itself the
/// permission without first passing the typed proof. Every independent blocker
/// below — effects, capabilities, runtime checks, unsupported entries,
/// declaration lowerability, effect/foreign metadata, and the **per-declaration**
/// trust clause, which admission does not reconcile — is preserved untouched.
pub(crate) fn reject_admitted_program_blockers(
    program: &RuntimeProgram,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> Result<(), CraneliftBackendError> {
    let assumption_keys: std::collections::BTreeSet<crate::RuntimeSymbol> = program
        .erased_core
        .metadata
        .assumptions
        .keys()
        .cloned()
        .collect();
    if assumption_keys != *admitted.admitted_trust() {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeProgram",
            format!(
                "package trust metadata is not the set admission proved: not admitted {:?}; \
                 admitted but absent {:?}",
                assumption_keys
                    .difference(admitted.admitted_trust())
                    .collect::<Vec<_>>(),
                admitted
                    .admitted_trust()
                    .difference(&assumption_keys)
                    .collect::<Vec<_>>()
            ),
        ));
    }
    reject_residual_program_blockers(program)
}

/// Everything both forms share: every blocker that is **independent** of trust
/// provenance. Unchanged by this node.
fn reject_residual_program_blockers(program: &RuntimeProgram) -> Result<(), CraneliftBackendError> {
    if !program.erased_core.metadata.effects.is_empty() {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeProgram",
            "package carries effect metadata outside the NC6 D1 supported subset",
        ));
    }
    if !program.erased_core.metadata.capabilities.is_empty() {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeProgram",
            "package carries capability metadata outside the NC6 D1 supported subset",
        ));
    }
    if !program.erased_core.metadata.runtime_checks.is_empty() {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeProgram",
            "package carries runtime-check metadata outside the supported native subset",
        ));
    }
    for declaration in &program.declarations {
        if declaration.metadata.unsupported.is_some()
            || program
                .erased_core
                .metadata
                .unsupported
                .contains_key(&declaration.symbol)
        {
            return Err(unsupported(LoweringCause::Fragment,
                "RuntimeProgram",
                format!("reachable unsupported entry {}", declaration.symbol),
            ));
        }

        let lowerability = declaration
            .metadata
            .lowerability
            .as_ref()
            .or_else(|| {
                program
                    .erased_core
                    .metadata
                    .lowerability
                    .get(&declaration.symbol)
            })
            .ok_or_else(|| {
                unsupported(LoweringCause::Admission,
                    "RuntimeProgram",
                    format!(
                        "{} is missing runtime lowerability metadata",
                        declaration.symbol
                    ),
                )
            })?;
        if !matches!(lowerability, RuntimeLowerabilityStatus::Supported) {
            return Err(unsupported(LoweringCause::Fragment,
                "RuntimeProgram",
                format!(
                    "{} has blocking lowerability metadata: {:?}",
                    declaration.symbol, lowerability
                ),
            ));
        }

        if !declaration.metadata.effects.is_empty() {
            return Err(unsupported(LoweringCause::Admission,
                "RuntimeProgram",
                format!(
                    "{} carries effect metadata outside the NC6 D1 supported subset",
                    declaration.symbol
                ),
            ));
        }
        if !declaration.metadata.capabilities.is_empty() {
            return Err(unsupported(LoweringCause::Admission,
                "RuntimeProgram",
                format!(
                    "{} carries capability metadata outside the NC6 D1 supported subset",
                    declaration.symbol
                ),
            ));
        }
        if !declaration.metadata.runtime_checks.is_empty() {
            return Err(unsupported(LoweringCause::Admission,
                "RuntimeProgram",
                format!(
                    "{} carries runtime-check metadata outside the NC6 D1 supported subset",
                    declaration.symbol
                ),
            ));
        }
        if !declaration.metadata.assumptions.is_empty()
            || !declaration.metadata.assumption_trust_metadata.is_empty()
            || !declaration.metadata.trusted_base_delta.is_empty()
        {
            return Err(unsupported(LoweringCause::Admission,
                "RuntimeProgram",
                format!(
                    "{} carries trust metadata outside the NC6 D1 supported subset",
                    declaration.symbol
                ),
            ));
        }

        if let RuntimeDeclarationKind::EffectBoundary { effects } = &declaration.kind {
            if !effects.is_empty() {
                return Err(unsupported(LoweringCause::Admission,
                    "RuntimeProgram",
                    format!(
                        "{} declares effects outside the NC6 D1 supported subset",
                        declaration.symbol
                    ),
                ));
            }
        }

        if let Some(effect_meta) = program
            .erased_core
            .metadata
            .checked_core
            .effects_foreign_metadata
            .get(&declaration.symbol)
        {
            if effect_meta.boundary == RuntimeEffectBoundary::Foreign
                || effect_meta.boundary == RuntimeEffectBoundary::Effectful
                || effect_meta.foreign_symbol.is_some()
                || !effect_meta.declared_effects.is_empty()
                || !effect_meta.capabilities.is_empty()
                || !effect_meta.runtime_checks.is_empty()
            {
                return Err(unsupported(LoweringCause::Admission,
                    "RuntimeProgram",
                    format!(
                        "{} carries effects/foreign metadata outside the NC6 D1 subset",
                        declaration.symbol
                    ),
                ));
            }
        }
    }
    Ok(())
}
pub fn run_example_with_seed_observation(
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
) -> Result<CraneliftRunReport, CraneliftBackendError> {
    let mut report = run_example_native(
        None,
        example,
        env,
        NativeFidelity::F0NativeExample,
        NativeRunEvidence::seed_example(),
        None,
        None,
    )?;
    if report.observation == example.observation {
        report.trust.fidelity = NativeFidelity::F1SeedObservationAgreement;
    }
    Ok(report)
}
/// Execute one runtime expression through the tested native process boundary.
///
/// `staged_process_input` is the byte-accurate argv/environment value bound to
/// `RuntimeExpr::Var(0)` for the in-process validation path. Produced process
/// objects instead bind `Var(0)` to their call-scoped borrowed ingress root.
pub(crate) fn run_process_expr_with_cranelift(
    expr: &RuntimeExpr,
    env: &NativeSeedEnvironment,
    staged_process_input: &RuntimeValue,
) -> Result<CraneliftRunReport, CraneliftBackendError> {
    let compiled = compile_expr_with_declarations_and_process_input(
        expr,
        env,
        BTreeMap::new(),
        Some(staged_process_input),
    )?;
    let verifier_passed = compiled.verifier_passed;
    let assumptions = compiled.assumptions.clone();
    let unsupported = compiled.unsupported.clone();
    let (observation, native_returned) = compiled.run_with_profile(None, env.profile())?;
    Ok(CraneliftRunReport {
        example: "native-process-entrypoint".to_string(),
        observation,
        verifier_passed,
        native_returned,
        trust: NativeTrustReport {
            backend: "Cranelift JIT",
            fidelity: NativeFidelity::F0NativeExample,
            verifier_passed,
            artifact_validation: None,
            ken_checked_proof_erasure_boundary: None,
            toolchain: native_toolchain_report(),
            evidence: NativeRunEvidence::seed_example(),
            assumptions,
            unsupported,
        },
    })
}
/// Fold the admitted trust into a compiled unit's own assumption set.
///
/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1`. The lowering discovers
/// assumptions of its own (undischarged checked-partial obligations, visible
/// trusted-partial assumptions); admission separately establishes the
/// trusted-base assumptions the whole package rests on. **A trust report that
/// carried only the first would be an understatement**, so the emitted set is
/// the union. The identities are inserted verbatim — they are already
/// `assume:`-namespaced, so they stay distinguishable from the lowering's own
/// prose entries and a control can relate them to `metadata.assumptions` as a
/// set rather than by matching a sentence.
fn with_admitted_trust(
    mut assumptions: std::collections::BTreeSet<String>,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> std::collections::BTreeSet<String> {
    assumptions.extend(admitted.admitted_trust().iter().cloned());
    assumptions
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — the program and its authority
/// travel as one value, so a package-backed compile cannot be expressed without
/// one. `None` is the seed lane, which has no program and is entitled to legacy
/// spellings because seed IR is minted in the `prelude::` namespace.
fn run_example_native(
    program: Option<(&RuntimeProgram, crate::AdmittedNativeCompilation<'_>)>,
    example: &RuntimeExample,
    env: &NativeSeedEnvironment,
    fidelity: NativeFidelity,
    evidence: NativeRunEvidence,
    artifact_validation: Option<RuntimeArtifactValidationReport>,
    ken_checked_proof_erasure_boundary: Option<KenCheckedProofErasureBoundaryReport>,
) -> Result<CraneliftRunReport, CraneliftBackendError> {
    let compiled = match program {
        Some((program, admitted)) => {
            compile_program_expr(program, &example.ir, env, admitted)?
        }
        None => compile_expr(&example.ir, env)?,
    };
    let verifier_passed = compiled.verifier_passed;
    // See `emit_runtime_ir_object_with_authority`. The seed lane has no program
    // and therefore no admitted trust to add -- that is its lawful state, not a
    // dropped value.
    let assumptions = match program {
        Some((_, admitted)) => with_admitted_trust(compiled.assumptions.clone(), admitted),
        None => compiled.assumptions.clone(),
    };
    let unsupported = compiled.unsupported.clone();
    let (observation, native_returned) = compiled.run_with_profile(None, env.profile())?;
    Ok(CraneliftRunReport {
        example: example.name.clone(),
        observation,
        verifier_passed,
        native_returned,
        trust: NativeTrustReport {
            backend: "Cranelift JIT",
            fidelity,
            verifier_passed,
            artifact_validation,
            ken_checked_proof_erasure_boundary,
            toolchain: native_toolchain_report(),
            evidence,
            assumptions,
            unsupported,
        },
    })
}
fn runtime_ir_report_example<'a>(
    program: &'a RuntimeProgram,
    run_report: &RuntimeIrRunReport,
) -> Result<&'a RuntimeExample, CraneliftBackendError> {
    let artifact = RuntimeArtifactIdentity::from_program(program);
    if run_report.artifact != artifact || run_report.observation.artifact != artifact {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport artifact identity does not match the exact RuntimeProgram",
        ));
    }
    if run_report.observation.target != run_report.target {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport observation target does not match the run target",
        ));
    }
    if run_report.evidence.package_identity != program.package_identity
        || run_report.evidence.core_semantic_hash != program.core_semantic_hash
        || run_report.evidence.runtime_artifact_hash != program.artifact_hash
    {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport evidence identity does not match the exact RuntimeProgram",
        ));
    }
    if run_report.evidence.target_example != run_report.target.example
        || run_report.evidence.checked_core_shape != run_report.target.checked_core_shape
    {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport evidence target does not match the run target",
        ));
    }

    let mut matches = program
        .examples
        .iter()
        .filter(|example| RuntimeIrTargetIdentity::from_example(example) == run_report.target);
    let Some(example) = matches.next() else {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport target is not present in RuntimeProgram.examples",
        ));
    };
    if matches.next().is_some() {
        return Err(unsupported(LoweringCause::Admission,
            "RuntimeIrRunReport",
            "RuntimeIrRunReport target identity is ambiguous in RuntimeProgram.examples",
        ));
    }
    Ok(example)
}
fn native_toolchain_report() -> NativeToolchainReport {
    NativeToolchainReport {
        cranelift: NativeEvidenceFact::Unavailable {
            reason: "Cranelift package/version fact is not captured from the exact run yet"
                .to_string(),
        },
        linker: NativeEvidenceFact::Unavailable {
            reason: "linker/finalizer fact is not captured from the exact run yet".to_string(),
        },
        runtime: NativeEvidenceFact::Available {
            value: format!("ken-runtime {}", env!("CARGO_PKG_VERSION")),
            evidence_source: "compiled ken-runtime crate version embedded by Cargo for this binary"
                .to_string(),
        },
    }
}
fn oracle_identity_mismatch_report(
    example: &RuntimeExample,
    artifact: NativeArtifactIdentity,
    oracle: InterpreterOracleObservation,
) -> NativeDifferentialReport {
    let reason = format!(
        "oracle artifact identity {:?} does not match runtime artifact identity {:?}",
        oracle.artifact, artifact
    );
    NativeDifferentialReport {
        example: example.name.clone(),
        artifact,
        oracle,
        native: None,
        verdict: NativeDifferentialVerdict::Unsupported {
            stage: NativeDifferentialStage::BoundaryPreflight,
            construct: "InterpreterOracleObservation",
            reason,
        },
    }
}
fn differential_error_report(
    example: &RuntimeExample,
    artifact: NativeArtifactIdentity,
    oracle: InterpreterOracleObservation,
    err: CraneliftBackendError,
    preflight: bool,
) -> NativeDifferentialReport {
    let verdict = match err {
        CraneliftBackendError::CapacityExhausted(fault) => {
            NativeDifferentialVerdict::CapacityExhausted(fault)
        }
        CraneliftBackendError::SelectedCallIntegrity(fault) => {
            NativeDifferentialVerdict::SelectedCallIntegrity(fault)
        }
        CraneliftBackendError::ProfileMismatch(mismatch) => NativeDifferentialVerdict::BackendFailure {
            stage: NativeDifferentialStage::BoundaryPreflight,
            reason: format!("process epoch profile mismatch: {mismatch:?}"),
        },
        CraneliftBackendError::ResidualRepresentationRequired { site } => NativeDifferentialVerdict::Unsupported {
            stage: NativeDifferentialStage::NativeLoweringOrExecution,
            construct: "RecursiveResidual",
            reason: format!("residual representation required at {site}: K cannot be coerced to R"),
        },
        CraneliftBackendError::Unsupported(err) => NativeDifferentialVerdict::Unsupported {
            stage: if preflight {
                NativeDifferentialStage::BoundaryPreflight
            } else {
                NativeDifferentialStage::NativeLoweringOrExecution
            },
            construct: err.construct,
            reason: err.reason,
        },
        CraneliftBackendError::Backend(err) => NativeDifferentialVerdict::BackendFailure {
            stage: NativeDifferentialStage::NativeLoweringOrExecution,
            reason: err.to_string(),
        },
    };
    NativeDifferentialReport {
        example: example.name.clone(),
        artifact,
        oracle,
        native: None,
        verdict,
    }
}
fn runtime_ir_comparison_error_report(
    artifact: NativeArtifactIdentity,
    run_report: RuntimeIrRunReport,
    err: CraneliftBackendError,
    stage: NativeDifferentialStage,
) -> NativeRuntimeIrComparisonReport {
    let example = run_report.target.example.clone();
    let cause = err.cause();
    let verdict = match err {
        CraneliftBackendError::CapacityExhausted(fault) => {
            NativeRuntimeIrComparisonVerdict::CapacityExhausted(fault)
        }
        CraneliftBackendError::SelectedCallIntegrity(fault) => {
            NativeRuntimeIrComparisonVerdict::SelectedCallIntegrity(fault)
        }
        CraneliftBackendError::ProfileMismatch(mismatch) => {
            NativeRuntimeIrComparisonVerdict::BackendFailure {
                stage: NativeDifferentialStage::BoundaryPreflight,
                reason: format!("process epoch profile mismatch: {mismatch:?}"),
            }
        }
        CraneliftBackendError::ResidualRepresentationRequired { site } => NativeRuntimeIrComparisonVerdict::Unsupported {
            stage,
            construct: "RecursiveResidual",
            reason: format!("residual representation required at {site}: K cannot be coerced to R"),
        },
        CraneliftBackendError::Unsupported(err) => NativeRuntimeIrComparisonVerdict::Unsupported {
            stage,
            construct: err.construct,
            reason: err.reason,
        },
        CraneliftBackendError::Backend(err) => NativeRuntimeIrComparisonVerdict::BackendFailure {
            stage: NativeDifferentialStage::NativeLoweringOrExecution,
            reason: err.to_string(),
        },
    };
    NativeRuntimeIrComparisonReport {
        example,
        artifact,
        runtime_ir: run_report,
        native: None,
        verdict,
        cause: Some(cause),
    }
}
