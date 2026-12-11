//! Direct non-tail recursion preserves effect order, including when a bracket
//! release continuation captures the result of a direct recursive call.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const BRACKET_CAPTURE_REFUSAL: &str = concat!(
    "error[N0001]: ken native-build: ObjectEmission/checked_process_object: ",
    "unsupported runtime-IR lowering: StaticBracketResponsePlane: ",
    "a bracket-bearing response plane is statically infeasible: ",
    "a K capture has no closed static source coordinate"
);

fn check_row(fixture: &str, expected_exit: i32, expected_stdout: &[u8], refusal: Option<&str>) {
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
    if let Some(refusal) = refusal {
        let stderr = String::from_utf8_lossy(&built.stderr);
        assert_eq!(built.status.code(), Some(1), "{fixture}: {built:?}");
        assert_eq!(
            stderr
                .lines()
                .filter(|line| line.starts_with("error["))
                .collect::<Vec<_>>(),
            [refusal],
            "{fixture}: {stderr}"
        );
        assert!(
            built.stdout.is_empty(),
            "{fixture}: unexpected artifact path"
        );
        assert!(
            fs::read_dir(&artifacts).unwrap().next().is_none(),
            "{fixture}: refusal emitted an artifact"
        );
        return;
    }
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
        None,
    );
}

#[test]
fn b1_release_captures_the_recursive_body_success() {
    check_row("b1.ken", 0, b"leaf\nclosed\nclosed\nclosed\nend\n", None);
}

#[test]
fn b1e_release_captures_the_recursive_body_error() {
    check_row("b1e.ken", 1, b"leaf\nerr\n", None);
}

#[test]
fn b1t_thaw_bind_reaches_static_bracket_capture_refusal() {
    check_row(
        "b1t.ken",
        0,
        b"leaf\nclosed\nclosed\nclosed\nend\n",
        Some(BRACKET_CAPTURE_REFUSAL),
    );
}

#[test]
fn b2_recursive_case_split_reaches_static_bracket_capture_refusal() {
    check_row(
        "b2.ken",
        0,
        b"leaf\nclosed\nclosed\nclosed\nend\n",
        Some(BRACKET_CAPTURE_REFUSAL),
    );
}
