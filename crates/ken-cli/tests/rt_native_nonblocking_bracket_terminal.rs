//! Native bracket planning precedes the unavailable nonblocking accept lane.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const SOURCE: &str = include_str!("fixtures/rt_native_nonblocking_bracket_terminal.ken");
const PROFILE: &str =
    include_str!("fixtures/rt_native_nested_inductive_recursion_trap/profile.json");

/// Promise class: transition sentinel for the current host operation catalog.
/// Measured: the native build reaches the unavailable NetAcceptNonblocking
/// lane instead of either earlier bracket refusal. Claimed: the nested
/// Completed bracket passed the collector and static region planner. The
/// causal controls are the same source without A and without B. This row
/// does not claim that a native artifact can execute the operation.
#[test]
fn completed_bracket_reaches_unavailable_nonblocking_accept() {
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
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(!stderr.contains("E0084"), "{stderr}");
    assert!(!stderr.contains("body bypasses settlement"), "{stderr}");
    assert!(
        stderr.lines().any(|line| {
            line.starts_with("error[N0001]:")
                && line.contains("ObjectEmission/checked_process_object")
                && line.contains(
                    "effect decl:native-program::FSOp.1807 is a represented unavailable lane",
                )
        }),
        "{stderr}"
    );
    assert!(output.stdout.is_empty());
    assert!(fs::read_dir(artifacts)
        .expect("artifact directory")
        .next()
        .is_none());
}
