//! Direct non-tail recursion preserves effect order, including when a bracket
//! release continuation captures the result of a direct recursive call.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn check_row(fixture: &str, expected_exit: i32, expected_stdout: &[u8]) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/self_recursive_performed_bracket_body")
        .join(fixture);
    let root = tempfile::tempdir().unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let ken = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK");
        command
    };
    let assert_run = |output: &Output| {
        assert_eq!(
            output.status.code(),
            Some(expected_exit),
            "{fixture}: {output:?}"
        );
        assert_eq!(output.stdout, expected_stdout, "{fixture}: stdout");
        assert!(output.stderr.is_empty(), "{fixture}: {output:?}");
    };
    let interpreted = ken()
        .arg("run")
        .arg(&source)
        .args(["--", "x"])
        .output()
        .unwrap();
    assert_run(&interpreted);
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(&artifacts)
        .arg(&profile)
        .output()
        .unwrap();
    assert_eq!(built.status.code(), Some(0), "{fixture}: {built:?}");
    let native = Command::new(artifacts.join("ken-starter"))
        .current_dir(root.path())
        .arg("x")
        .output()
        .unwrap();
    assert_run(&native);
}

#[test]
fn r3_non_tail_recursive_bind_preserves_effect_order() {
    check_row(
        "r3.ken",
        0,
        b"pre\npre\npre\npost\npost\npost\ntick\ntick\ntick\ntick\ntick\ntick\nend\n",
    );
}

#[test]
fn b1_release_captures_the_recursive_body_success() {
    check_row("b1.ken", 0, b"leaf\nclosed\nclosed\nclosed\nend\n");
}

#[test]
fn b1e_release_captures_the_recursive_body_error() {
    check_row("b1e.ken", 1, b"leaf\nerr\n");
}

#[test]
fn b1t_release_captures_the_thaw_bind_result() {
    check_row(
        "b1t.ken",
        0,
        b"leaf\nclosed\nclosed\nclosed\nend\n",
    );
}

#[test]
fn b2_release_captures_the_recursive_case_split_result() {
    check_row(
        "b2.ken",
        0,
        b"leaf\nclosed\nclosed\nclosed\nend\n",
    );
}

/// Durable native parity.
/// MEASURED: the out-of-range thaw builds and both executions exit 1 with
/// `err` on stdout and empty stderr.
/// CLAIMED: a statically unselected arm's checked recursive call does not
/// prevent this bracket from building or change the selected arm's behavior.
/// GAP: this row witnesses the known-constructor match, not effect-arm traps
/// or a later emission pass entering a previously unselected arm.
#[test]
fn out_of_range_thaw_skips_dead_recursive_match_arm() {
    check_row("dead_thaw_arm.ken", 1, b"err\n");
}
