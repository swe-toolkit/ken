#![cfg(target_os = "linux")]

const SOURCE: &str = include_str!("fixtures/rt_native_decision_normalization_singleton.ken");

/// Promise class: durable invariant. Source:
/// `spec/40-runtime/47-erasure-runtime-ir.md` §1 and §5,
/// `spec/40-runtime/45-native-backend.md` §4, and
/// `spec/40-runtime/42-evaluation.md` §5. MEASURED: both executors return 12
/// without a terminal error. CLAIMED: the non-normal singleton membership
/// proof does not affect the process observation through a recursive call.
/// THE GAP: parity alone does not establish that normalization skipped the
/// proof; the A2 changed-body comparison measures that separately.
/// Maintenance: remain green across normalization/backend strategies that
/// preserve observations; fail if the native and interpreter observations
/// diverge.
#[test]
fn singleton_decision_non_normal_proof_matches_native_and_interpreter() {
    let roots =
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut host = ken_interp::CaptureHost::new(Vec::new());
    let interpreted = ken_cli::run_program_effect_observation(
        SOURCE,
        ken_cli::SourceFormat::Ken,
        &roots,
        &[b"ken".to_vec()],
        &[],
        b"/",
        &mut host,
    )
    .expect("interpreter must run singleton membership decision");
    assert_eq!(interpreted.terminal_error, None);
    assert_eq!(interpreted.exit_status, 12);

    let root = tempfile::Builder::new()
        .prefix("ken-rt-native-decision-normalization-")
        .tempdir()
        .expect("native output directory");
    let output = ken_cli::build_native_program_with_roots(
        SOURCE,
        ken_cli::SourceFormat::Ken,
        &roots,
        "native-program",
        root.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("native build must succeed with the erased membership proof");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("native artifact must run singleton membership decision");
    assert_eq!(native, interpreted);
}
