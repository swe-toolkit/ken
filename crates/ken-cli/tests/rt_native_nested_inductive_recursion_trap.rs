//! Native/interpreter parity for the routed nested-inductive fixtures and
//! controls, including the Architect's a8, under the D0 resource profile.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_nested_inductive_recursion_trap")
        .join(file)
}

fn interpret(source: &Path, expected: i32) -> Output {
    let run = cli().arg("run").arg(source).output().unwrap();
    assert_eq!(run.status.code(), Some(expected), "{source:?}: {run:?}");
    assert!(run.stdout.is_empty(), "{source:?}: {run:?}");
    assert!(run.stderr.is_empty(), "{source:?}: {run:?}");
    run
}

fn build(source: &Path, out: &Path) -> Output {
    cli()
        .arg("native-build")
        .arg(source)
        .arg(out)
        .arg(fixture("profile.json"))
        .output()
        .unwrap()
}

// Durable invariant. MEASURED: the same program exits with the specified code
// and identical streams through the interpreter and the linked native binary.
// CLAIMED: native lowering preserves the admitted fixtures' behavior.
// THE GAP: parity is specific to these inputs, not a general lifted-IH result.
fn assert_native_parity(file: &str, expected: i32) {
    let source = fixture(file);
    let interpreted = interpret(&source, expected);
    let out = tempfile::tempdir().unwrap();
    let built = build(&source, out.path());
    assert!(built.status.success(), "{file}: {built:?}");
    let native = Command::new(out.path().join("ken-starter"))
        .current_dir(out.path())
        .output()
        .unwrap();
    assert_eq!(native.status.code(), Some(expected), "{file}: {native:?}");
    assert_eq!(native.stdout, interpreted.stdout, "{file}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{file}: stderr");
}

// Durable invariant (42 §3.3). MEASURED: p5 exits 33 with identical streams
// in both executors. CLAIMED: the interpreter uses constructor arity without
// retyping the open motive even when its IH is dead. THE GAP: p4 separately
// observes the live lifted IH; these do not cover every recursive shape.
#[test]
fn open_nested_motive_with_unused_ih_matches_native() {
    assert_native_parity("p5_openret_noih.ken", 33);
}

// Durable invariant (42 §3.3). MEASURED: p4 selects the recursive result of
// the One element and exits 33 in both executors. CLAIMED: the interpreter
// can realize the live Former IH in an open motive using the checked binder.
// THE GAP: only this checked Bag support choice and this input execute.
#[test]
fn open_nested_motive_with_live_lifted_ih_matches_native() {
    assert_native_parity("p4_openret.ken", 33);
}

// Durable control (42 §3.3). MEASURED: c5 returns 33 in both executors.
// CLAIMED: the arity change preserves the closed-result case. THE GAP:
// the row does not require the live Former lift used by p4.
#[test]
fn closed_nested_motive_with_unused_ih_still_matches_native() {
    assert_native_parity("c5.ken", 33);
}

// Transition sentinel: retire when source-machine Match admits borrowed
// scrutinees under their own continuations (Architect evt_1926189q92qg5).
// MEASURED: exact input-dependent r3in reaches ObjectEmission and refuses
// without an artifact. CLAIMED: the checked transport no longer refuses in
// erasure. THE GAP: only the selector observation identifies the borrowed
// List operand; this CLI test does not exercise lifted-host re-entry.
#[test]
fn r3in_reaches_object_emission_but_refuses_borrowed_list_selection() {
    let source = fixture("r3in.ken");
    let out = tempfile::tempdir().unwrap();
    let built = build(&source, out.path());
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    assert!(built.stdout.is_empty(), "{built:?}");
    assert_eq!(
        String::from_utf8(built.stderr).unwrap().lines().last().unwrap(),
        "error[N0001]: ken native-build: ObjectEmission/checked_process_object: unsupported \
         runtime-IR lowering: Match: scrutinee is not a constructor value",
    );
    assert!(out.path().read_dir().unwrap().next().is_none());
}

// Transition sentinel: NONTAIL replaces this refusal with linked execution.
// Pin the whole outcome: a different refusal or an emitted artifact is not
// equivalent. This does not claim parity for programs refused by the backend.
fn assert_live_suffix_refusal(file: &str) {
    const DIAGNOSTIC: &str = "error[N0001]: ken native-build: ObjectEmission/checked_process_object: \
        unsupported runtime-IR lowering: CarriedSelfResumption: a carried induction hypothesis \
        is used in non-tail position (pending ConstructArgument); a jump to the active header \
        would discard that work, and no callable recursor target exists";
    let out = tempfile::tempdir().unwrap();
    let built = build(&fixture(file), out.path());
    let mut artifacts = out
        .path()
        .read_dir()
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    artifacts.sort();
    assert_eq!(
        (built.status.code(), built.stdout.as_slice(), artifacts.as_slice()),
        (Some(1), &[][..], &[][..]),
        "{file}: stderr={}",
        String::from_utf8_lossy(&built.stderr),
    );
    // The planner may emit informational records before the one refusal.
    let stderr = std::str::from_utf8(&built.stderr).unwrap();
    let errors: Vec<_> = stderr.lines().filter(|line| line.starts_with("error[")).collect();
    assert_eq!(errors, [DIAGNOSTIC], "{file}: stderr={stderr}");
}

#[test]
fn p2_carried_ih_with_live_constructor_suffix_refuses_before_emission() {
    assert_live_suffix_refusal("p2.ken");
}

#[test]
fn p9_carried_ih_with_live_constructor_suffix_refuses_before_emission() {
    assert_live_suffix_refusal("p9.ken");
}

#[test]
fn a8_auxiliary_match_scrutinee_executes_with_interpreter_exit_twelve() {
    assert_native_parity("a8.ken", 12);
}

#[test]
fn t0_lifted_binder_use_executes_with_interpreter_exit_twelve() {
    assert_native_parity("t0.ken", 12);
}

#[test]
fn ta_lifted_binder_use_executes_with_interpreter_exit_twelve() {
    assert_native_parity("ta.ken", 12);
}

// Durable invariant: a checked caller's IH plans do not change how its
// recursive callee receives a lexical argument. The linked starter, not
// successful preparation alone, is compared to the interpreter.
#[test]
fn x3_planned_caller_preserves_recursive_callee_and_executes() {
    assert_native_parity("x3.ken", 12);
}

#[test]
fn t2e_eta_control_executes_with_interpreter_exit_twelve() {
    assert_native_parity("t2e.ken", 12);
}

#[test]
fn tl_graft_argument_executes_with_interpreter_exit_twelve() {
    assert_native_parity("tl.ken", 12);
}

#[test]
fn tg_executes_with_interpreter_exit_twelve() {
    assert_native_parity("tg.ken", 12);
}

#[test]
fn th_executes_with_interpreter_exit_fourteen() {
    assert_native_parity("th.ken", 14);
}

#[test]
fn td_nonrecursive_tree_control_executes() {
    assert_native_parity("td.ken", 12);
}

#[test]
fn te_nonrecursive_tree_control_executes() {
    assert_native_parity("te.ken", 12);
}

#[test]
fn tf_nonnested_recursion_control_executes() {
    assert_native_parity("tf.ken", 12);
}
