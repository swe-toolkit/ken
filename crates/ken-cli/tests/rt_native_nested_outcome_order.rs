//! Chronological host-effect parity for ignored and tail bracket outcomes.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_host::{ResourceKindV1, ResourceSettlementOutcomeV1};
use ken_runtime::{
    CanonicalOutcomeV1, CanonicalReplyV1, CanonicalRequestV1, ConsoleStreamV1, EffectObservation,
};

#[path = "support/rt_native_nested_outcome_archived.rs"]
mod archived;

const VIGNORE: &str = include_str!("fixtures/nested_outcome_vignore.ken");

fn ordered_stream(
    observation: &EffectObservation,
    releases: &[(ResourceKindV1, &[u8])],
) -> Vec<u8> {
    let mut stream = Vec::new();
    let mut releases = releases.iter();
    for event in &observation.effect_trace {
        match &event.request {
            CanonicalRequestV1::ResourceRelease => {
                let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(settlement)) =
                    &event.outcome
                else {
                    panic!("resource release did not succeed: {event:?}");
                };
                let &(kind, label) = releases.next().expect("unexpected extra release");
                assert_eq!(settlement.resource_kind, kind);
                assert_eq!(settlement.outcome, ResourceSettlementOutcomeV1::Released);
                stream.extend_from_slice(b"release ");
                stream.extend_from_slice(label);
                stream.push(b'\n');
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
    assert!(releases.next().is_none(), "missing expected release");
    stream
}

/// Durable invariant. MEASURED: the completed release and the continuation's
/// ConsoleWrite bytes in one ordered host-effect trace. CLAIMED: the directory
/// release precedes its ignored-outcome continuation. GAP: this vignore shape
/// does not cover other bracket families or failures to release.
#[test]
fn ignored_directory_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        VIGNORE,
        ResourceKindV1::FsHandle,
        b"directory",
        b"release directory\ndirectory after\ndone\n",
        false,
    );
}

// MEASURED: the successful release and actual console bytes in trace order,
// plus exit and stream parity. CLAIMED: release precedes the selected
// continuation in each I (ignored) or T (main-tail) source below.
// GAP: these rows do not cover acquisition or release failures.

#[test]
fn ignored_directory_body_error_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_directory_err_i.ken"),
        ResourceKindV1::FsHandle,
        b"directory",
        b"release directory\ndirectory after\ndone\n",
        false,
    );
}

#[test]
fn tail_directory_body_error_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_directory_err_t.ken"),
        ResourceKindV1::FsHandle,
        b"directory",
        b"release directory\ndirectory ok\n",
        false,
    );
}

#[test]
fn ignored_read_resource_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_read_i.ken"),
        ResourceKindV1::FsHandle,
        b"resource",
        b"release resource\nresource after\ndone\n",
        true,
    );
}

#[test]
fn tail_read_resource_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_read_t.ken"),
        ResourceKindV1::FsHandle,
        b"resource",
        b"release resource\nresource ok\n",
        true,
    );
}

#[test]
fn ignored_buffer_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_buffer_i.ken"),
        ResourceKindV1::Buffer,
        b"buffer",
        b"release buffer\nbuffer after\ndone\n",
        false,
    );
}

/// The bracket is settled in an inner bind and `outer step` is written by the
/// outer one (RT-NATIVE-LEFT-NESTED-BIND-OVER-BRACKET).
#[test]
fn buffer_settled_in_an_inner_bind_releases_before_the_outer_step() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_buffer_left_nested.ken"),
        ResourceKindV1::Buffer,
        b"buffer",
        b"release buffer\nouter step\n",
        false,
    );
}

#[test]
fn tail_buffer_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_buffer_t.ken"),
        ResourceKindV1::Buffer,
        b"buffer",
        b"release buffer\nbuffer ok\n",
        false,
    );
}

#[test]
fn ignored_mapping_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_mapping_i.ken"),
        ResourceKindV1::Mapping,
        b"mapping",
        b"release mapping\nmapping after\ndone\n",
        false,
    );
}

#[test]
fn tail_mapping_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_mapping_t.ken"),
        ResourceKindV1::Mapping,
        b"mapping",
        b"release mapping\nmapping ok\n",
        false,
    );
}

