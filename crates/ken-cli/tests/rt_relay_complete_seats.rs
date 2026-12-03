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
    assert_parity_in_roots(source, code, stdout, |_| {}, |_| {});
}

fn assert_parity_in_roots(
    source: PathBuf,
    code: i32,
    stdout: &[u8],
    prepare: impl Fn(&Path),
    observe: impl Fn(&Path),
) {
    let interp_root = tempfile::tempdir().unwrap();
    let native_root = tempfile::tempdir().unwrap();
    prepare(interp_root.path());
    prepare(native_root.path());
    assert_observation(
        "interpreter",
        &reference(&source, interp_root.path()),
        code,
        stdout,
    );
    observe(interp_root.path());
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
    observe(native_root.path());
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

// Durable behavioral invariant (Spec 38 §1.15). MEASURED: both lanes
// return exactly eight bytes inside the FS-then-Entropy body. CLAIMED:
// native admission preserves this carried exact-Int count. GAP: no byte
// equality or claim about other operand seats; the fixture checks length.
#[test]
fn bracket_fs_then_entropy_returns_requested_count() {
    assert_parity(relay_fixture("fs_then_entropy.ken"), 0, b"");
}

// Durable behavioral invariants (Spec 38 §1.15). MEASURED: empty success
// for zero, exact InvalidInput for negative, wide and over-limit counts;
// each outcome matches its specialized outside-body twin. CLAIMED: the
// carried count preserves those results. GAP: the exits alone do not
// distinguish synthesized rejection from the host's request bound.
#[test]
fn bracket_entropy_zero_returns_empty_bytes() {
    assert_parity(relay_fixture("fs_then_entropy_zero.ken"), 0, b"");
}

#[test]
fn bracket_entropy_negative_returns_invalid_input() {
    assert_parity(relay_fixture("fs_then_entropy_negative.ken"), 0, b"");
}

#[test]
fn bracket_entropy_wide_returns_invalid_input() {
    assert_parity(relay_fixture("fs_then_entropy_wide.ken"), 0, b"");
}

#[test]
fn bracket_entropy_above_host_limit_returns_invalid_input() {
    assert_parity(relay_fixture("fs_then_entropy_over_limit.ken"), 0, b"");
}

fn assert_mode_parity(name: &str, code: i32, mode: u32) {
    use std::os::unix::fs::PermissionsExt;

    assert_parity_in_roots(
        relay_fixture(name),
        code,
        b"",
        |root| {
            let path = root.join("mode-target");
            std::fs::write(&path, b"private fixture").unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
        },
        |root| {
            let actual = std::fs::metadata(root.join("mode-target")).unwrap();
            assert_eq!(actual.permissions().mode() & 0o7777, mode);
        },
    );
}

// Durable behavioral invariants. MEASURED: a carried 384 produces Ok
// and mode 0600; 4096 selects Err and leaves mode 0644 in both lanes.
// CLAIMED: the existing ChangeMode bound holds on the carried path too.
// GAP: the fixture checks Err and unchanged mode, not a finer FileError.
#[test]
fn bracket_fs_then_change_mode_sets_requested_permissions() {
    assert_mode_parity("fs_then_change_mode.ken", 0, 0o600);
}

#[test]
fn bracket_fs_then_change_mode_rejects_out_of_range_permissions() {
    assert_mode_parity("fs_then_change_mode_invalid.ken", 51, 0o644);
}
