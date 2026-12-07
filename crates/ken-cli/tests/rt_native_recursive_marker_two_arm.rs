//! Recursive marker copies reached on alternative producer paths, not twice
//! within one activation. The error-answer twins expose the other result arm.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const PAYLOAD: &[u8] = include_bytes!("fixtures/native_recursive_marker_two_arm/px11-payload.bin");

fn assert_parity(fixture: &str, status: i32) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_recursive_marker_two_arm")
        .join(fixture);
    let root = tempfile::tempdir().unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    // Without the payload, the readAt rows exit from resource open (72)
    // without running the recursive host_bind continuation at all.
    fs::write(root.path().join("px11-payload.bin"), PAYLOAD).unwrap();
    let ken = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK");
        command
    };
    let interpreted = ken().arg("run").arg(&source).output().unwrap();
    assert_eq!(
        interpreted.status.code(),
        Some(status),
        "{fixture}: {interpreted:?}"
    );
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .output()
        .unwrap();
    assert_eq!(
        built.status.code(),
        Some(0),
        "{fixture}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let native = Command::new(artifacts.join("ken-starter"))
        .current_dir(root.path())
        .output()
        .unwrap();
    assert_eq!(native.status.code(), Some(status), "{fixture}: {native:?}");
    assert_eq!(native.stdout, interpreted.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{fixture}: stderr");
}

#[test]
fn m5_thaw_success_runs_the_recursive_continuation() {
    assert_parity("m5_thaw_two_sites.ken", 40);
}

#[test]
fn m5e_thaw_error_runs_the_other_recursive_arm() {
    assert_parity("m5e_thaw_err.ken", 41);
}

#[test]
fn f17_read_chunk_runs_the_recursive_continuation() {
    assert_parity("f17_loop_inline.ken", 41);
}

#[test]
fn f17e_read_eof_runs_the_other_recursive_arm() {
    assert_parity("f17e_loop_eof.ken", 40);
}

#[test]
fn f18_window_parameter_keeps_parity() {
    assert_parity("f18_loop_param_window.ken", 41);
}

#[test]
fn f19_nested_bind_keeps_parity() {
    assert_parity("f19_loop_nested_bind.ken", 41);
}

#[test]
fn f20_read_one_arm_keeps_parity() {
    assert_parity("f20_loop_one_arm.ken", 41);
}

#[test]
fn m6_thaw_one_arm_keeps_parity() {
    assert_parity("m6_thaw_one_site.ken", 40);
}

#[test]
fn m4_direct_two_sites_keep_parity() {
    assert_parity("m4_rec_two_sites_direct.ken", 40);
}
