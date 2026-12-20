//! Certificate, preflight, differential and outward-runner subject tests
//! (RT-SPLIT §10.1/§10.2).
//!
//! Moved from the residual facade in slice 6, alongside `artifact::api`.
//! Ruled test module: imports are permitted here (AC-8 class 2).

use super::*;

use std::collections::BTreeSet;

/// Promise: durable JIT resource boundary. The exact same compiled Boolean
/// body runs under explicit roomy policy but refuses at a zero epoch limit,
/// before code execution, with the typed resource rather than BackendFailure.
#[test]
fn jit_epoch_policy_is_explicit_and_prelaunch_refusal_is_typed() {
    let expr = RuntimeExpr::Value(RuntimeValue::Bool(true));
    let zero = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args(["--exact", "cranelift_backend::artifact::api::tests::jit_zero_epoch_child"])
        .env("KEN_JIT_EPOCH_ZERO_CHILD", "1")
        .output()
        .expect("isolated JIT zero-epoch test");
    assert!(zero.status.success(), "zero-epoch child: {zero:?}");
    assert!(String::from_utf8_lossy(&zero.stdout).contains("1 passed; 0 failed"));
    let env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
    let compiled = super::super::compile_expr(&expr, &env).expect("same body compiles");
    let (result, _) = compiled.run_with_profile(None, env.profile()).expect("roomy JIT epoch");
    assert_eq!(result, RuntimeObservation::Returned(RuntimeGroundValue::Bool(true)));
}

#[test]
fn jit_zero_epoch_child() {
    if std::env::var_os("KEN_JIT_EPOCH_ZERO_CHILD").is_none() { return; }
    let expr = RuntimeExpr::Value(RuntimeValue::Bool(true));
    let mut profile = crate::boundary_resource_profile::starter_smoke_profile();
    profile.runtime.invocation_epochs = 0;
    let env = NativeSeedEnvironment::empty(profile);
    let compiled = super::super::compile_expr(&expr, &env).expect("compile unaffected by policy");
    let fault = compiled.run_with_profile(None, env.profile()).unwrap_err();
    assert_eq!(fault, CraneliftBackendError::CapacityExhausted(ken_host::CapacityExhaustedV1 {
        scope: ken_host::CapacityScopeV1::Runtime,
        resource: ken_host::CapacityResourceV1::InvocationEpochs,
        limit: 0, requested: 1,
    }));
}

// RT-SPLIT slice 7, rule 8: `total_primitive` moved from facade file scope to
// its lawful facade-LCA home. Import-only edit in a ruled test module.
use crate::cranelift_backend::test_support::total_primitive;
use crate::{
    evaluate_runtime_ir_example, nc5_seed_examples, ErasedExecutableCore,
    RuntimeArtifactValidationStage, RuntimeArtifactValidationTier, RuntimeAssumptionTrustKind,
    RuntimeAssumptionTrustMetadata, RuntimeDeclaration, RuntimeEffectsForeignAuditMetadata,
    RuntimeFieldStatus, RuntimeGroundValue, RuntimeIrSeedEnvironment, RuntimeMatchCase,
    RuntimeMetadata, RuntimeObservation, RuntimePartiality, RuntimePrimitive,
    RuntimeSymbolMetadata, RuntimeTrap, RuntimeTrapCode, UnsupportedLowering,
};

