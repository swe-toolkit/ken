//! A left-nested host bind whose inner bind re-emits its own operation lowers
//! in direct style, so its recursive hypothesis is admitted at the host
//! continuation instead of escaping as data.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_left_nested_bind_reroute")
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

fn run_both(starter: &Path, scratch: &Path, seed_file: bool) -> (Output, Output) {
    let run_root = tempfile::tempdir_in(scratch).unwrap();
    let exec_root = tempfile::tempdir_in(scratch).unwrap();
    if seed_file {
        for root in [&run_root, &exec_root] {
            fs::create_dir(root.path().join("src")).unwrap();
            fs::write(root.path().join("src/a.txt"), b"read fixture\n").unwrap();
        }
    }
    let run = timed(KEN)
        .current_dir(run_root.path())
        .arg("run")
        .arg(fixture("left_nested_read.ken"))
        .output()
        .expect("Ken interpreter command");
    let exec = timed(starter)
        .current_dir(exec_root.path())
        .output()
        .expect("native starter");
    (run, exec)
}

/// Durable invariant. MEASURED: one native build of a program whose
/// continuation binds a write and then matches a read outcome, run beside
/// `ken run` with the read file present and absent; exit status, stdout and
/// stderr of both lanes, and the interpreter's stdout against the literal
/// effect order. CLAIMED: the left-nested bind builds natively and performs
/// the same effects as the interpreter on both read outcomes. THE GAP: only
/// a read inside the left-nested bind is covered; a bracket inside one keeps
/// the data route and is not observed here. A data case-split scrutinee
/// keeps main's selected-pending-call route; that population is held by
/// `px7m_hostresult_computational_match` and
/// `rt_selected_pending_call_admission`, not by this row.
#[test]
fn left_nested_bind_matches_interpreter_on_both_read_outcomes() {
    let scratch = tempfile::tempdir().unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let profile = scratch.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let built = timed(KEN)
        .current_dir(scratch.path())
        .arg("native-build")
        .arg(fixture("left_nested_read.ken"))
        .arg(artifacts.path())
        .arg(&profile)
        .output()
        .expect("Ken native build command");
    assert_eq!(
        built.status.code(),
        Some(0),
        "native build failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());

    for (seed_file, expected) in [
        (true, b"one\nok\ndone\n".as_slice()),
        (false, b"one\nread-err\ndone\n".as_slice()),
    ] {
        let (run, exec) = run_both(&starter, scratch.path(), seed_file);
        assert_eq!(run.status.code(), Some(0), "{run:?}");
        assert!(run.stderr.is_empty(), "{run:?}");
        assert_eq!(run.stdout, expected, "{run:?}");
        assert_eq!(
            (exec.status, &exec.stdout, &exec.stderr),
            (run.status, &run.stdout, &run.stderr),
            "native and interpreter differ with the read file {}",
            if seed_file { "present" } else { "absent" }
        );
    }
}
