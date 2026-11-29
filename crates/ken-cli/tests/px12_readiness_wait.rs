//! Interpreter observations and native refusal for spec 38 §1.16.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const PAIRS: &str = "px12_readiness_pairs.ken";
const EXPIRY: &str = "px12_readiness_expiry.ken";
const CHILD: &str = "px12_readiness_child.ken";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn assert_success(name: &str, output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{name}: {output:?}"
    );
}

fn run(name: &str, cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .arg("run")
        .arg(fixture(name))
        .output()
        .unwrap()
}

/// Durable invariant. MEASURED: the listener sees a queued connection, the
/// idle pairs expire at a clock-derived deadline already reached on entry,
/// and only tag 2 is reported readable after bytes are sent to pair 2.
/// CLAIMED: dispatch reports kernel readiness, not registration order.
/// THE GAP: no deterministic EPOLLERR-only listener/peer-closed witness.
#[test]
fn listener_and_second_stream_pair_are_selected_not_just_first_registered() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("payload"), b"x").unwrap();
    assert_success(PAIRS, &run(PAIRS, root.path()));
}

/// Durable invariant. MEASURED: the checked program matches ReadinessExpired
/// and its next monotonic read is at or beyond d. CLAIMED: empty-set expiry
/// has a typed normal outcome and does not return before d. THE GAP: the
/// two program reads bound the observation, not a kernel scheduling trace.
#[test]
fn empty_set_reports_typed_expiry_at_or_after_deadline() {
    let root = tempfile::tempdir().unwrap();
    assert_success(EXPIRY, &run(EXPIRY, root.path()));
}

/// Durable invariant. MEASURED: the program sees the expected child tag
/// and interest, can still wait for exit status, and sees readiness again.
/// GAP: the CLI cannot distinguish the polling and sweep leaves; host rows do.
#[test]
fn child_readiness_preserves_wait_status_and_level_reporting() {
    let root = tempfile::tempdir().unwrap();
    assert_success(CHILD, &run(CHILD, root.path()));
}

fn native_build(name: &str, out: &Path, profile: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(["native-build"])
        .arg(fixture(name))
        .arg(out)
        .arg(profile)
        .output()
        .unwrap()
}

/// Transition sentinel (retires with native readiness parity). MEASURED:
/// each checked readiness program hits the native unavailable-lane cause,
/// emits no artifact, and a stream-only twin builds and exchanges bytes.
/// CLAIMED: refusal is typed and readiness-specific, not a blanket FS/Net
/// native rejection. THE GAP: native planning reports just one unavailable
/// operation per build; the ABI gate separately covers all four codes.
#[test]
fn readiness_programs_refuse_native_by_typed_cause_but_streams_still_run() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    for name in [EXPIRY, PAIRS, CHILD] {
        let out = tempfile::tempdir_in(root.path()).unwrap();
        let output = native_build(name, out.path(), &profile);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{name}: {output:?}");
        let refusal = stderr
            .lines()
            .find(|line| line.starts_with("error["))
            .unwrap_or_else(|| panic!("{name}: {stderr}"));
        assert!(refusal.starts_with("error[N0001]"), "{name}: {refusal}");
        let reason = refusal
            .split_once("unsupported runtime-IR lowering: Effect: effect ")
            .unwrap_or_else(|| panic!("{name}: {refusal}"))
            .1;
        assert!(
            (2305..=2308).any(|code| reason
                .ends_with(&format!("::FSOp.{code} is a represented unavailable lane"))),
            "{name}: {refusal}"
        );
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
    }
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let native = native_build("px11_stream_exchange.ken", build.path(), &profile);
    assert_eq!(native.status.code(), Some(0), "{native:?}");
    let artifact = PathBuf::from(String::from_utf8(native.stdout).unwrap().trim());
    assert!(artifact.starts_with(build.path()) && artifact.is_file());
    std::fs::write(root.path().join("px11-payload.bin"), b"PX11ok!").unwrap();
    assert_success(
        "stream-only native control",
        &Command::new(artifact)
            .current_dir(root.path())
            .args(["4", "unused"])
            .output()
            .unwrap(),
    );
}
