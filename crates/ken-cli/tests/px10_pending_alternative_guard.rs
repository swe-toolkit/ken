#![cfg(target_os = "linux")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const KEN: &str = env!("CARGO_BIN_EXE_ken");

fn timed(executable: impl AsRef<Path>) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", "360s"])
        .arg(executable.as_ref())
        .env_remove("RUST_MIN_STACK");
    command
}

/// Durable invariant. MEASURED: the same native artifact agrees with the
/// interpreter on both branches of the effectful producer inside the bracket.
/// CLAIMED: deferring to the issued set preserves branch selection and the
/// bracket's exit. THE GAP: stdout and status do not count releases.
#[test]
fn issued_set_preserves_both_pending_overlap_branches() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/px10_native_tested_pending_overlap.ken");
    let work = tempfile::tempdir().unwrap();
    let artifacts = tempfile::tempdir_in(work.path()).unwrap();
    let profile = work.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let built = timed(KEN)
        .current_dir(work.path())
        .arg("native-build")
        .arg(&fixture)
        .arg(artifacts.path())
        .arg(profile)
        .output()
        .expect("px10 native build");
    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());

    for (switch, expected) in [(false, b"label-left".as_slice()), (true, b"label-right")] {
        let run_root = tempfile::tempdir_in(work.path()).unwrap();
        let exec_root = tempfile::tempdir_in(work.path()).unwrap();
        for root in [&run_root, &exec_root] {
            fs::write(root.path().join("held.bin"), b"x").unwrap();
            if switch {
                fs::write(root.path().join("switch.bin"), b"x").unwrap();
            }
        }
        let run = timed(KEN)
            .current_dir(run_root.path())
            .arg("run")
            .arg(&fixture)
            .output()
            .expect("px10 interpreter");
        assert_eq!(run.status.code(), Some(0), "{run:?}");
        assert_eq!(run.stdout, expected);
        assert!(run.stderr.is_empty(), "{run:?}");
        let exec = timed(&starter)
            .current_dir(exec_root.path())
            .output()
            .expect("px10 native starter");
        assert_eq!(
            (exec.status, &exec.stdout, &exec.stderr),
            (run.status, &run.stdout, &run.stderr)
        );
    }
}