fn seed_program_with_lowerability(status: Option<RuntimeLowerabilityStatus>) -> RuntimeProgram {
    let symbol = "decl:fixture::Main::main".to_string();
    let mut metadata = RuntimeMetadata::default();
    if let Some(status) = status.clone() {
        metadata.lowerability.insert(symbol.clone(), status);
    }
    RuntimeProgram {
        package_identity: "module:fixture::nc6".to_string(),
        core_semantic_hash: 1,
        artifact_hash: 2,
        erased_core: ErasedExecutableCore {
            symbols: BTreeSet::from([symbol.clone()]),
            metadata,
        },
        declarations: vec![RuntimeDeclaration {
            symbol,
            kind: RuntimeDeclarationKind::Record {
                fields: vec![crate::RuntimeField {
                    name: "value".to_string(),
                    status: RuntimeFieldStatus::Runtime,
                }],
            },
            metadata: RuntimeSymbolMetadata {
                lowerability: status,
                ..RuntimeSymbolMetadata::empty()
            },
        }],
        examples: nc5_seed_examples(),
    }
}
fn nc22_program_with_body(body: RuntimeExpr, observation: RuntimeObservation) -> RuntimeProgram {
    let symbol = "decl:fixture::Main::main".to_string();
    let mut metadata = RuntimeMetadata::default();
    metadata
        .lowerability
        .insert(symbol.clone(), RuntimeLowerabilityStatus::Supported);
    RuntimeProgram {
        package_identity: "module:fixture::nc22".to_string(),
        core_semantic_hash: 22,
        artifact_hash: 2200,
        erased_core: ErasedExecutableCore {
            symbols: BTreeSet::from([symbol.clone()]),
            metadata,
        },
        declarations: vec![RuntimeDeclaration {
            symbol: symbol.clone(),
            kind: RuntimeDeclarationKind::Transparent { body },
            metadata: RuntimeSymbolMetadata {
                lowerability: Some(RuntimeLowerabilityStatus::Supported),
                ..RuntimeSymbolMetadata::empty()
            },
        }],
        examples: vec![RuntimeExample {
            name: "main-entrypoint".to_string(),
            checked_core_shape: "compiler-produced declaration ref".to_string(),
            ir: RuntimeExpr::DeclarationRef { symbol },
            observation,
        }],
    }
}
#[test]
fn program_runner_preflights_metadata_before_backend_lowering() {
    let program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));

    let reports = run_nc6_seed_examples(&program).expect("seed program runs");

    assert_eq!(reports.len(), 5);
    assert!(reports
        .iter()
        .all(|report| report.trust.fidelity == NativeFidelity::F1SeedObservationAgreement));
}
#[test]
fn nc22_cranelift_agrees_with_runtime_ir_report_for_broad_starter_shapes() {
    let body = RuntimeExpr::Let {
        value: Box::new(total_primitive(
            "add_int",
            vec![
                RuntimeExpr::Value(RuntimeValue::Int((2).into())),
                RuntimeExpr::Value(RuntimeValue::Int((3).into())),
            ],
        )),
        body: Box::new(RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::Closure {
                captures: Vec::new(),
                params: vec!["x".to_string()],
                body: Box::new(RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Construct {
                        constructor: "ctor:fixture::Box::Box".to_string(),
                        args: vec![RuntimeExpr::Var(0)],
                    }),
                    cases: vec![RuntimeMatchCase {
                        constructor: "ctor:fixture::Box::Box".to_string(),
                        binders: 1,
                        body: RuntimeExpr::Record {
                            fields: vec![
                                (
                                    "ok".to_string(),
                                    RuntimeExpr::If {
                                        scrutinee: Box::new(total_primitive(
                                            "eq_int",
                                            vec![
                                                RuntimeExpr::Var(0),
                                                RuntimeExpr::Value(RuntimeValue::Int((5).into())),
                                            ],
                                        )),
                                        then_expr: Box::new(RuntimeExpr::Value(
                                            RuntimeValue::Bool(true),
                                        )),
                                        else_expr: Box::new(RuntimeExpr::Value(
                                            RuntimeValue::Bool(false),
                                        )),
                                    },
                                ),
                                (
                                    "value".to_string(),
                                    total_primitive(
                                        "sub_int",
                                        vec![
                                            total_primitive(
                                                "mul_int",
                                                vec![
                                                    RuntimeExpr::Var(0),
                                                    RuntimeExpr::Value(RuntimeValue::Int(
                                                        (2).into(),
                                                    )),
                                                ],
                                            ),
                                            RuntimeExpr::Value(RuntimeValue::Int((3).into())),
                                        ],
                                    ),
                                ),
                            ],
                        },
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "unexpected constructor".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                }),
            }),
            args: vec![RuntimeExpr::Var(0)],
        }),
    };
    let observation = RuntimeObservation::Returned(RuntimeGroundValue::Record {
        fields: vec![
            ("ok".to_string(), RuntimeGroundValue::Bool(true)),
            ("value".to_string(), RuntimeGroundValue::Int((7).into())),
        ],
    });
    let program = nc22_program_with_body(body, observation.clone());
    let run_report = evaluate_runtime_ir_example(
        &program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("runtime-IR evaluator runs the compiler-produced artifact");

    let report = run_synthetic_runtime_ir_report_with_cranelift(
        &program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );

    assert_eq!(
        report.verdict,
        NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement {
            stage: NativeDifferentialStage::RuntimeIrNativeCompare,
        }
    );
    assert_eq!(report.cause, None);
    let native = report.native.expect("native side ran");
    assert_eq!(native.observation, observation);
    assert_eq!(
        native.trust.fidelity,
        NativeFidelity::F1RuntimeIrEvaluatorAgreement
    );
    assert_eq!(
        native.trust.evidence.runtime_artifact_hash,
        Some(program.artifact_hash)
    );
}
#[test]
fn nc22_imported_dependency_lowers_as_stable_unsupported_native_lane() {
    let symbol = "decl:fixture::Main::main".to_string();
    let dependency = "dep:fixture".to_string();
    let imported = "decl:dep::value".to_string();
    let dependency_hash = "hash:dep".to_string();
    let mut program = nc22_program_with_body(
        RuntimeExpr::ImportedDeclarationRef {
            symbol: imported.clone(),
            dependency: dependency.clone(),
            dependency_semantic_hash: dependency_hash.clone(),
        },
        RuntimeObservation::Returned(RuntimeGroundValue::Int((9).into())),
    );
    program.declarations[0].symbol = symbol.clone();
    program.erased_core.symbols.insert(imported.clone());
    program
        .erased_core
        .metadata
        .lowerability
        .insert(imported.clone(), RuntimeLowerabilityStatus::Supported);
    program
        .erased_core
        .metadata
        .dependency_semantic_hashes
        .insert(dependency.clone(), dependency_hash.clone());
    let mut runtime_env = RuntimeIrSeedEnvironment::empty();
    runtime_env.insert_imported_declaration(
        imported,
        dependency,
        dependency_hash,
        RuntimeGroundValue::Int((9).into()),
    );
    let run_report = evaluate_runtime_ir_example(&program, &program.examples[0], &runtime_env)
        .expect("runtime-IR evaluator can use an exact imported seed binding");

    let report = run_synthetic_runtime_ir_report_with_cranelift(
        &program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );

    assert!(matches!(
        report.verdict,
        NativeRuntimeIrComparisonVerdict::Unsupported {
            stage: NativeDifferentialStage::NativeLoweringOrExecution,
            construct: "ImportedDeclarationRef",
            ..
        }
    ));
    assert!(report.native.is_none());
    assert_eq!(report.cause, Some(LoweringCause::Fragment));
}
#[test]
fn nc22_runtime_ir_report_identity_mismatch_rejects_before_native_lowering() {
    let program = nc22_program_with_body(
        RuntimeExpr::Value(RuntimeValue::Int((1).into())),
        RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    );
    let mut run_report = evaluate_runtime_ir_example(
        &program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("runtime-IR evaluator runs");
    run_report.evidence.runtime_artifact_hash = 0xdead_beef;

    let report = run_synthetic_runtime_ir_report_with_cranelift(
        &program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );

    assert!(matches!(
        report.verdict,
        NativeRuntimeIrComparisonVerdict::Unsupported {
            stage: NativeDifferentialStage::BoundaryPreflight,
            construct: "RuntimeIrRunReport",
            ..
        }
    ));
    assert!(report.native.is_none());
    assert_eq!(report.cause, Some(LoweringCause::Admission));
}
#[test]
fn nc22_ambiguous_runtime_ir_report_target_rejects_before_native_lowering() {
    let mut program = nc22_program_with_body(
        RuntimeExpr::Value(RuntimeValue::Int((1).into())),
        RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    );
    program.examples.push(program.examples[0].clone());
    let mut run_report = evaluate_runtime_ir_example(
        &nc22_program_with_body(
            RuntimeExpr::Value(RuntimeValue::Int((1).into())),
            RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
        ),
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("runtime-IR evaluator runs");
    run_report.artifact = RuntimeArtifactIdentity::from_program(&program);
    run_report.observation.artifact = RuntimeArtifactIdentity::from_program(&program);
    run_report.evidence.package_identity = program.package_identity.clone();
    run_report.evidence.core_semantic_hash = program.core_semantic_hash;
    run_report.evidence.runtime_artifact_hash = program.artifact_hash;

    let report = run_synthetic_runtime_ir_report_with_cranelift(
        &program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );

    assert!(matches!(
        report.verdict,
        NativeRuntimeIrComparisonVerdict::Unsupported {
            stage: NativeDifferentialStage::BoundaryPreflight,
            construct: "RuntimeIrRunReport",
            ..
        }
    ));
    assert!(report.native.is_none());
}
/// Durable invariant. MEASURED: the comparison reporter preserves the typed
/// source error's family while retaining its existing verdict. CLAIMED:
/// packaging can project the source family instead of treating every failure
/// as admission. THE GAP: the packaging wrapper must consume this field;
/// the packaging tests exercise that separate seam.
#[test]
fn comparison_report_keeps_typed_causes_when_verdict_erases_source_error() {
    use crate::cranelift_backend::surface::BackendFailure;
    let program = nc22_program_with_body(
        RuntimeExpr::Value(RuntimeValue::Int(1.into())),
        RuntimeObservation::Returned(RuntimeGroundValue::Int(1.into())),
    );
    let run_report = evaluate_runtime_ir_example(
        &program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("runtime-IR evaluator runs");
    let same_reason = "a deliberately shared, rewordable message";
    let cases = [
        (
            CraneliftBackendError::CapacityExhausted(ken_host::CapacityExhaustedV1 {
                scope: ken_host::CapacityScopeV1::Runtime,
                resource: ken_host::CapacityResourceV1::InvocationEpochs,
                limit: 0,
                requested: 1,
            }),
            LoweringCause::ResourceEnforcement,
            "N0007",
        ),
        (
            CraneliftBackendError::SelectedCallIntegrity(
                ken_host::SelectedCallIntegrityFaultV1::WrongTarget,
            ),
            LoweringCause::ResourceEnforcement,
            "N0007",
        ),
        (
            CraneliftBackendError::ProfileMismatch(
                crate::boundary_activation::InvocationEpochProfileMismatchV2 {
                    authorized: 1,
                    attempted: 2,
                },
            ),
            LoweringCause::ResourceEnforcement,
            "N0007",
        ),
        (
            CraneliftBackendError::Unsupported(UnsupportedLowering {
                construct: "fixture",
                reason: same_reason.into(),
                cause: LoweringCause::Capacity,
            }),
            LoweringCause::Capacity,
            "N0002",
        ),
        (
            CraneliftBackendError::Unsupported(UnsupportedLowering {
                construct: "fixture",
                reason: same_reason.into(),
                cause: LoweringCause::PlannerInvariant,
            }),
            LoweringCause::PlannerInvariant,
            "N0003",
        ),
        (
            CraneliftBackendError::Backend(BackendFailure::Verifier(same_reason.into())),
            LoweringCause::FinishedCode,
            "N0004",
        ),
        (
            CraneliftBackendError::Backend(BackendFailure::PlannerInvariant(
                same_reason.into(),
            )),
            LoweringCause::PlannerInvariant,
            "N0003",
        ),
        (
            CraneliftBackendError::Backend(BackendFailure::Module {
                reason: same_reason.into(),
                cause: LoweringCause::Capacity,
            }),
            LoweringCause::Capacity,
            "N0002",
        ),
        (
            CraneliftBackendError::Backend(BackendFailure::Target(same_reason.into())),
            LoweringCause::Backend,
            "N0006",
        ),
        (
            CraneliftBackendError::ResidualRepresentationRequired { site: "fixture" },
            LoweringCause::Fragment,
            "N0001",
        ),
    ];
    for (source, expected_cause, expected_code) in cases {
        let report = runtime_ir_comparison_error_report(
            NativeArtifactIdentity::from_program(&program),
            run_report.clone(),
            source,
            NativeDifferentialStage::NativeLoweringOrExecution,
        );
        assert!(report.native.is_none());
        assert_eq!(report.cause, Some(expected_cause));
        assert_eq!(report.cause.unwrap().code().as_str(), expected_code);
        assert!(!matches!(
            report.verdict,
            NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement { .. }
        ));
    }
}
#[test]
fn nc8_valid_certificate_records_f2_validation_separate_from_f1() {
    let example = nc5_seed_examples()
        .into_iter()
        .find(|example| example.name == "closed-scalar-primitive")
        .expect("seed exists");
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![example.clone()];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);
    let oracle = InterpreterOracleObservation {
        artifact: NativeArtifactIdentity::from_program(&program),
        observation: example.observation.clone(),
        evidence_source: "test oracle over matching RuntimeProgram identity".to_string(),
    };

    let report = run_synthetic_validated_example_with_interpreter_observation(
        &program,
        &example,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        oracle,
        &certificate,
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    )
    .expect("certificate validates");

    assert_eq!(
        report.verdict,
        NativeDifferentialVerdict::F1InterpreterAgreement {
            stage: NativeDifferentialStage::InterpreterNativeCompare,
        }
    );
    let native = report.native.expect("native side ran");
    assert_eq!(
        native.trust.fidelity,
        NativeFidelity::F1InterpreterDifferentialAgreement
    );
    let validation = native
        .trust
        .artifact_validation
        .expect("validated artifact fact is report-visible");
    assert_eq!(
        validation.tier,
        RuntimeArtifactValidationTier::F2BoundedRuntimeArtifactValidation
    );
    assert_eq!(
        validation.artifact.package_identity,
        program.package_identity
    );
    assert_eq!(
        validation.artifact.core_semantic_hash,
        program.core_semantic_hash
    );
    assert_eq!(validation.artifact.artifact_hash, program.artifact_hash);
    assert!(validation
        .evidence_source
        .contains("recomputed supported-subset facts"));
}
#[test]
fn nc8_certificate_wrong_identity_rejects_before_native_run() {
    let program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    let mut certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);
    certificate.artifact_hash = Some(0xdead_beef);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("wrong artifact identity rejects");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ArtifactIdentity);
    assert_eq!(err.fact, "runtime_artifact_identity");
}
#[test]
fn nc8_certificate_missing_fields_rejects_loudly() {
    let program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    let mut certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);
    certificate.core_semantic_hash = None;

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("missing identity field rejects");

    assert_eq!(
        err.stage,
        RuntimeArtifactValidationStage::MalformedCertificate
    );
    assert_eq!(err.fact, "core_semantic_hash");

    let mut certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);
    certificate.claim.as_mut().expect("claim exists").facts = None;
    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("missing facts reject");

    assert_eq!(
        err.stage,
        RuntimeArtifactValidationStage::MalformedCertificate
    );
    assert_eq!(err.fact, "facts");
}
#[test]
fn nc8_certificate_contradictory_claim_rejects() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![nc5_seed_examples()
        .into_iter()
        .find(|example| example.name == "closed-scalar-primitive")
        .expect("seed exists")];
    let mut certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);
    certificate
        .claim
        .as_mut()
        .expect("claim exists")
        .facts
        .as_mut()
        .expect("facts exist")
        .declaration_count = Some(program.declarations.len() + 1);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("contradictory count rejects");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimMismatch);
    assert_eq!(err.fact, "declaration_count");
}
#[test]
fn nc8_certificate_false_supported_claim_rejects_by_recomputation() {
    let mut program =
        seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Unsupported {
            reason: "not lowerable".to_string(),
        }));
    let symbol = program.declarations[0].symbol.clone();
    program.declarations[0].metadata.lowerability = Some(RuntimeLowerabilityStatus::Unsupported {
        reason: "not lowerable".to_string(),
    });
    program
        .erased_core
        .metadata
        .unsupported
        .insert(symbol, b"hidden blocker".to_vec());
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("false supported-subset claim rejects");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert!(matches!(
        err.fact,
        "no_reachable_unsupported_entries" | "all_reachable_lowerability_supported"
    ));
}
#[test]
fn nc8_certificate_rejects_unknown_runtime_value_by_recomputation() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "unknown-runtime-value".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Value(RuntimeValue::Unknown),
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((0).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("unknown runtime values are outside the supported subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_values_supported");
    assert!(err.reason.contains("unknown runtime data"));
}
#[test]
fn nc8_certificate_rejects_let_expression_in_validated_example() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "let-outside-supported-subset".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Let {
            value: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
            body: Box::new(RuntimeExpr::Var(0)),
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("let expressions are outside the NC6 supported subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Let"));
}
#[test]
fn nc8_certificate_rejects_if_expression_in_reachable_transparent_declaration() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.declarations[0].kind = RuntimeDeclarationKind::Transparent {
        body: RuntimeExpr::If {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            then_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
            else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((0).into()))),
        },
    };
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("if expressions are outside the NC6 supported subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("If"));
}
#[test]
fn nc8_certificate_rejects_unsupported_total_primitive_in_validated_example() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "unsupported-total-primitive".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "sub_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![
                RuntimeExpr::Value(RuntimeValue::Int((2).into())),
                RuntimeExpr::Value(RuntimeValue::Int((1).into())),
            ],
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("unsupported total primitives are outside the NC6 supported subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_primitives_supported");
    assert!(err.reason.contains("sub_int"));
}
#[test]
fn nc8_certificate_rejects_add_int_wrong_arity_in_reachable_transparent_declaration() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.declarations[0].kind = RuntimeDeclarationKind::Transparent {
        body: RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "add_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((1).into()))],
        },
    };
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("add_int arity mismatch is outside the NC6 supported subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_primitives_supported");
    assert!(err.reason.contains("arity 1"));
}
#[test]
fn nc8_certificate_rejects_add_int_non_literal_int_operand_shape() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "add-int-non-int-operand".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::PrimitiveCall {
            primitive: RuntimePrimitive {
                symbol: "add_int".to_string(),
                partiality: RuntimePartiality::Total,
            },
            args: vec![
                RuntimeExpr::Value(RuntimeValue::Bool(true)),
                RuntimeExpr::Value(RuntimeValue::Int((1).into())),
            ],
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((2).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("add_int non-literal-Int operands are outside the NC8 subset");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_primitives_supported");
    assert!(err.reason.contains("non-literal-Int operand"));
}
#[test]
fn nc8_certificate_rejects_add_int_var_bound_to_bool_payload() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "add-int-var-bound-to-bool".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Construct {
                constructor: "ctor:fixture::BoolBox::Box".to_string(),
                args: vec![RuntimeExpr::Value(RuntimeValue::Bool(true))],
            }),
            cases: vec![RuntimeMatchCase {
                constructor: "ctor:fixture::BoolBox::Box".to_string(),
                binders: 1,
                body: RuntimeExpr::PrimitiveCall {
                    primitive: RuntimePrimitive {
                        symbol: "add_int".to_string(),
                        partiality: RuntimePartiality::Total,
                    },
                    args: vec![
                        RuntimeExpr::Var(0),
                        RuntimeExpr::Value(RuntimeValue::Int((1).into())),
                    ],
                },
            }],
            default: RuntimeTrap {
                code: RuntimeTrapCode::PatternMatchFailure,
                message: "unused default".to_string(),
            },
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((2).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("add_int variable operands are outside the first NC8 validator");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Match"));
}
#[test]
fn nc8_certificate_rejects_top_level_var_example() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "top-level-var".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Var(0),
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((0).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("unbound var is outside the first NC8 validator");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Var"));
}
#[test]
fn nc8_certificate_rejects_project_from_non_record_example() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "project-from-int".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Project {
            record: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
            field: "x".to_string(),
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("project is outside the first NC8 validator");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Project"));
}
#[test]
fn nc8_certificate_rejects_top_level_observable_closure() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.examples = vec![RuntimeExample {
        name: "top-level-closure".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Closure {
            captures: Vec::new(),
            params: Vec::new(),
            body: Box::new(RuntimeExpr::Value(RuntimeValue::Int((1).into()))),
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((1).into())),
    }];
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("closure is outside the first NC8 validator");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Closure"));
}
#[test]
fn nc8_certificate_rejects_var_in_reachable_transparent_declaration() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    program.declarations[0].kind = RuntimeDeclarationKind::Transparent {
        body: RuntimeExpr::Var(0),
    };
    let certificate = RuntimeArtifactCertificate::supported_runtime_artifact_for(&program);

    let err = validate_supported_runtime_artifact_certificate(&program, &certificate)
        .expect_err("transparent declaration var is outside the first NC8 validator");

    assert_eq!(err.stage, RuntimeArtifactValidationStage::ClaimRecompute);
    assert_eq!(err.fact, "all_runtime_expressions_supported");
    assert!(err.reason.contains("Var"));
}
#[test]
fn missing_lowerability_metadata_rejects_before_backend_lowering() {
    let program = seed_program_with_lowerability(None);

    let err = run_nc6_seed_examples(&program).expect_err("missing metadata rejects");

    assert!(matches!(
        err,
        CraneliftBackendError::Unsupported(UnsupportedLowering {
            construct: "RuntimeProgram",
            ..
        })
    ));
}
#[test]
fn reachable_unsupported_metadata_rejects_before_backend_lowering() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    let symbol = program.declarations[0].symbol.clone();
    program
        .erased_core
        .metadata
        .unsupported
        .insert(symbol, b"unsupported target".to_vec());

    let err = run_nc6_seed_examples(&program).expect_err("unsupported metadata rejects");

    assert!(matches!(
        err,
        CraneliftBackendError::Unsupported(UnsupportedLowering {
            construct: "RuntimeProgram",
            ..
        })
    ));
}
#[test]
fn reachable_declaration_effect_metadata_rejects_before_backend_lowering() {
    for lane in [
        "effects",
        "capabilities",
        "runtime_checks",
        "assumptions",
        "assumption_trust_metadata",
        "trusted_base_delta",
    ] {
        let mut program =
            seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
        let target = program.declarations[0].symbol.clone();
        match lane {
            "effects" => {
                program.declarations[0]
                    .metadata
                    .effects
                    .insert("Console".to_string());
            }
            "capabilities" => {
                program.declarations[0]
                    .metadata
                    .capabilities
                    .insert("cap:Console".to_string());
            }
            "runtime_checks" => {
                program.declarations[0]
                    .metadata
                    .runtime_checks
                    .insert("check:Console".to_string());
            }
            "assumptions" => {
                program.declarations[0]
                    .metadata
                    .assumptions
                    .insert("assume:Console".to_string());
            }
            "assumption_trust_metadata" => {
                program.declarations[0]
                    .metadata
                    .assumption_trust_metadata
                    .insert(
                        "assume:Console".to_string(),
                        RuntimeAssumptionTrustMetadata {
                            kind: RuntimeAssumptionTrustKind::Declassify,
                            target,
                            affects_runtime_meaning: true,
                        },
                    );
            }
            "trusted_base_delta" => {
                program.declarations[0]
                    .metadata
                    .trusted_base_delta
                    .insert("assume:Console".to_string());
            }
            _ => unreachable!("test lanes are exhaustive"),
        }

        let err = match run_nc6_seed_examples(&program) {
            Ok(_) => panic!("expected {lane} metadata to reject"),
            Err(err) => err,
        };

        assert!(matches!(
            err,
            CraneliftBackendError::Unsupported(UnsupportedLowering {
                construct: "RuntimeProgram",
                ..
            })
        ));
    }
}
#[test]
fn reachable_package_effect_metadata_rejects_before_backend_lowering() {
    for lane in ["effects", "capabilities", "runtime_checks"] {
        let mut program =
            seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
        match lane {
            "effects" => {
                program
                    .erased_core
                    .metadata
                    .effects
                    .insert("Console".to_string());
            }
            "capabilities" => {
                program
                    .erased_core
                    .metadata
                    .capabilities
                    .insert("cap:Console".to_string());
            }
            "runtime_checks" => {
                program
                    .erased_core
                    .metadata
                    .runtime_checks
                    .insert("check:Console".to_string());
            }
            _ => unreachable!("test lanes are exhaustive"),
        }

        let err = match run_nc6_seed_examples(&program) {
            Ok(_) => panic!("expected package {lane} metadata to reject"),
            Err(err) => err,
        };

        assert!(matches!(
            err,
            CraneliftBackendError::Unsupported(UnsupportedLowering {
                construct: "RuntimeProgram",
                ..
            })
        ));
    }
}
#[test]
fn reachable_effectful_checked_core_metadata_rejects_before_backend_lowering() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    let symbol = program.declarations[0].symbol.clone();
    program
        .erased_core
        .metadata
        .checked_core
        .effects_foreign_metadata
        .insert(
            symbol,
            RuntimeEffectsForeignAuditMetadata {
                declared_effects: BTreeSet::from(["Console".to_string()]),
                capabilities: BTreeSet::from(["cap:Console".to_string()]),
                foreign_symbol: None,
                boundary: RuntimeEffectBoundary::Effectful,
                runtime_checks: BTreeSet::from(["check:Console".to_string()]),
                lowerability: RuntimeLowerabilityStatus::Supported,
            },
        );

    let err =
        run_nc6_seed_examples(&program).expect_err("effectful checked-core metadata must reject");

    assert!(matches!(
        err,
        CraneliftBackendError::Unsupported(UnsupportedLowering {
            construct: "RuntimeProgram",
            ..
        })
    ));
}
#[test]
fn reachable_foreign_checked_core_metadata_rejects_before_backend_lowering() {
    let mut program = seed_program_with_lowerability(Some(RuntimeLowerabilityStatus::Supported));
    let symbol = program.declarations[0].symbol.clone();
    program
        .erased_core
        .metadata
        .checked_core
        .effects_foreign_metadata
        .insert(
            symbol,
            RuntimeEffectsForeignAuditMetadata {
                declared_effects: BTreeSet::new(),
                capabilities: BTreeSet::new(),
                foreign_symbol: Some("host.fixture.foreign".to_string()),
                boundary: RuntimeEffectBoundary::Foreign,
                runtime_checks: BTreeSet::new(),
                lowerability: RuntimeLowerabilityStatus::Supported,
            },
        );

    let err =
        run_nc6_seed_examples(&program).expect_err("foreign checked-core metadata must reject");

    assert!(matches!(
        err,
        CraneliftBackendError::Unsupported(UnsupportedLowering {
            construct: "RuntimeProgram",
            ..
        })
    ));
}

