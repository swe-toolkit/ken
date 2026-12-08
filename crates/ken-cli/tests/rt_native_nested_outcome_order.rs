//! Chronological host-effect parity for an ignored bracket outcome.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_host::{ResourceKindV1, ResourceSettlementOutcomeV1};
use ken_runtime::{
    CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, ConsoleStreamV1, EffectObservation,
};

const VIGNORE: &str = include_str!("fixtures/nested_outcome_vignore.ken");

fn ordered_stream(observation: &EffectObservation) -> Vec<u8> {
    let mut stream = Vec::new();
    for event in &observation.effect_trace {
        match &event.request {
            CanonicalRequestV1::ResourceRelease => {
                let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(settlement)) =
                    &event.outcome
                else {
                    panic!("directory release did not succeed: {event:?}");
                };
                assert_eq!(settlement.resource_kind, ResourceKindV1::FsHandle);
                assert_eq!(settlement.outcome, ResourceSettlementOutcomeV1::Released);
                stream.extend_from_slice(b"release directory\n");
            }
            CanonicalRequestV1::ConsoleWrite {
                stream: ConsoleStreamV1::Stdout,
                bytes,
            } => {
                assert_eq!(
                    event.outcome,
                    CanonicalOutcomeV1::Success(CanonicalReplyV1::Unit)
                );
                stream.extend_from_slice(bytes);
            }
            _ => {}
        }
    }
    stream
}

/// Durable invariant. MEASURED: the completed release and the continuation's
/// ConsoleWrite bytes in one ordered host-effect trace. CLAIMED: the directory
/// release precedes its ignored-outcome continuation. GAP: this vignore shape
/// does not cover other bracket families or failures to release.
#[test]
fn ignored_directory_outcome_releases_before_continuation_output() {
    // The initial harness worker overflowed; an explicit 4096 KiB passed
    // with RUST_MIN_STACK unset. Add 4096 KiB of headroom, not a stack pin.
    std::thread::Builder::new()
        .name("nested-outcome-vignore".to_owned())
        .stack_size(8192 * 1024)
        .spawn(assert_ignored_directory_outcome_order)
        .expect("spawn vignore worker")
        .join()
        .expect("vignore worker result");
}

fn assert_ignored_directory_outcome_order() {
    let artifacts = tempfile::tempdir().expect("native artifacts directory");
    let native_root = tempfile::tempdir().expect("native root");
    let interpreter_root = tempfile::tempdir().expect("interpreter root");
    for root in [&native_root, &interpreter_root] {
        std::fs::create_dir(root.path().join("src")).expect("directory to acquire");
    }
    let catalog_roots =
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let output = ken_cli::build_native_program_with_roots(
        VIGNORE,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        "nested-outcome-vignore",
        artifacts.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("build the ignored-outcome fixture");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: native_root.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("observe native host effects");
    let mut host = ken_interp::PosixHost::new_at(interpreter_root.path());
    let reference = ken_cli::run_program_effect_observation(
        VIGNORE,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        &[],
        &[],
        interpreter_root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("observe interpreter host effects");

    let reference_stream = ordered_stream(&reference);
    let native_stream = ordered_stream(&native);
    assert_eq!(reference.exit_status, 0);
    assert_eq!(native.exit_status, reference.exit_status);
    assert_eq!(reference.stdout, b"directory after\ndone\n");
    assert_eq!(native.stdout, reference.stdout);
    assert_eq!(native.stderr, reference.stderr);
    assert_eq!(reference.terminal_error, None);
    assert_eq!(native.terminal_error, reference.terminal_error);
    assert_eq!(
        reference_stream,
        b"release directory\ndirectory after\ndone\n"
    );
    assert_eq!(
        native_stream,
        reference_stream,
        "release/continuation chronology: native {:?}, interpreter {:?}",
        String::from_utf8_lossy(&native_stream),
        String::from_utf8_lossy(&reference_stream),
    );
}
