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

/// Durable invariant. MEASURED: the nested copy completes, reaches the outer
/// continuation in both lanes, and leaves the same copied bytes. CLAIMED: the
/// reachable re-entry case can settle the outer bracket and run its resume.
/// THE GAP: this row does not observe the order of individual release syscalls.
#[test]
fn buffered_copy_resumes_after_outer_bracket_settlement() {
    let scratch = tempfile::tempdir().unwrap();
    let run_root = tempfile::tempdir_in(scratch.path()).unwrap();
    let exec_root = tempfile::tempdir_in(scratch.path()).unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let input = b"hello tree";
    for root in [&run_root, &exec_root] {
        fs::create_dir(root.path().join("src")).unwrap();
        fs::write(root.path().join("src/a.txt"), input).unwrap();
    }
    let run = timed(KEN)
        .current_dir(run_root.path())
        .arg("run")
        .arg(fixture("P-copy.ken"))
        .output()
        .expect("P-copy interpreter");
    assert_eq!(run.status.code(), Some(0), "{run:?}");
    assert!(run.stderr.is_empty(), "{run:?}");
    assert!(run.stdout.ends_with(b"handle copy ok\ndone\n"), "{run:?}");
    let built = native_build("P-copy.ken", scratch.path(), artifacts.path());
    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());
    let exec = timed(starter)
        .current_dir(exec_root.path())
        .output()
        .expect("P-copy native starter");
    assert_eq!(
        (exec.status, &exec.stdout, &exec.stderr),
        (run.status, &run.stdout, &run.stderr)
    );
    for root in [&run_root, &exec_root] {
        assert_eq!(fs::read(root.path().join("dst/a.tmp")).unwrap(), input);
        assert_eq!(fs::read(root.path().join("src/a.txt")).unwrap(), input);
    }
}

/// Durable invariant. Forcing P-copy to Deferred must refuse local root
/// settlement inside a pending-Vis frame on the expression Construct route.
#[test]
#[ignore = "run with RT_RECUT_FORCE_DEFERRED=1 and ken-runtime/px8-ds-test-support"]
fn forced_deferred_copy_local_settlement_refuses_inside_pending_vis_frame() {
    assert!(std::env::var_os("RT_RECUT_FORCE_DEFERRED").is_some(),
        "forced Deferred refusal needs its explicit test-support gate");
    let scratch = tempfile::tempdir().unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let built = native_build("P-copy.ken", scratch.path(), artifacts.path());
    let diagnostic = String::from_utf8_lossy(&built.stderr);
    assert!(
        built.status.code().is_some_and(|code| code != 0),
        "expected a native-build refusal, got {built:?}"
    );
    assert!(
        diagnostic.contains(
            "a root Deferred bracket settlement cannot settle locally inside a pending-Vis frame"
        ),
        "expected the exact forced-Deferred refusal, got {diagnostic}"
    );
}