// ── `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` controls ─────────────────────
//
// The boundary this node lands is **structural in the call graph**: a
// package-backed compile resolves its authority through the fail-closed lane,
// and a synthetic hand-built program reaches the same lowering only by naming
// its authority at the call. These controls check the two halves that a test
// profile can see. The other two halves — that the synthetic entrypoint does
// not exist in a production build, and that omitting its authority argument
// fails rather than defaulting — are **compilation** facts, checked by the
// compilation-boundary controls in `scripts/` and recorded in the handback,
// because a `cargo test` run is structurally blind to both.

/// A body that constructs a Peano `Nat` out of the legacy spellings, so the
/// lowering's constructor dispatch actually consults `nat_zero` / `nat_suc`.
///
/// The control below turns on that consultation: an authority naming a
/// different package must change what is emitted.
fn nat_construct_body() -> RuntimeExpr {
    RuntimeExpr::Construct {
        constructor: "ctor:prelude::Nat::Suc".to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: "ctor:prelude::Nat::Zero".to_string(),
            args: Vec::new(),
        }],
    }
}

/// Control (a): a package-backed program carrying no role record is refused
/// **before the inner lowering is entered**, not merely refused.
///
/// The refusal itself is the weak half — an error can be produced anywhere.
/// The discriminating half is the sentinel: `arm_lowering_entry_sentinel`
/// survives the call only if `compile_expr_into_module_with_root_projection`
/// was never reached, and planning is invoked from inside that function.
#[test]
fn a_package_backed_program_without_a_role_record_refuses_before_lowering() {
    let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((5).into()));
    let body = total_primitive(
        "add_int",
        vec![
            RuntimeExpr::Value(RuntimeValue::Int((2).into())),
            RuntimeExpr::Value(RuntimeValue::Int((3).into())),
        ],
    );
    let program = nc22_program_with_body(body, observation);
    let run_report = evaluate_runtime_ir_example(
        &program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("the runtime-IR evaluator runs the fixture");

    // This program carries no `checked_core.runtime_symbols` record, which is
    // exactly the state a package-backed compile must refuse.
    assert!(
        program
            .erased_core
            .metadata
            .checked_core
            .runtime_symbols
            .is_none(),
        "the fixture must carry NO role record, or this control is about something else"
    );

    // ── NEGATIVE HALF: the production entrypoint refuses before lowering ─────
    crate::cranelift_backend::lowering::core::arm_lowering_entry_sentinel();
    let refused = run_runtime_ir_report_with_cranelift(
        &program,
        run_report.clone(),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
    );
    assert!(
        matches!(
            refused.verdict,
            NativeRuntimeIrComparisonVerdict::Unsupported {
                construct: "checked-role-authority",
                ..
            }
        ),
        "a record-less package-backed program must be refused by the authority lane, got {:?}",
        refused.verdict
    );
    assert!(
        !crate::cranelift_backend::lowering::core::lowering_was_entered(),
        "the refusal happened only AFTER the inner lowering was entered, so it did not precede \
         planning -- the gate is in the wrong place"
    );
    assert!(refused.native.is_none(), "no native side may have run");

    // ── POSITIVE CONTROL ON THE SENTINEL ────────────────────────────────────
    // Without this, `!lowering_was_entered()` above would also hold if the
    // sentinel simply never flipped -- for instance if the epoch reset moved,
    // or if the fixture failed for an unrelated reason before any compile. The
    // same program, same report, differing only in HOW the authority is
    // supplied, must reach lowering.
    crate::cranelift_backend::lowering::core::arm_lowering_entry_sentinel();
    let ran = run_synthetic_runtime_ir_report_with_cranelift(
        &program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );
    assert_eq!(
        ran.verdict,
        NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement {
            stage: NativeDifferentialStage::RuntimeIrNativeCompare,
        },
        "the synthetic entrypoint must compile the same program once authority is named"
    );
    assert!(
        crate::cranelift_backend::lowering::core::lowering_was_entered(),
        "the sentinel never flipped even on a successful compile, so the negative half above \
         asserted nothing"
    );
}

