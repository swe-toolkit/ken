//! A bracket acquired by a nonblocking accept plans, builds and runs natively.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const SOURCE: &str = include_str!("fixtures/rt_native_nonblocking_bracket_terminal.ken");
const PROFILE: &str =
    include_str!("fixtures/rt_native_nested_inductive_recursion_trap/profile.json");

/// Promise class: durable invariant. Measured: the native build succeeds and
/// the artifact exits 0 after one accept with no waiting peer. Claimed: the
/// nested Completed bracket passes the collector and the static region planner.
/// Gap: no peer connects, so the bracket body does not run here; the stream
/// row in `px12_nonblocking_native.rs` runs it.
#[test]
fn completed_bracket_builds_and_runs_a_nonblocking_accept() {
    let scratch = tempfile::tempdir().expect("scratch directory");
    let source = scratch.path().join("main.ken");
    let artifacts = scratch.path().join("native");
    let profile = scratch.path().join("profile.json");
    fs::write(&source, SOURCE).expect("reduced program");
    fs::write(&profile, PROFILE).expect("native resource profile");
    fs::create_dir(&artifacts).expect("artifact directory");
    // native-build discovers catalog/packages from the source's ancestors.
    // Stage the checkout's packages beside main.ken even when TMPDIR is outside it.
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let local_packages = scratch.path().join("catalog/packages");
    fs::create_dir_all(local_packages.parent().expect("local catalog directory"))
        .expect("create local catalog directory");
    std::os::unix::fs::symlink(catalog, local_packages).expect("link checkout catalog packages");
    let output = Command::new("timeout")
        .args([
            "--kill-after=5s",
            "120s",
            env!("CARGO_BIN_EXE_ken"),
            "native-build",
        ])
        .arg(source)
        .arg(&artifacts)
        .arg(profile)
        .output()
        .expect("native-build command");
    let stderr = std::str::from_utf8(&output.stderr).expect("UTF-8 diagnostic");
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let executable = std::str::from_utf8(&output.stdout)
        .expect("UTF-8 artifact path")
        .trim();
    let run = Command::new("timeout")
        .args(["--kill-after=5s", "30s", executable])
        .arg(scratch.path().join("listener.sock"))
        .current_dir(scratch.path())
        .output()
        .expect("native artifact");
    assert_eq!(run.status.code(), Some(0), "{run:?}");
    assert!(run.stdout.is_empty() && run.stderr.is_empty(), "{run:?}");
}