#[test]
fn ignored_socket_outcome_releases_before_continuation_output() {
    assert_bracket_order(
        include_str!("fixtures/nested_outcome_socket_i.ken"),
        ResourceKindV1::SocketListener,
        b"sock",
        b"release sock\nsock after\ndone\n",
        false,
    );
}

/// Durable invariant. MEASURED: native and interpreter `ken run` agree on
/// exit status, stdout, stderr and terminal error, and both produce this
/// acquire/release/stdout chronology. CLAIMED: a nested bracket whose
/// continuation binds a write and then matches its outcome lowers natively
/// and runs the continuation's match on the bracket's real outcome. GAP: only
/// the `Ok` outcome of one directory bracket is observed.
#[test]
fn nested_bracket_continuation_binds_then_matches_outcome() {
    assert_directory_chronology(
        include_str!("fixtures/nested_continuation_g1.ken"),
        b"acquire src\nrelease src\none\nok\ndone\n",
    );
}

/// Durable invariant. As the row above, with the matched arms writing
/// procedure parameters captured from outside the bracket. CLAIMED: the
/// arm's write resolves the outer capture, not a binder inside the bracket.
/// GAP: the two captures are distinct only by value.
#[test]
fn nested_bracket_continuation_matches_into_outer_captures() {
    assert_directory_chronology(
        include_str!("fixtures/nested_continuation_g1_outer3.ken"),
        b"acquire src\nrelease src\none\nok\ndone\n",
    );
}

/// Durable invariant. MEASURED: as above, for a bracket bound in the tail of
/// a nested bracket's continuation. CLAIMED: the outer bracket releases
/// before the inner one is acquired, the inner bracket releases before its
/// continuation writes, and the program then completes. GAP: both brackets
/// open the same directory and have bodies that perform nothing.
#[test]
fn nested_bracket_continuation_opens_a_tail_bracket() {
    assert_directory_chronology(
        include_str!("fixtures/nested_continuation_g2.ken"),
        b"acquire src\nrelease src\nacquire src\nrelease src\ninner ok\ndone\n",
    );
}

/// Durable invariant. As the row above, with the inner bracket itself in
/// nested position, so the outer continuation still has output to write
/// after it. CLAIMED: that output follows the inner continuation's output.
/// GAP: as above.
#[test]
fn nested_bracket_continuation_opens_a_nested_bracket() {
    assert_directory_chronology(
        include_str!("fixtures/nested_continuation_g2_innernested.ken"),
        b"acquire src\nrelease src\nacquire src\nrelease src\ninner ok\nafter inner\ndone\n",
    );
}

/// Directory acquires, resource releases and stdout writes, in trace order.
fn directory_chronology(observation: &EffectObservation) -> Vec<u8> {
    let mut stream = Vec::new();
    for event in &observation.effect_trace {
        match &event.request {
            CanonicalRequestV1::FsOpenDirectory { .. } => {
                assert!(
                    matches!(event.outcome, CanonicalOutcomeV1::Success(_)),
                    "directory acquire did not succeed: {event:?}"
                );
                stream.extend_from_slice(b"acquire src\n");
            }
            CanonicalRequestV1::ResourceRelease => {
                let CanonicalOutcomeV1::Success(CanonicalReplyV1::ResourceSettlement(settlement)) =
                    &event.outcome
                else {
                    panic!("resource release did not succeed: {event:?}");
                };
                assert_eq!(settlement.resource_kind, ResourceKindV1::FsHandle);
                assert_eq!(settlement.outcome, ResourceSettlementOutcomeV1::Released);
                stream.extend_from_slice(b"release src\n");
            }
            CanonicalRequestV1::ConsoleWrite {
                stream: ConsoleStreamV1::Stdout,
                bytes,
            } => stream.extend_from_slice(bytes),
            _ => {}
        }
    }
    stream
}

fn assert_directory_chronology(source: &'static str, expected: &'static [u8]) {
    on_order_worker(move || observe_directory_chronology(source, expected));
}