/// Control (b): the synthetic entrypoint **consumes** the authority it is
/// handed, rather than accepting it and lowering against something else.
///
/// This is the control the previous attempt at this node lacked. Threading an
/// authority argument through five fixture builders left all 38 tests red and
/// produced five `unused variable` warnings, because the value was accepted and
/// never read. A required parameter proves a caller *supplied* something; only
/// a behavioural difference proves the callee *used* it.
#[test]
fn the_synthetic_entrypoint_consumes_the_authority_it_is_given() {
    let observation = RuntimeObservation::Returned(RuntimeGroundValue::Int((0).into()));
    let program = nc22_program_with_body(nat_construct_body(), observation);
    let run_report = evaluate_runtime_ir_example(
        &program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("the runtime-IR evaluator runs the Nat fixture");

    let legacy = crate::native_process_authority::synthetic_test_legacy_authority();
    // Same authority in every role EXCEPT the Peano pair, which now names a
    // different package. Nothing else differs between the two emissions.
    let mut foreign = legacy.clone();
    foreign.nat_zero = "ctor:other_package::Nat::Zero".to_string();
    foreign.nat_suc = "ctor:other_package::Nat::Suc".to_string();
    assert_ne!(
        legacy.nat_zero, foreign.nat_zero,
        "the two authorities must actually differ, or this control compares a thing with itself"
    );

    let with_legacy = emit_synthetic_runtime_ir_object_with_cranelift(
        &program,
        &run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        "ken_d1b_role_c1_authority_probe",
        &legacy,
    );
    let with_foreign = emit_synthetic_runtime_ir_object_with_cranelift(
        &program,
        &run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        "ken_d1b_role_c1_authority_probe",
        &foreign,
    );

    // POSITIVE CONTROL: the fixture must genuinely compile under the authority
    // it was written for, or "the two differ" would hold for the boring reason
    // that neither ever worked.
    let legacy_artifact = with_legacy
        .as_ref()
        .expect("the Nat fixture compiles under the authority whose spellings it uses");

    let differs = match &with_foreign {
        Ok(foreign_artifact) => foreign_artifact.object_hash != legacy_artifact.object_hash,
        // A refusal is also consumption: the authority reached the lowering and
        // changed the outcome.
        Err(_) => true,
    };
    assert!(
        differs,
        "emitting the SAME program under two DIFFERENT authorities produced byte-identical \
         output, so the authority argument was ignored -- exactly the failure the previous \
         builder-parameter threading had"
    );
}

// ---- RT-IR-EVALUATOR-CALL-ARGUMENT-ORDER: `AC-1` ---------------------------
//
// Erasure and Cranelift bind a call so that `Var(0)` is the LAST argument and
// the captures follow the parameters in declaration order
// (`lowering/units.rs` `define_unit_body`: `reverse(params) ++ captures`). The
// runtime-IR evaluator must bind the same way, or its agreement with native
// on a multi-parameter call is agreement on the wrong value. Each row runs the
// evaluator and native on one program and requires agreement; the expected
// value is native's, never a hand-written constant. Each row also shows from
// native alone that its body separates the orders it is about, so agreement
// is evidence rather than a coincidence of a symmetric body.

fn call_order_int(value: i64) -> RuntimeExpr {
    RuntimeExpr::Value(RuntimeValue::Int(value.into()))
}

/// `digits[0]*1000 + digits[1]*100 + digits[2]*10 + digits[3]`: injective on
/// single-digit operands, so a swap of any two positions changes the result.
fn call_order_place_value(digits: [RuntimeExpr; 4]) -> RuntimeExpr {
    let [thousands, hundreds, tens, units] = digits;
    let scaled = |digit: RuntimeExpr, scale: i64| {
        total_primitive("mul_int", vec![digit, call_order_int(scale)])
    };
    total_primitive(
        "add_int",
        vec![
            total_primitive(
                "add_int",
                vec![scaled(thousands, 1000), scaled(hundreds, 100)],
            ),
            total_primitive("add_int", vec![scaled(tens, 10), units]),
        ],
    )
}

/// A program whose example runs `main`, with `helpers` beside it. The example's
/// recorded observation is a placeholder: the runtime-IR/native comparison
/// compares the two lanes with each other and does not consult it.
fn call_order_program(
    name: &str,
    main_body: RuntimeExpr,
    helpers: Vec<(String, RuntimeExpr)>,
) -> RuntimeProgram {
    let main = format!("decl:fixture::CallOrder::{name}");
    let declaration = |symbol: String, body: RuntimeExpr| RuntimeDeclaration {
        symbol,
        kind: RuntimeDeclarationKind::Transparent { body },
        metadata: RuntimeSymbolMetadata {
            lowerability: Some(RuntimeLowerabilityStatus::Supported),
            ..RuntimeSymbolMetadata::empty()
        },
    };
    let mut declarations = vec![declaration(main.clone(), main_body)];
    declarations.extend(
        helpers
            .into_iter()
            .map(|(symbol, body)| declaration(symbol, body)),
    );
    let mut metadata = RuntimeMetadata::default();
    for declaration in &declarations {
        metadata
            .lowerability
            .insert(declaration.symbol.clone(), RuntimeLowerabilityStatus::Supported);
    }
    RuntimeProgram {
        package_identity: format!("module:fixture::call-order::{name}"),
        core_semantic_hash: 0x0c11,
        artifact_hash: 0x0c12,
        erased_core: ErasedExecutableCore {
            symbols: declarations
                .iter()
                .map(|declaration| declaration.symbol.clone())
                .collect(),
            metadata,
        },
        declarations,
        examples: vec![RuntimeExample {
            name: format!("call-order-{name}"),
            checked_core_shape: "fixture call".to_string(),
            ir: RuntimeExpr::DeclarationRef { symbol: main },
            observation: RuntimeObservation::Returned(RuntimeGroundValue::Int((0).into())),
        }],
    }
}

/// Evaluator and native on the same program.
fn call_order_lanes(program: &RuntimeProgram) -> (RuntimeObservation, NativeRuntimeIrComparisonReport) {
    let run_report = evaluate_runtime_ir_example(
        program,
        &program.examples[0],
        &RuntimeIrSeedEnvironment::empty(),
    )
    .expect("runtime-IR evaluator runs the call-order program");
    let evaluated = run_report.observation.observation.clone();
    let report = run_synthetic_runtime_ir_report_with_cranelift(
        program,
        run_report,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        &crate::native_process_authority::synthetic_test_legacy_authority(),
    );
    (evaluated, report)
}

fn call_order_native(program: &RuntimeProgram) -> RuntimeObservation {
    call_order_lanes(program)
        .1
        .native
        .expect("native side ran")
        .observation
}

/// The evaluator agrees with native, and native returned a value.
fn assert_call_order_agreement(program: &RuntimeProgram) -> RuntimeObservation {
    let (evaluated, report) = call_order_lanes(program);
    assert_eq!(
        report.verdict,
        NativeRuntimeIrComparisonVerdict::RuntimeIrNativeAgreement {
            stage: NativeDifferentialStage::RuntimeIrNativeCompare,
        },
        "evaluator and native disagree on {}",
        program.package_identity
    );
    let native = report.native.expect("native side ran");
    assert!(
        matches!(native.observation, RuntimeObservation::Returned(_)),
        "native did not return a value: {:?}",
        native.observation
    );
    assert_eq!(evaluated, native.observation);
    assert_eq!(native.trust.fidelity, NativeFidelity::F1RuntimeIrEvaluatorAgreement);
    native.observation
}

/// A plain two-parameter declaration, `f p0 p1 = place_value(p0, p1, 0, 0)`,
/// applied as `f 1 2` through a `DeclarationRef`.
fn two_parameter_declaration_program(name: &str, args: [i64; 2]) -> RuntimeProgram {
    let callee = format!("decl:fixture::CallOrder::{name}_f");
    // Native binding: `Var(0)` = p1 (the last parameter), `Var(1)` = p0.
    let body = RuntimeExpr::LexicalClosure {
        captures: Vec::new(),
        params: vec!["p0".to_string(), "p1".to_string()],
        body: Box::new(call_order_place_value([
            RuntimeExpr::Var(1),
            RuntimeExpr::Var(0),
            call_order_int(0),
            call_order_int(0),
        ])),
    };
    let main = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::DeclarationRef {
            symbol: callee.clone(),
        }),
        args: args.iter().copied().map(call_order_int).collect(),
    };
    call_order_program(name, main, vec![(callee, body)])
}

