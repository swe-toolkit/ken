//! Transition sentinel for carried re-entry in a scrutinee, covering both
//! CheckedRecursiveInvocation and a same-frame IH slot call. Retire the
//! refusal assertions in LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
/// `f`'s Wrap arm matches on `f u`, a recursive invocation in scrutinee
/// position; the Node arm's `Suc (f a)` declares the carried recursor.
const A1_MIN: &str = include_str!("fixtures/rt_native_carried_recursive_scrutinee/a1_min.ken");
const S10B: &str = include_str!("fixtures/rt_native_carried_recursive_scrutinee/s10b.ken");
const S10E: &str = include_str!("fixtures/rt_native_carried_recursive_scrutinee/s10e.ken");
const S15: &str = include_str!("fixtures/rt_native_carried_recursive_scrutinee/s15.ken");

fn ken(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(args)
        .current_dir(root)
        .output()
        .expect("run ken")
}

/// Transition sentinel for `LANG-NATIVE-CARRIED-RECURSIVE-SCRUTINEE-LOWERING`.
/// Before this refusal the program built and the binary trapped on a
/// malformed exit payload, while `ken run` exits 22. Until that successor
/// lowers the re-entry, native-build must refuse with the named construct
/// and write no artifact; the successor retires this test by turning it into
/// exec = run on the same fixture.
#[test]
fn recursive_invocation_in_scrutinee_refuses_native_build() {
    let root = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    fs::write(root.path().join("main.ken"), A1_MIN).unwrap();
    fs::write(root.path().join("profile.json"), PROFILE).unwrap();
    fs::create_dir(root.path().join("artifacts")).unwrap();

    let interpreted = ken(root.path(), &["run", "main.ken"]);
    assert_eq!(interpreted.status.code(), Some(22), "{interpreted:?}");

    let built = ken(
        root.path(),
        &["native-build", "main.ken", "artifacts", "profile.json"],
    );
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    let stderr = String::from_utf8(built.stderr).unwrap();
    assert!(stderr.contains("error[N0001]"), "{stderr}");
    assert!(stderr.contains("CarriedSelfResumption"), "{stderr}");
    assert!(
        stderr.contains("inside a match or if scrutinee"),
        "{stderr}"
    );
    assert!(
        fs::read_dir(root.path().join("artifacts"))
            .unwrap()
            .next()
            .is_none(),
        "a refused build must write no artifact"
    );
}

fn ih_slot_fixture(source: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    fs::write(root.path().join("main.ken"), source).unwrap();
    fs::write(root.path().join("profile.json"), PROFILE).unwrap();
    fs::create_dir(root.path().join("artifacts")).unwrap();
    root
}

#[test]
fn same_frame_ih_slot_in_scrutinee_refuses_native_build() {
    for (label, source, expected) in [("s10b", S10B, 24), ("s10e", S10E, 22)] {
        let root = ih_slot_fixture(source);
        let interpreted = ken(root.path(), &["run", "main.ken"]);
        assert_eq!(interpreted.status.code(), Some(expected), "{label}: {interpreted:?}");

        let built = ken(root.path(), &["native-build", "main.ken", "artifacts", "profile.json"]);
        assert_eq!(built.status.code(), Some(1), "{label}: {built:?}");
        let stderr = String::from_utf8(built.stderr).unwrap();
        for needle in ["error[N0001]", "CarriedSelfResumption", "inside a match or if scrutinee"] {
            assert!(stderr.contains(needle), "{label}: {stderr}");
        }
        assert!(fs::read_dir(root.path().join("artifacts")).unwrap().next().is_none(),
                "{label}: a refused build must write no artifact");
    }
}

#[test]
fn same_frame_ih_slot_outside_scrutinee_matches_interpreter() {
    let root = ih_slot_fixture(S15);
    let interpreted = ken(root.path(), &["run", "main.ken"]);
    assert_eq!(interpreted.status.code(), Some(24), "{interpreted:?}");
    let built = ken(root.path(), &["native-build", "main.ken", "artifacts", "profile.json"]);
    assert!(built.status.success(), "{built:?}");
    let native = Command::new(root.path().join("artifacts/ken-starter"))
        .current_dir(root.path())
        .output()
        .expect("run native starter");
    assert_eq!(native.status.code(), interpreted.status.code(), "{native:?}");
}