fn observe_directory_chronology(source: &str, expected: &[u8]) {
    let artifacts = tempfile::tempdir().expect("native artifacts directory");
    let native_root = tempfile::tempdir().expect("native root");
    let interpreter_root = tempfile::tempdir().expect("interpreter root");
    for root in [&native_root, &interpreter_root] {
        std::fs::create_dir(root.path().join("src")).expect("directory to acquire");
    }
    let catalog_roots =
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut host = ken_interp::PosixHost::new_at(interpreter_root.path());
    let reference = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        &[],
        &[],
        interpreter_root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("observe interpreter host effects");
    assert_eq!(reference.exit_status, 0, "interpreter exit status");
    assert_eq!(reference.terminal_error, None);
    let reference_stream = directory_chronology(&reference);
    assert_eq!(
        reference_stream,
        expected,
        "interpreter chronology: observed {:?}, expected {:?}",
        String::from_utf8_lossy(&reference_stream),
        String::from_utf8_lossy(expected),
    );

    let output = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        "nested-continuation-order",
        artifacts.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("build the nested continuation fixture");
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
    assert_eq!(
        native.exit_status, reference.exit_status,
        "native exit status"
    );
    assert_eq!(native.stdout, reference.stdout, "native stdout");
    assert_eq!(native.stderr, reference.stderr, "native stderr");
    assert_eq!(native.terminal_error, reference.terminal_error);
    let native_stream = directory_chronology(&native);
    assert_eq!(
        native_stream,
        reference_stream,
        "acquire/release/continuation chronology: native {:?}, interpreter {:?}",
        String::from_utf8_lossy(&native_stream),
        String::from_utf8_lossy(&reference_stream),
    );
}

fn assert_bracket_order(
    source: &'static str,
    kind: ResourceKindV1,
    label: &'static [u8],
    expected: &'static [u8],
    seed_read_file: bool,
) {
    on_order_worker(move || observe_bracket_order(source, kind, label, expected, seed_read_file));
}

fn on_order_worker(observe: impl FnOnce() + Send + 'static) {
    // The initial harness worker overflowed; an explicit 4096 KiB passed
    // with RUST_MIN_STACK unset. Add 4096 KiB of headroom, not a stack pin.
    // Use the same 8192 KiB baseline for the other I and T rows. The four
    // nested-continuation rows also passed at an explicit 4096 KiB with
    // RUST_MIN_STACK unset, so the baseline gives them 4096 KiB of headroom.
    std::thread::Builder::new()
        .name("nested-outcome-order".to_owned())
        .stack_size(8192 * 1024)
        .spawn(observe)
        .expect("spawn bracket order worker")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}

fn observe_bracket_order(
    source: &str,
    kind: ResourceKindV1,
    label: &[u8],
    expected: &[u8],
    seed_read_file: bool,
) {
    let artifacts = tempfile::tempdir().expect("native artifacts directory");
    let native_root = tempfile::tempdir().expect("native root");
    let interpreter_root = tempfile::tempdir().expect("interpreter root");
    for root in [&native_root, &interpreter_root] {
        std::fs::create_dir(root.path().join("src")).expect("directory to acquire");
        if seed_read_file {
            std::fs::write(root.path().join("src/a.txt"), b"read fixture\n")
                .expect("file to acquire for Read");
        }
    }
    let catalog_roots =
        [std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut host = ken_interp::PosixHost::new_at(interpreter_root.path());
    let reference = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        &[],
        &[],
        interpreter_root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("observe interpreter host effects");

    let releases = [(kind, label)];
    let reference_stream = ordered_stream(&reference, &releases);
    assert_eq!(reference.exit_status, 0, "interpreter exit status");
    assert_eq!(reference.terminal_error, None);
    assert_eq!(
        reference_stream,
        expected,
        "interpreter chronology: observed {:?}, expected {:?}",
        String::from_utf8_lossy(&reference_stream),
        String::from_utf8_lossy(expected),
    );
    let expected_stdout = expected.splitn(2, |&byte| byte == b'\n').nth(1).unwrap();
    assert_eq!(reference.stdout, expected_stdout);

    let output = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog_roots,
        "nested-outcome-order",
        artifacts.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("build the bracket order fixture");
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
    assert_eq!(
        native.exit_status, reference.exit_status,
        "native exit status"
    );
    assert_eq!(native.stdout, reference.stdout, "native stdout");
    assert_eq!(native.stderr, reference.stderr, "native stderr");
    assert_eq!(native.terminal_error, reference.terminal_error);
    let native_stream = ordered_stream(&native, &releases);
    assert_eq!(
        native_stream,
        reference_stream,
        "release/continuation chronology: native {:?}, interpreter {:?}",
        String::from_utf8_lossy(&native_stream),
        String::from_utf8_lossy(&reference_stream),
    );
}