#[test]
fn call_order_two_parameter_declaration_evaluator_matches_native() {
    let program = two_parameter_declaration_program("declaration", [1, 2]);
    let agreed = assert_call_order_agreement(&program);
    // Native alone: exchanging the arguments changes the result, so the row
    // separates the two parameter orders.
    let exchanged = two_parameter_declaration_program("declaration_exchanged", [2, 1]);
    assert_ne!(agreed, call_order_native(&exchanged));
}

/// A closure with captures `[c0, c1]` and params `[p0, p1]`, applied to two
/// distinct arguments, whose body observes all four positions injectively:
/// `place_value(p0, p1, c0, c1)`.
fn two_capture_closure_program(name: &str, captures: [i64; 2], args: [i64; 2]) -> RuntimeProgram {
    // Native binding: `Var(0)` = p1, `Var(1)` = p0, `Var(2)` = c0, `Var(3)` = c1.
    let closure = RuntimeExpr::LexicalClosure {
        captures: captures.iter().copied().map(call_order_int).collect(),
        params: vec!["p0".to_string(), "p1".to_string()],
        body: Box::new(call_order_place_value([
            RuntimeExpr::Var(1),
            RuntimeExpr::Var(0),
            RuntimeExpr::Var(2),
            RuntimeExpr::Var(3),
        ])),
    };
    let main = RuntimeExpr::Call {
        callee: Box::new(closure),
        args: args.iter().copied().map(call_order_int).collect(),
    };
    call_order_program(name, main, Vec::new())
}

#[test]
fn call_order_two_capture_closure_evaluator_matches_native() {
    let program = two_capture_closure_program("closure", [3, 4], [1, 2]);
    let agreed = assert_call_order_agreement(&program);
    // Native alone: exchanging the arguments, or exchanging the captures,
    // each changes the result, so the row separates both orders.
    let exchanged_args = two_capture_closure_program("closure_exchanged_args", [3, 4], [2, 1]);
    let exchanged_captures =
        two_capture_closure_program("closure_exchanged_captures", [4, 3], [1, 2]);
    assert_ne!(agreed, call_order_native(&exchanged_args));
    assert_ne!(agreed, call_order_native(&exchanged_captures));
}
