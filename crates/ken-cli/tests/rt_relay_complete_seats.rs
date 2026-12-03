#![cfg(target_os = "linux")]

//! Complete-seat admission at checked bracket and readiness boundaries.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn relay_fixture(name: &str) -> PathBuf {
    fixture("rt_relay_complete_seats").join(name)
}

fn build(source: &Path, root: &Path, out: &Path) -> Output {
    let profile = root.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root)
        .arg("native-build")
        .arg(source)
        .arg(out)
        .arg(profile)
        .output()
        .unwrap()
}

fn reference(source: &Path, root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root)
        .arg("run")
        .arg(source)
        .output()
        .unwrap()
}

fn assert_observation(lane: &str, output: &Output, code: i32, stdout: &[u8]) {
    assert_eq!(output.status.code(), Some(code), "{lane}: {output:?}");
    assert_eq!(output.stdout, stdout, "{lane}: {output:?}");
    assert!(output.stderr.is_empty(), "{lane}: {output:?}");
}

fn assert_parity(source: PathBuf, code: i32, stdout: &[u8]) {
    let interp_root = tempfile::tempdir().unwrap();
    let native_root = tempfile::tempdir().unwrap();
    assert_observation(
        "interpreter",
        &reference(&source, interp_root.path()),
        code,
        stdout,
    );
    let out = tempfile::tempdir_in(native_root.path()).unwrap();
    let built = build(&source, native_root.path(), out.path());
    assert_eq!(built.status.code(), Some(0), "native build: {built:?}");
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(artifact.starts_with(out.path()) && artifact.is_file());
    let native = Command::new(artifact)
        .current_dir(native_root.path())
        .output()
        .unwrap();
    assert_observation("native execution", &native, code, stdout);
}

// Durable behavioral invariants (Spec 42 §6.4, 38 §1.15–1.16).
// MEASURED: checked success and body-error exits agree for FS then Clock;
// a future-deadline wait produces the checked Expired result. CLAIMED: the
// native lane preserves these outcomes across a zero-operand Clock read.
// GAP: the exits don't observe the generated relay K call; the any-seat
// mutation distinguishes source admission, not dynamic relay resumption.
#[test]
fn bracket_fs_then_clock_returns_body_success() {
    assert_parity(relay_fixture("fs_then_clock.ken"), 0, b"");
}

#[test]
fn bracket_fs_then_clock_returns_body_error() {
    assert_parity(relay_fixture("fs_then_clock_body_error.ken"), 51, b"");
}

#[test]
fn empty_readiness_set_expires_at_future_deadline() {
    assert_parity(fixture("px12_readiness_expiry.ken"), 0, b"");
}

// Durable regression controls. MEASURED: both lanes produce each checked
// exit and the exact console output. CLAIMED: these adjacent shapes still
// work. GAP: these controls are not evidence that they need the predicate.
#[test]
fn bracket_fs_then_fs_keeps_parity() {
    assert_parity(relay_fixture("fs_then_fs.ken"), 0, b"");
}

#[test]
fn bracket_clock_then_fs_keeps_parity() {
    assert_parity(
        fixture("px12_readiness_wall_b4_buffer_clock_then_fs.ken"),
        0,
        b"",
    );
}

#[test]
fn top_level_fs_then_clock_keeps_parity() {
    assert_parity(relay_fixture("top_level_fs_then_clock.ken"), 0, b"");
}

#[test]
fn bracket_fs_then_console_prints_once() {
    assert_parity(relay_fixture("fs_then_console.ken"), 0, b"relay-console");
}

// Transition sentinel: retire when the carried EntropyRandomBytes operand
// becomes representable. MEASURED: reference success and a native refusal
// naming the operation, with no artifact. CLAIMED: this checked program
// still refuses during native build. GAP: not a census of entropy callers
// or a claim about a relay or the reason for every N0003 diagnostic.
#[test]
fn bracket_fs_then_entropy_refuses_native_build_by_typed_cause() {
    let source = relay_fixture("fs_then_entropy.ken");
    let interp_root = tempfile::tempdir().unwrap();
    assert_eq!(
        reference(&source, interp_root.path()).status.code(),
        Some(0)
    );

    let native_root = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir_in(native_root.path()).unwrap();
    let refused = build(&source, native_root.path(), out.path());
    assert!(
        refused.status.code().is_some_and(|code| code != 0),
        "{refused:?}"
    );
    assert!(
        out.path().read_dir().unwrap().next().is_none(),
        "{refused:?}"
    );
    let stderr = String::from_utf8(refused.stderr).unwrap();
    let first = stderr.lines().find(|line| line.starts_with("error["));
    assert!(
        first.is_some_and(|line| {
            line.starts_with("error[N0003]") && line.contains("EntropyRandomBytes")
        }),
        "expected N0003 naming EntropyRandomBytes in the first diagnostic: {stderr}"
    );
}
