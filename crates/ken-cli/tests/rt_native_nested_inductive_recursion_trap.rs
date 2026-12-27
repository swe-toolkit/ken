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

fn interpret(source: &Path, arguments: &[&str], expected: i32) -> Output {
    let run = cli()
        .arg("run")
        .arg(source)
        .arg("--")
        .args(arguments)
        .output()
        .unwrap();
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
    assert_native_parity_with(file, &[(&[], expected)]);
}

fn assert_native_parity_with(file: &str, rows: &[(&[&str], i32)]) {
    let source = fixture(file);
    let out = tempfile::tempdir().unwrap();
    let built = build(&source, out.path());
    assert!(built.status.success(), "{file}: {built:?}");
    for (arguments, expected) in rows {
        let interpreted = interpret(&source, arguments, *expected);
        let native = Command::new(out.path().join("ken-starter"))
            .args(*arguments)
            .current_dir(out.path())
            .output()
            .unwrap();
        assert_eq!(
            native.status.code(),
            Some(*expected),
            "{file} {arguments:?}: {native:?}"
        );
        assert_eq!(
            native.stdout, interpreted.stdout,
            "{file} {arguments:?}: stdout"
        );
        assert_eq!(
            native.stderr, interpreted.stderr,
            "{file} {arguments:?}: stderr"
        );
    }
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

// Transition sentinel: retire when native lifted-host seating lands.
// MEASURED: both unchanged fixtures reach the exact seating refusal and
// emit nothing. CLAIMED: ordinary Match is no longer the first refusal.
// THE GAP: this is a boundary pin, not native/interpreter selector parity.
#[test]
fn r3in_pair_reaches_disabled_lifted_host_seating() {
    for file in ["r3in.ken", "r3in-swap.ken"] {
        assert_lifted_host_seating_refused(file);
    }
}

// Transition sentinel: retire when native lifted-host seating lands; the
// program must then exit 99, 33 and 33 with no argument, one and two.
// MEASURED: r3in with an Empty bag in its last arm is refused by the same
// name. CLAIMED: arms chosen at run time are joined before a frame that a
// lifted recursive result returns to. THE GAP: with each arm lowered beneath
// that frame, this one builds and stops at run time with a malformed ExitCode.
#[test]
fn a_run_time_arm_under_a_lifted_host_frame_is_refused() {
    assert_lifted_host_seating_refused("r3in-empty.ken");
}

// Durable invariant. MEASURED: r3in-empty builds and agrees with the
// interpreter when its lifted recursive result is absent (`One x |-> acc`),
// and when the match using it stands in a branch settled while compiling.
// CLAIMED: a recursive frame alone is no reason to refuse. THE GAP: both
// frames lose their lifted-host mark before lowering, so this row does not
// tell joining the arms from refusing a marked frame outright.
#[test]
fn a_run_time_arm_whose_lifted_result_is_not_used_matches_native() {
    for file in ["r3in-empty-no-lift.ken", "r3in-dead-lift.ken"] {
        assert_native_parity_with(file, &[(&[], 99), (&["x"], 33), (&["x", "y"], 33)]);
    }
}

fn assert_lifted_host_seating_refused(file: &str) {
    const DIAGNOSTIC: &str = "error[N0001]: ken native-build: ObjectEmission/checked_process_object: \
        unsupported runtime-IR lowering: LiftedHostReentry: native lifted-host seating is not enabled";
    let out = tempfile::tempdir().unwrap();
    let built = build(&fixture(file), out.path());
    assert_eq!(built.status.code(), Some(1), "{file}: {built:?}");
    assert!(built.stdout.is_empty(), "{file}: {built:?}");
    // Planner informational records may precede the sole build error.
    let stderr = std::str::from_utf8(&built.stderr).unwrap();
    let errors: Vec<_> = stderr
        .lines()
        .filter(|line| line.starts_with("error["))
        .collect();
    assert_eq!(errors, [DIAGNOSTIC], "{file}: stderr={stderr}");
    assert!(out.path().read_dir().unwrap().next().is_none(), "{file}");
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

// SOURCE: spec/40-runtime/42-evaluation.md §3.3 (an arm receives a lifted result
// for each nested argument) and spec/10-kernel/14-inductive.md §3.2.
// Promise class: durable invariant. MEASURED: one program folds five trees whose
// container answers the rest of itself from a function field before the child,
// after it, from two such fields, or holds it in a pair; the fifth also reads
// the result of the rest that the function answers. `ken run` and the native
// program end with the same five numbers. CLAIMED: a child's result does not
// depend on the shape of the other recursive fields beside it. THE GAP: the
// trees are written in the program; native code cannot yet compute such a
// result for a tree built from the input.
#[test]
fn a_childs_result_beside_a_function_field_matches_native() {
    assert_native_parity_with(
        "function_field.ken",
        &[
            (&[], 1),
            (&["a"], 2),
            (&["a", "b"], 3),
            (&["a", "b", "c"], 4),
            (&["a", "b", "c", "d"], 5),
        ],
    );
}

// SOURCE: spec/40-runtime/42-evaluation.md §3.3 (an arm receives a lifted result
// for each nested argument) and spec/10-kernel/14-inductive.md §3.2.
// Promise class: durable invariant. MEASURED: one program folds five trees whose
// container holds its child in a list, in a list beside a child, in an option,
// in an option in each cell of a chain, or in a pair. `ken run` and the native
// program end with the same five numbers. CLAIMED: a child has its result
// wherever the container holds it. THE GAP: each container has one parameter,
// and the trees are written in the program, not built from the input.
#[test]
fn a_child_inside_a_containers_wrapped_field_matches_native() {
    assert_native_parity_with(
        "wrapped_field.ken",
        &[
            (&[], 1),
            (&["a"], 2),
            (&["a", "b"], 3),
            (&["a", "b", "c"], 4),
            (&["a", "b", "c", "d"], 5),
        ],
    );
}
