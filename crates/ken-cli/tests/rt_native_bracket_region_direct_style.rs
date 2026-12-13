//! Bracket regions inside a left-nested direct-style host computation.
//!
//! The direct-style reroute stops only at a bind whose scrutinee holds a
//! region's Finalizer but not its Acquire; a whole region in the scrutinee
//! reroutes. These rows compare native against the interpreter on programs
//! whose left-nested binds hold bracket regions, and carry one known native
//! limitation outside any bracket region.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Watchdog for every command except the P-slice native build.
const WATCHDOG: &str = "360s";

/// Liveness bound for the P-slice native build only, not a performance
/// claim. The build took 593-613 s locally (Architect D0' `evt_5g3vdtgkk4ebk`;
/// Steward `evt_7bppe44atfncq`); this is about three times that, so a slow
/// shared CI runner does not red a build that is still progressing.
const P_SLICE_BUILD_LIVENESS: &str = "1800s";

const INPUT: &[u8] = b"read fixture\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_bracket_region_direct_style")
        .join(name)
}

fn timed(executable: impl AsRef<Path>, limit: &str) -> Command {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=5s", limit])
        .arg(executable.as_ref())
        .env_remove("RUST_MIN_STACK");
    command
}

fn native_build(name: &str, scratch: &Path, artifacts: &Path, limit: &str) -> Output {
    let profile = scratch.join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    timed(KEN, limit)
        .current_dir(scratch)
        .arg("native-build")
        .arg(fixture(name))
        .arg(artifacts)
        .arg(profile)
        .output()
        .expect("Ken native build command")
}

