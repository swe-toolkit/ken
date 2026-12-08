//! AC-1: a checked live lifted IH refuses before object emission; dropping an
//! unused lifted binder preserves execution. Inputs are the exact routed D0
//! rows and the Architect's a8, under the D0 resource profile.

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

// Transition sentinel, retired when LANG-NESTED-LIFTED-IH-NATIVE-USE makes
// these inputs execute. MEASURED: the CLI exits 1 with the exact refusal and
// emits nothing into a fresh native output directory; the interpreter exits
// 12. CLAIMED: no trapping native binary is published for this input. THE GAP:
// build refusal does not demonstrate native execution or IH realization.
fn assert_lifted_ih_refusal(file: &str, owner: &str) {
    let source = fixture(file);
    interpret(&source, 12);
    let out = tempfile::tempdir().unwrap();
    let built = build(&source, out.path());
    assert_eq!(built.status.code(), Some(1), "{file}: {built:?}");
    assert!(built.stdout.is_empty(), "{file}: {built:?}");
    assert_eq!(
        built.stderr,
        format!(
            "error[E0074]: ken native-build: target closure is missing required \
             nested_lifted_ih_use metadata for decl:native-program::{owner}\n"
        )
        .as_bytes(),
        "{file}: {built:?}"
    );
    assert!(
        out.path().read_dir().unwrap().next().is_none(),
        "{file}: refusal left a native output"
    );
}

// Durable invariant. MEASURED: the same program exits with the specified code
// and identical streams through the interpreter and the linked native binary.
// CLAIMED: removing unused binders preserves the admitted programs' behavior.
// THE GAP: parity here does not establish support for a live lifted IH.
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

#[test]
fn a8_auxiliary_match_scrutinee_refuses_at_leftmost() {
    assert_lifted_ih_refusal("a8.ken", "leftmost");
}

#[test]
fn t0_lifted_binder_use_refuses_at_deepen() {
    assert_lifted_ih_refusal("t0.ken", "deepen");
}

#[test]
fn ta_lifted_binder_use_refuses_at_leftmost() {
    assert_lifted_ih_refusal("ta.ken", "leftmost");
}

#[test]
fn t2e_eta_control_still_refuses_at_leftmost() {
    assert_lifted_ih_refusal("t2e.ken", "leftmost");
}

#[test]
fn tl_graft_argument_still_refuses_at_leftmost() {
    assert_lifted_ih_refusal("tl.ken", "leftmost");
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
