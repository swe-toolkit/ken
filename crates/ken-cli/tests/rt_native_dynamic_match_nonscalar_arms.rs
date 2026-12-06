//! Native HostResult matches that join non-scalar values.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_dynamic_match_nonscalar_arms")
        .join(name)
}

fn timed(executable: impl AsRef<Path>) -> Command {
    // Watchdog, not a performance assertion.
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "360s"])
        .arg(executable.as_ref())
        .env_remove("RUST_MIN_STACK");
    command
}

fn native_build(name: &str, scratch: &Path, artifacts: &Path) -> Output {
    let profile = scratch.join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    timed(KEN)
        .current_dir(scratch)
        .arg("native-build")
        .arg(fixture(name))
        .arg(artifacts)
        .arg(profile)
        .output()
        .expect("Ken native build command")
}

fn assert_mkdir_tree(root: &Path) {
    // Starting from an empty root, the two calls must leave only one empty
    // destination directory. Do not follow symlinks or compare inode identities.
    let names: Vec<_> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["dst"]);
    let dst = root.join("dst");
    assert!(fs::symlink_metadata(&dst).unwrap().is_dir());
    assert!(fs::read_dir(dst).unwrap().next().is_none());
}

/// Durable invariant. MEASURED: fresh roots, binary and interpreter outcomes,
/// and the independent mkdir/AlreadyExists observations at the console and FS.
/// CLAIMED: the HostResult match can join Bytes from both response arms.
/// THE GAP: this does not cover other non-scalar representations or producers.
#[test]
fn host_result_bytes_join_runs_both_mkdir_outcomes() {
    let scratch = tempfile::tempdir().unwrap();
    let run_root = tempfile::tempdir_in(scratch.path()).unwrap();
    let exec_root = tempfile::tempdir_in(scratch.path()).unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();

    let run = timed(KEN)
        .current_dir(run_root.path())
        .arg("run")
        .arg(fixture("M-unit.ken"))
        .output()
        .expect("Ken interpreter command");
    assert_eq!(run.status.code(), Some(0), "{run:?}");
    assert_eq!(
        run.stdout,
        b"mkdir dst ok\nmkdir dst again err AlreadyExists\ndone\n"
    );
    assert!(run.stderr.is_empty(), "{run:?}");
    assert_mkdir_tree(run_root.path());

    let built = native_build("M-unit.ken", scratch.path(), artifacts.path());
    assert_eq!(
        built.status.code(),
        Some(0),
        "M-unit native build failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());
    let exec = timed(starter)
        .current_dir(exec_root.path())
        .output()
        .expect("M-unit native starter");
    assert_eq!(
        (exec.status, &exec.stdout, &exec.stderr),
        (run.status, &run.stdout, &run.stderr)
    );
    assert_mkdir_tree(exec_root.path());
}

/// Transition sentinel: retire when the pending-alternative successor admits
/// P-copy. MEASURED: the first error is the pending-call refusal, not a scalar
/// join refusal. CLAIMED: this build reaches the next boundary. THE GAP: it
/// does not execute P-copy, nor does it lock down the selected producer's ID.
#[test]
fn buffered_copy_reaches_pending_alternative_refusal() {
    let scratch = tempfile::tempdir().unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let built = native_build("P-copy.ken", scratch.path(), artifacts.path());
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    assert!(built.stdout.is_empty(), "{built:?}");
    let stderr = String::from_utf8_lossy(&built.stderr);
    let first_error = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("P-copy produced no typed diagnostic: {stderr}"));
    assert!(
        first_error.starts_with(concat!(
            "error[N0003]: ken native-build: ObjectEmission/checked_process_object: ",
            "unsupported runtime-IR lowering: PendingCallAdmission: refused pending call for producer "
        )) && first_error.ends_with(": ProducerHasAlternativeSet"),
        "P-copy stopped at the wrong boundary: {first_error}"
    );
    assert!(fs::read_dir(artifacts.path()).unwrap().next().is_none());
}
