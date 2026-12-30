//! LANG-RECURSIVE-CALLEE-MULTI-ROOT-SEGMENT. A recursive call to a callee
//! whose root oriented matches sit in different arms of one checked `match`
//! lowers natively, and agrees with the reference interpreter.
//!
//! The Architect's AC-0 rule: the call carries one plan row and one Runtime
//! marker, the row lists every root segment of the callee as a checked
//! alternative, and more than one alternative is admitted only when the roots
//! sit in different case branches of one checked `match`. Two roots in sequence
//! in one body are refused with `oriented_segment_split`, unless a performed bind
//! stands around both, which is then left as data
//! (RT-NATIVE-LOOP-THAT-READS-TWICE-LOST-A-BUILD). A host operation that is
//! performed where it stands leaves no root, so two of those in sequence build
//! (since RT-NATIVE-BIND-AROUND-A-PERFORMED-BIND).
//!
//! THE GAP, stated for every row here: these programs reach planning, plan
//! validation and native emission, but no same-SCC invocation in them is
//! routed through segment instantiation (their segments are instantiated
//! through computational IH calls). Which alternative a dynamic same-SCC
//! invocation selects is witnessed by the Runtime rows
//! `mrs_first_branch_segment_instantiates_its_own_alternative` and
//! `mrs_second_branch_segment_instantiates_its_own_alternative`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_recursive_callee_multi_root_segment")
        .join(format!("{name}.ken"))
}

fn interpret(name: &str, cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .arg("run")
        .arg(fixture(name))
        .arg("--")
        .args(args)
        .output()
        .expect("run checked Ken source")
}

fn native_build(name: &str, work: &Path) -> (Output, PathBuf) {
    let build_dir = work.join("native");
    std::fs::create_dir(&build_dir).expect("private native output directory");
    let profile = work.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture(name))
        .arg(&build_dir)
        .arg(profile)
        .output()
        .expect("run ken native-build");
    (output, build_dir)
}

/// Builds natively, runs both lanes on `args`, and asserts they agree on exit
/// status and stdout, and that the interpreter exits `expected`.
fn assert_parity(name: &str, args: &[&str], expected: i32) {
    let work = tempfile::tempdir().unwrap();
    let (build, build_dir) = native_build(name, work.path());
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native-build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let artifact = PathBuf::from(String::from_utf8(build.stdout).unwrap().trim());
    assert!(
        artifact.starts_with(&build_dir) && artifact.is_file(),
        "{name}: {artifact:?}"
    );
    let native = Command::new(&artifact)
        .args(args)
        .current_dir(work.path())
        .output()
        .unwrap();
    let interp = interpret(name, work.path(), args);
    assert_eq!(
        native.status.code(),
        interp.status.code(),
        "{name}: native={native:?}, interp={interp:?}"
    );
    assert_eq!(native.stdout, interp.stdout, "{name}: stdout");
    assert_eq!(
        interp.status.code(),
        Some(expected),
        "{name}: interpreter stderr={}",
        String::from_utf8_lossy(&interp.stderr)
    );
}

/// The same recursion twice. In the second program a nested pattern chooses the
/// operation, so the choice stays data and each arm holds a root oriented match.
/// In the first one the operation is performed where it stands.
const BRANCH_ROOTS: [&str; 2] = ["two_branch_roots", "two_chosen_branch_roots"];

/// Promise class: durable invariant. MEASURED: both programs started in
/// the True arm with n = 2 native-builds, and native and `ken run` both exit
/// 60: the call from the True arm enters the False arm's root, whose call
/// enters the True arm, which returns the 60 the False arm passed. CLAIMED: a
/// recursive call to a callee with one root segment per arm of a Bool match
/// lowers natively with interpreter parity. Requiring a single segment reddens
/// this row at the second program, with `oriented_segment_split`.
#[test]
fn branch_split_callee_parity_ending_in_the_first_arm() {
    for name in BRANCH_ROOTS {
        assert_parity(name, &["argv0"], 60);
    }
}

/// Promise class: durable invariant. MEASURED: the same programs started in the
/// False arm with n = 4 exits 40 in both lanes: the calls alternate the arms
/// and the last one, made from the True arm, enters the False arm.
#[test]
fn branch_split_callee_parity_ending_in_the_second_arm() {
    for name in BRANCH_ROOTS {
        assert_parity(name, &["argv0", "b", "c"], 40);
    }
}

/// Promise class: durable invariant. MEASURED: `sequential_roots` calls itself
/// under the action and under the continuation of one `host_bind`, each time
/// after a `thaw`; native and `ken run` agree for zero, one and three turns.
/// CLAIMED: the second call runs after the first has ended, with its own value.
/// THE GAP: `thaw` shows nothing outside, so the order is measured by the row
/// below.
#[test]
fn two_calls_in_sequence_build_and_match_the_interpreter() {
    for (args, expected) in [
        (&["argv0"][..], 7),
        (&["argv0", "b"], 60),
        (&["argv0", "b", "c", "d"], 60),
    ] {
        assert_parity("sequential_roots", args, expected);
    }
}

/// Promise class: durable invariant. MEASURED: the same program with a write in
/// the last call, which names the value it was given. With two turns the output
/// is `40 60 40 60`, in both lanes. CLAIMED: every call runs once, the first one
/// of a turn before the second.
#[test]
fn two_calls_in_sequence_run_in_order() {
    let work = tempfile::tempdir().unwrap();
    let args = ["argv0", "b", "c"];
    assert_parity("sequential_calls_that_write", &args, 60);
    let interp = interpret("sequential_calls_that_write", work.path(), &args);
    assert_eq!(interp.stdout, b"40 60 40 60 ");
}

/// Promise class: durable invariant. MEASURED: two root oriented matches in
/// sequence in one body (under the action and under the continuation of one
/// `host_bind`) are refused with `oriented_segment_split` and nothing is
/// written, while `ken run` exits 60. In each, a nested pattern chooses the
/// operation, so the choice stays data and has a root. CLAIMED: the planner
/// admits more than one root only when a checked case split separates every pair.
/// Making that test always succeed stops this refusal.
#[test]
fn sequential_chosen_roots_refuse_oriented_segment_split() {
    let name = "sequential_chosen_roots";
    let work = tempfile::tempdir().unwrap();
    let (build, build_dir) = native_build(name, work.path());
    let stderr = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(1), "{name}: {stderr}");
    assert!(
        stderr.contains("error[E0079]") && stderr.contains("[oriented_segment_split]"),
        "{name}: expected E0079 oriented_segment_split, got: {stderr}"
    );
    assert!(build.stdout.is_empty(), "{name}: {:?}", build.stdout);
    let written: Vec<_> = std::fs::read_dir(&build_dir).unwrap().collect();
    assert!(written.is_empty(), "{name}: artifact written: {written:?}");
    let interp = interpret(name, work.path(), &["argv0", "b"]);
    assert_eq!(
        interp.status.code(),
        Some(60),
        "{name}: interpreter: {interp:?}"
    );
}
