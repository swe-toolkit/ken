//! Recursive declaration calls with planner-known lexical arguments.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn check_row(fixture: &str, expected: i32, refusal: Option<&str>) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/native_static_closure")
        .join(fixture);
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let ken = || {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_ken"));
        cmd.current_dir(root.path()).env_remove("RUST_MIN_STACK");
        cmd
    };
    let assert_reference = |interpreted: &Output| {
        assert_eq!(
            interpreted.status.code(),
            Some(expected),
            "{fixture}: {interpreted:?}"
        );
        assert!(
            interpreted.stdout.is_empty() && interpreted.stderr.is_empty(),
            "{fixture}: {interpreted:?}"
        );
    };
    let interpreted = ken()
        .arg("run")
        .arg(&source)
        .args(["--", "abc"])
        .output()
        .unwrap();
    assert_reference(&interpreted);
    let built = ken()
        .arg("native-build")
        .arg(&source)
        .arg(build.path())
        .arg(profile)
        .output()
        .unwrap();
    let stderr = String::from_utf8(built.stderr).unwrap();
    if let Some(refusal) = refusal {
        assert_eq!(built.status.code(), Some(1), "{fixture}: {stderr}");
        // The first native error line. A test-support build of the planner
        // prints a diagnostic record before a refusal raised in lowering.
        assert_eq!(
            stderr
                .lines()
                .find(|line| line.starts_with("error["))
                .and_then(|line| line.split_once("unsupported runtime-IR lowering: ")),
            Some((
                "error[N0001]: ken native-build: ObjectEmission/checked_process_object: ",
                refusal
            )),
            "{fixture}: {stderr}"
        );
        assert!(
            built.stdout.is_empty(),
            "{fixture}: unexpected artifact path"
        );
        assert_eq!(
            fs::read_dir(build.path()).unwrap().count(),
            0,
            "{fixture}: output directory is not empty"
        );
        return;
    }
    assert_eq!(built.status.code(), Some(0), "{fixture}: {stderr}");
    let executable = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    assert!(
        executable.starts_with(build.path()) && executable.is_file(),
        "{fixture}: {executable:?}"
    );
    let native = Command::new(executable)
        .current_dir(root.path())
        .arg("abc")
        .output()
        .unwrap();
    assert_eq!(
        native.status.code(),
        interpreted.status.code(),
        "{fixture}: {native:?}"
    );
    assert_eq!(native.stdout, interpreted.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{fixture}: stderr");
}

// Durable parity: status and both output streams agree on the same input.
// The exit literals discriminate the fixture branches, not ABI constants.
#[test]
fn c8_let_bound_closure_survives_self_forwarding() {
    check_row("c8_pure.ken", 4, None);
}

#[test]
fn c9_nonrecursive_closure_still_builds() {
    check_row("c9_pure_nonrec.ken", 5, None);
}

#[test]
fn r10_closure_keeps_its_captured_argument() {
    check_row("r10_capture.ken", 5, None);
}

#[test]
fn r11_distinct_lambda_sites_keep_distinct_bodies() {
    check_row("r11_twosites.ken", 9, None);
}

#[test]
fn r12_mutual_recursion_through_a_carried_capture() {
    check_row("r12_mutual.ken", 5, None);
}

// Transition sentinel for this static-argument slice; revisit when the
// native fragment admits replaced recursive arguments.
// K is zero-based formal position 2. Replacement must win over capture.
#[test]
fn r13_replaced_self_argument_refuses_before_capture() {
    check_row(
        "r13_nonstatic.ken",
        6,
        Some(
            "ClosureArgument: parameter 2 of decl:native-program::go is not passed unchanged at a recursive call",
        ),
    );
}

// Durable parity. A closure capturing a static formal is emitted as one worker
// per specialization; its self-call forwards the formal unchanged, and the
// closure is itself the static argument of another declaration.
#[test]
fn r14_nested_static_capture_matches_interpreter() {
    check_row("r14_nested.ken", 6, None);
}

// Durable parity. Two nesting levels of capturing closures, each also
// capturing a dynamic word, under two specializations whose static argument
// carries a nonempty capture run in one and a literal in the other.
#[test]
fn r17_nested_capture_runs_match_interpreter() {
    check_row("r17_nested_capture_run.ken", 27, None);
}

// Durable parity. A static argument that is a curried lambda is applied to
// both of its arguments; the first application returns the inner closure.
#[test]
fn r18_curried_static_argument_matches_interpreter() {
    check_row("r18_curried.ken", 15, None);
}

// Durable refusals. A captured static formal used as a value is never demoted
// to a dynamic closure, and a replacement inside a capturing closure is still
// a replaced recursive argument. K is zero-based formal position 2.
#[test]
fn r15_captured_static_formal_used_as_value_refuses() {
    check_row(
        "r15_captured_value.ken",
        8,
        Some("ClosureArgument: a closure capturing a static closure argument is not admitted"),
    );
}

#[test]
fn r16_replacement_inside_capturing_closure_refuses() {
    check_row(
        "r16_captured_replaced.ken",
        6,
        Some(
            "ClosureArgument: parameter 2 of decl:native-program::go is not passed unchanged at a recursive call",
        ),
    );
}

// Durable parity. A capturing closure over a static formal built in value
// position, here the inner closure of a curried static argument, is built by
// one emission and called by another: the outer closure's specialized worker
// returns it, and `run`'s emission applies it. The value names its capturing
// worker and carries the static formal's run across the boundary, so the
// receiving emission calls that worker without an override of its own.
// MEASURED: native status and both streams equal the interpreter's (exit 25).
// CLAIMED: the closure crosses the unit boundary as the worker's environment,
// static run included, and the receiver dispatches to that worker. THE GAP:
// status equality cannot by itself tell which worker ran; the AC-2 mutations
// (splice reverted, worker forced to None, run order reversed) are what tie
// the result to the run and the worker identity.
#[test]
fn r19_value_position_capture_matches_interpreter() {
    check_row("r19_value_position_capture.ken", 25, None);
}