/// Every entry under `root`, by relative path, with file bytes; directories
/// carry `None`. Symlinks are not followed.
fn tree(root: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, Option<Vec<u8>>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            let meta = fs::symlink_metadata(&path).unwrap();
            if meta.is_dir() {
                out.push((relative, None));
                walk(root, &path, out);
            } else {
                out.push((relative, Some(fs::read(&path).unwrap())));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Both read outcomes: `ok` seeds `src/a.txt`, `err` starts from an empty root.
const ARMS: [bool; 2] = [true, false];

fn seeded_root(scratch: &Path, read_ok: bool) -> tempfile::TempDir {
    let root = tempfile::tempdir_in(scratch).unwrap();
    if read_ok {
        fs::create_dir(root.path().join("src")).unwrap();
        fs::write(root.path().join("src/a.txt"), INPUT).unwrap();
    }
    root
}

/// Builds `name` natively once, then for each read outcome runs the
/// interpreter and the native starter from identically seeded roots and
/// requires the same status, stdout, stderr and resulting tree. Returns each
/// arm's interpreter stdout and final tree for the row's own oracle.
fn native_matches_interpreter(
    name: &str,
    build_limit: &str,
) -> Vec<(bool, Vec<u8>, Vec<(PathBuf, Option<Vec<u8>>)>)> {
    let scratch = tempfile::tempdir().unwrap();
    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let built = native_build(name, scratch.path(), artifacts.path(), build_limit);
    assert_eq!(
        built.status.code(),
        Some(0),
        "{name} native build failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());

    ARMS.iter()
        .map(|&read_ok| {
            let run_root = seeded_root(scratch.path(), read_ok);
            let exec_root = seeded_root(scratch.path(), read_ok);
            let run = timed(KEN, WATCHDOG)
                .current_dir(run_root.path())
                .arg("run")
                .arg(fixture(name))
                .output()
                .expect("Ken interpreter command");
            assert_eq!(
                run.status.code(),
                Some(0),
                "{name} read_ok={read_ok}: {run:?}"
            );
            assert!(run.stderr.is_empty(), "{name} read_ok={read_ok}: {run:?}");
            let exec = timed(&starter, WATCHDOG)
                .current_dir(exec_root.path())
                .output()
                .expect("native starter");
            assert_eq!(
                (exec.status, &exec.stdout, &exec.stderr),
                (run.status, &run.stdout, &run.stderr),
                "{name} read_ok={read_ok}: native observations differ from the interpreter"
            );
            let run_tree = tree(run_root.path());
            assert_eq!(
                tree(exec_root.path()),
                run_tree,
                "{name} read_ok={read_ok}: native leaves a different tree"
            );
            (read_ok, run.stdout, run_tree)
        })
        .collect()
}

fn lines(stdout: &[u8]) -> Vec<&str> {
    std::str::from_utf8(stdout).unwrap().lines().collect()
}

/// Transition sentinel: retire when native bracket settlement supports
/// operation-changing folds over a runtime-chosen tree.
/// MEASURED: the public source checks, then native-build gives the typed
/// BracketBodyFold refusal and emits nothing. CLAIMED: this checked lift is
/// outside the forwarding-bind subset, not a planner invariant failure.
/// THE GAP: this row covers the shared host_console lift, not other folds.
#[test]
fn dynamic_operation_lift_in_bracket_body_is_typed_refusal() {
    let scratch = tempfile::tempdir().unwrap();
    let name = "dynamic_operation_lift.ken";
    let checked = timed(KEN, WATCHDOG)
        .current_dir(scratch.path())
        .arg("check")
        .arg(fixture(name))
        .output()
        .expect("Ken check command");
    assert_eq!(checked.status.code(), Some(0), "{checked:?}");

    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let built = native_build(name, scratch.path(), artifacts.path(), WATCHDOG);
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    assert!(
        stderr.lines().any(|line| {
            line.starts_with("error[N0001]: ken native-build: ")
                && line.contains("BracketBodyFold: ")
        }) && !stderr.contains("error[N0003]"),
        "expected typed BracketBodyFold refusal, got {stderr}"
    );
    assert!(built.stdout.is_empty(), "{built:?}");
    assert_eq!(fs::read_dir(artifacts.path()).unwrap().count(), 0, "{built:?}");
}

/// Durable invariant. MEASURED: one native build of the minimal row (console
/// steps, then the `src` directory bracket, then done), run from fresh roots
/// with and without `src/a.txt`; status, stdout, stderr and the final tree
/// equal the interpreter's, and the interpreter itself reports the directory
/// bracket's outcome for each root. CLAIMED: a left-nested bind whose
/// scrutinee holds a whole bracket region builds native with the interpreter's
/// observations on both read outcomes. THE GAP: one Deferred region only; the
/// multi-region InPlace program is the P-slice row.
#[test]
fn minimal_bracket_region_matches_interpreter_on_both_read_outcomes() {
    for (read_ok, stdout, tree) in native_matches_interpreter("minimal.ken", WATCHDOG) {
        let stdout = lines(&stdout);
        assert_eq!(
            stdout.last(),
            Some(&"done"),
            "read_ok={read_ok}: {stdout:?}"
        );
        let directory = if read_ok {
            "directory src ok"
        } else {
            "directory src open-err NotFound"
        };
        assert!(stdout.contains(&directory), "read_ok={read_ok}: {stdout:?}");
        let src = if read_ok {
            vec![
                (PathBuf::from("src"), None),
                (PathBuf::from("src/a.txt"), Some(INPUT.to_vec())),
            ]
        } else {
            vec![]
        };
        assert_eq!(
            tree, src,
            "read_ok={read_ok}: the minimal row writes nothing"
        );
    }
}

/// Durable invariant. MEASURED: one native build of P-slice (console steps,
/// the `src` directory walk, mkdir `dst`, the buffered handle copy of
/// `src/a.txt`, done), run from fresh roots with and without `src/a.txt`;
/// status, stdout, stderr and the final tree equal the interpreter's. The
/// interpreter's own lines and tree are checked against the copy's expected
/// effect. CLAIMED: a direct-style host computation whose scrutinee holds all
/// four bracket regions (directory, buffer, open, write) builds and runs native
/// with the interpreter's observations on both read outcomes. THE GAP: release
/// syscall order is not observed; the build deadline is a liveness bound.
#[test]
fn p_slice_matches_interpreter_on_both_read_outcomes() {
    for (read_ok, stdout, tree) in native_matches_interpreter("p_slice.ken", P_SLICE_BUILD_LIVENESS)
    {
        let stdout = lines(&stdout);
        assert_eq!(
            stdout.last(),
            Some(&"done"),
            "read_ok={read_ok}: {stdout:?}"
        );
        assert!(
            stdout.contains(&"mkdir dst ok"),
            "read_ok={read_ok}: {stdout:?}"
        );
        let copy = if read_ok {
            "handle copy ok"
        } else {
            "handle copy open-err NotFound"
        };
        assert!(stdout.contains(&copy), "read_ok={read_ok}: {stdout:?}");
        let mut expected = vec![(PathBuf::from("dst"), None)];
        if read_ok {
            expected.push((PathBuf::from("dst/a.tmp"), Some(INPUT.to_vec())));
            expected.push((PathBuf::from("src"), None));
            expected.push((PathBuf::from("src/a.txt"), Some(INPUT.to_vec())));
        }
        assert_eq!(tree, expected, "read_ok={read_ok}");
    }
}

/// Durable invariant. BRACKET-LET retires the former N0003 refusal sentinel
/// at the seeded invocation boundary (Architect `evt_2rpdj4v0knfmw`).
/// MEASURED: both engines run `seq (tagged cap) (tagged cap)` from the
/// seeded root to exit 0 with `ok|after|ok|after` and empty stderr.
/// CLAIMED: the second nested bracket bind keeps its continuation intact.
/// THE GAP: this row covers the seeded successful-read outcome only.
#[test]
fn sequenced_left_nested_bind_native_matches_interpreter() {
    let scratch = tempfile::tempdir().unwrap();
    let run_root = seeded_root(scratch.path(), true);
    let run = timed(KEN, WATCHDOG)
        .current_dir(run_root.path())
        .arg("run")
        .arg(fixture("seq_tagged.ken"))
        .output()
        .expect("Ken interpreter command");
    assert_eq!(run.status.code(), Some(0), "{run:?}");
    assert!(run.stderr.is_empty(), "{run:?}");
    assert_eq!(run.stdout, b"ok\nafter\nok\nafter\n");

    let artifacts = tempfile::tempdir_in(scratch.path()).unwrap();
    let built = native_build("seq_tagged.ken", scratch.path(), artifacts.path(), WATCHDOG);
    assert_eq!(
        built.status.code(),
        Some(0),
        "seq_tagged.ken native build failed: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(starter.starts_with(artifacts.path()) && starter.is_file());
    let exec = timed(&starter, WATCHDOG)
        .current_dir(run_root.path())
        .output()
        .expect("native starter");
    assert_eq!(
        (exec.status, &exec.stdout, &exec.stderr),
        (run.status, &run.stdout, &run.stderr),
        "seq_tagged.ken: native observations differ from the interpreter"
    );
}
