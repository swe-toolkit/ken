//! Spec 38 §1.7.1 and §1.13: checked thaw and early stream release.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_host::{
    CanonicalOutcomeV1 as Outcome, CanonicalReplyV1 as Reply, CanonicalRequestV1 as Request,
    HostOpV1 as Op, ResourceBindingRole as Role, ResourceErrorV1, SemanticErrorV1,
};
use std::io::Read;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const THAW: &str = "buffer_thaw.ken";
const THAW_ONLY: &str = "buffer_thaw_only.ken";
const SEND: &str = "buffer_thaw_send.ken";
const CLOSE: &str = "stream_early_close.ken";
const REPEAT_CLOSE: &str = "stream_repeat_close.ken";
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn timed(executable: impl AsRef<Path>) -> Command {
    // A deadlock watchdog, not a success timing assertion. In particular a
    // missing close keeps the peer's receive waiting instead of returning EOF.
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "360s"])
        .arg(executable.as_ref());
    command.env_remove("RUST_MIN_STACK");
    command
}

fn execute(source: &Path, root: &Path, args: &[&str]) -> Output {
    timed(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root)
        .arg("run")
        .arg(source)
        .arg("--")
        .args(args)
        .output()
        .expect("Ken interpreter command")
}

fn native_build(name: &str, artifacts: &Path, root: &Path) -> Output {
    let profile = root.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    timed(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture(name))
        .arg(artifacts)
        .arg(profile)
        .output()
        .expect("Ken native build command")
}

fn assert_success(case: &str, output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{case}: {output:?}");
}

fn build_artifact(name: &str, artifacts: &Path, root: &Path) -> PathBuf {
    let native = native_build(name, artifacts, root);
    assert_success(name, &native);
    let artifact = PathBuf::from(String::from_utf8(native.stdout).unwrap().trim());
    assert!(artifact.starts_with(artifacts) && artifact.is_file());
    artifact
}

fn assert_parity(name: &str, interpreted: &Output, native: &Output) {
    assert_success(name, interpreted);
    assert_success(name, native);
    assert_eq!(native.status, interpreted.status, "{name}: status");
    assert_eq!(native.stdout, interpreted.stdout, "{name}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{name}: stderr");
}

/// Durable invariant. MEASURED: the checked client's exit encodes exact
/// bytes and span length, a capacity boundary, InvalidBounds with unchanged
/// bytes, the same-range foreign-acquisition refusal, window replacement,
/// and Closed after settlement. The trace independently counts and binds
/// the three accepted thaws and the post-settlement request. CLAIMED: bounds
/// refusals precede dispatch and minting preserves acquisition and extent.
/// GAP: the native lane is measured separately; this does not expose memory.
#[test]
fn thaw_copies_exact_range_without_dispatching_invalid_admissions() {
    let root = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(fixture(THAW)).unwrap();
    let mut host = ken_interp::PosixHost::new_at(root.path());
    let observed = ken_cli::run_program_effect_observation(
        &source,
        ken_cli::SourceFormat::Ken,
        &[repo().join("catalog/packages")],
        &[],
        &[],
        root.path().as_os_str().as_encoded_bytes(),
        &mut host,
    )
    .expect("checked thaw client");
    assert_eq!(
        observed.exit_status, 0,
        "checked thaw outcome: {observed:?}"
    );
    let effects: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| event.operation == Op::BufferThaw)
        .collect();
    let requests: Vec<_> = effects.iter().map(|event| event.request.clone()).collect();
    assert_eq!(
        requests,
        [
            Request::BufferThaw {
                start: 11,
                bytes: b"hello".to_vec()
            },
            Request::BufferThaw {
                start: 11,
                bytes: b"world".to_vec()
            },
            Request::BufferThaw {
                start: 2,
                bytes: b"hello".to_vec()
            },
            Request::BufferThaw {
                start: 2,
                bytes: b"stale".to_vec()
            },
        ],
        "invalid prelude admissions must not reach the operation seam"
    );
    for event in &effects[..3] {
        assert_eq!(event.outcome, Outcome::Success(Reply::Unit));
        assert!(matches!(
            event.resource_bindings.as_slice(),
            [(Role::Target, _)]
        ));
        assert!(event.capability.is_none());
    }
    assert_ne!(effects[0].resource_bindings, effects[1].resource_bindings);
    assert_eq!(effects[0].resource_bindings, effects[2].resource_bindings);
    assert_eq!(
        effects[3].outcome,
        Outcome::Error(SemanticErrorV1::Resource(ResourceErrorV1::Closed))
    );
    assert!(effects[3].resource_bindings.is_empty());
}

