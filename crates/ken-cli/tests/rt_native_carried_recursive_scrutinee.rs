//! SCRUTINEE-PENDING: a recursive invocation evaluated inside a match or if
//! scrutinee of a carried-recursor method refuses at native-build.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
/// `f`'s Wrap arm matches on `f u`, a recursive invocation in scrutinee
/// position; the Node arm's `Suc (f a)` declares the carried recursor.
const A1_MIN: &str = include_str!("fixtures/rt_native_carried_recursive_scrutinee/a1_min.ken");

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
