//! Direct non-tail recursion preserves effect order; a bracket still needs a
//! statically feasible response plane to emit a native artifact.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const ERASURE_REFUSAL: &str = concat!(
    "error[E0079]: ken native-build: unsupported checked-core expression lowering for ",
    "decl:native-program::nest [performed_call_scrutinee_not_direct]: ",
    "a performed call is a computational match's scrutinee that B1a direct-style lowering did not consume"
);

fn check_row(fixture: &str, expected_stdout: &[u8], refusal: Option<&str>) {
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
        assert_eq!(output.status.code(), Some(0), "{fixture}: {output:?}");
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
            stderr.lines().find(|line| line.starts_with("error[")),
            Some(refusal),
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
        b"pre\npre\npre\npost\npost\npost\ntick\ntick\ntick\ntick\ntick\ntick\nend\n",
        None,
    );
}

#[test]
fn b1_infeasible_bracket_plane_refuses_with_its_typed_reason() {
    check_row(
        "b1.ken",
        b"leaf\nclosed\nclosed\nclosed\nend\n",
        Some(concat!(
            "error[N0001]: ken native-build: ObjectEmission/checked_process_object: ",
            "unsupported runtime-IR lowering: StaticBracketResponsePlane: ",
            "a bracket-bearing response plane is statically infeasible: ",
            "a K capture has no closed static source coordinate"
        )),
    );
}

#[test]
fn b1t_recursion_under_bracket_continuation_stays_outside_direct_style() {
    check_row(
        "b1t.ken",
        b"leaf\nclosed\nclosed\nclosed\nend\n",
        Some(ERASURE_REFUSAL),
    );
}

#[test]
fn b2_recursive_case_split_stays_outside_direct_style() {
    check_row(
        "b2.ken",
        b"leaf\nclosed\nclosed\nclosed\nend\n",
        Some(ERASURE_REFUSAL),
    );
}