/// Durable invariant. MEASURED: both lanes thaw the full argument and send
/// its span; an independent peer reads the exact payload through EOF in each.
/// CLAIMED: carried Bytes reach the stream unchanged via thaw. GAP: this is
/// one small send, not a write-all contract across partial writes.
#[test]
fn thawed_argv_bytes_reach_independent_stream_peer_in_both_lanes() {
    let root = tempfile::Builder::new()
        .prefix("ken-thaw-")
        .tempdir_in("/tmp")
        .unwrap();
    let path = root.path().join("peer.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let artifacts = tempfile::tempdir_in(root.path()).unwrap();
    let artifact = build_artifact(SEND, artifacts.path(), root.path());
    let args = [path.to_str().unwrap(), "xQy"];
    let read_peer = |lane| {
        let (mut peer, _) = listener.accept().expect("the client connected");
        peer.set_read_timeout(Some(std::time::Duration::from_secs(120)))
            .unwrap();
        let mut bytes = Vec::new();
        peer.read_to_end(&mut bytes).expect("payload through EOF");
        assert_eq!(bytes, b"xQy", "{lane}: peer payload");
    };
    let interpreted = execute(&fixture(SEND), root.path(), &args);
    assert_success("interpreter thaw and send", &interpreted);
    read_peer("interpreter");
    let native = timed(artifact)
        .current_dir(root.path())
        .args(args)
        .output()
        .unwrap();
    assert_parity(SEND, &interpreted, &native);
    read_peer("native");
}

/// Durable invariant. MEASURED: the peer observes ReadEof while inside the
/// accept body, and the enclosing accept bracket returns ResourceBracketOk.
/// CLAIMED: the early close produces EOF without waiting for bracket
/// settlement, and settlement then succeeds. GAP: the repeat-close and
/// post-close uses are separate.
#[test]
fn close_socket_peer_reads_eof_before_accept_bracket_settles() {
    let root = tempfile::tempdir().unwrap();
    assert_success(
        "peer EOF before settlement",
        &execute(&fixture(CLOSE), root.path(), &[]),
    );
}

/// Durable invariant. MEASURED: same first close and live peer, followed by a
/// repeat close, valid-span send, and valid-window receive on the closed end.
/// CLAIMED: each later use yields Closed. GAP: this is one SocketStream
/// lineage, not an inventory of unrelated resource kinds.
#[test]
fn repeat_close_and_post_close_send_and_receive_are_closed() {
    let root = tempfile::tempdir().unwrap();
    assert_success(
        "after-close operations",
        &execute(&fixture(REPEAT_CLOSE), root.path(), &[]),
    );
}

/// Durable invariant. MEASURED: the same early-close/EOF/bracket program
/// builds and exits successfully on native too. CLAIMED: generic release
/// lowers for SocketStream. GAP: this does not exercise BufferThaw.
#[test]
fn close_socket_peer_eof_and_settlement_are_native() {
    let root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let native = native_build(CLOSE, out.path(), root.path());
    assert_success("close-only native build", &native);
    let artifact = PathBuf::from(String::from_utf8(native.stdout).unwrap().trim());
    assert!(artifact.starts_with(out.path()) && artifact.is_file());
    let output = timed(artifact).current_dir(root.path()).output().unwrap();
    assert_success("native peer EOF before settlement", &output);
}

/// Durable invariant. MEASURED: both lanes accept the same sequence of
/// thaw, range readback, invalid admissions, and stale-handle checks.
/// CLAIMED: the native lane preserves the checked program's outcomes.
/// GAP: the interpreter trace above independently measures non-dispatch.
#[test]
fn thaw_ranges_and_resource_outcomes_match_in_both_lanes() {
    let root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let artifact = build_artifact(THAW, out.path(), root.path());
    let interpreted = execute(&fixture(THAW), root.path(), &[]);
    let native = timed(artifact).current_dir(root.path()).output().unwrap();
    assert_parity(THAW, &interpreted, &native);
}

/// Durable invariant. MEASURED: a single valid thaw succeeds in both lanes
/// with the same outputs and exit. CLAIMED: the suspended continuation can
/// consume a real thaw response. GAP: the independent peer checks the bytes.
#[test]
fn thaw_only_succeeds_in_both_lanes() {
    let root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let artifact = build_artifact(THAW_ONLY, out.path(), root.path());
    let interpreted = execute(&fixture(THAW_ONLY), root.path(), &[]);
    let native = timed(artifact).current_dir(root.path()).output().unwrap();
    assert_parity(THAW_ONLY, &interpreted, &native);
}
