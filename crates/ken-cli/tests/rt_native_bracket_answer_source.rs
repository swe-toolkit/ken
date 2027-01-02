//! RT-NATIVE-TREE-MIRROR-K-CAPTURE-STATIC-SOURCE: the answer of a bracket's
//! body has a closed static source.
//!
//! Each program calls a self-recursive host procedure inside a bracket's body
//! and branches on its result. The branch is the body's answer. It is
//! let-bound, and the bracket's own release continuation captures it, so
//! response specialization needs a static source for that let.
//!
//! Promise class of each row: durable invariant.
//! - the parity rows: status and both output streams agree with `ken run`.
//!   Every row but `y3` returns the arm's field as its exit status, so an arm
//!   that lost its value cannot pass; `y3` takes an error arm, whose status is
//!   fixed.
//! - the refusal rows: a function that is not stored as data does not become
//!   the answer. The build refuses by name and leaves no artifact. One of them
//!   is a transition sentinel and says so.
//!
//! MEASURED: exit status and streams of one run per parity program, and the
//! refusal of the others.
//! CLAIMED: a join has its own let slot as its source when its arms build
//! literals, primitive results, call results, variables with a source, or
//! constructors of these, also when the arms return different variables. A
//! field read counts as the value it reads. A record expression is not among
//! them. Nor is a call that answers a function: it has its `λ` by then, and is a
//! closure. No callable reaches the boundary through that slot: a function in a
//! field is stored as data.
//! THE GAP: the rows do not observe which slot was read. The planner unit test
//! `bracket_let_join_judges_each_constructor_field` pins the coordinate.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

struct Row {
    fixture: &'static str,
    root: tempfile::TempDir,
}

impl Row {
    fn new(fixture: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("profile.json"), PROFILE).unwrap();
        fs::write(root.path().join("input.bin"), b"0123456789abcdef").unwrap();
        fs::create_dir(root.path().join("build")).unwrap();
        Self { fixture, root }
    }

    fn ken(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .current_dir(self.root.path())
            .env_remove("RUST_MIN_STACK");
        command
    }

    fn source(&self) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/native_bracket_answer")
            .join(self.fixture)
    }

    fn interpret(&self) -> Output {
        self.ken().arg("run").arg(self.source()).output().unwrap()
    }

    fn build(&self) -> Output {
        self.ken()
            .arg("native-build")
            .arg(self.source())
            .args(["build", "profile.json"])
            .output()
            .unwrap()
    }
}

fn agrees(fixture: &'static str, expected: i32) {
    let row = Row::new(fixture);
    let interpreted = row.interpret();
    assert_eq!(
        interpreted.status.code(),
        Some(expected),
        "{fixture}: {interpreted:?}"
    );
    let built = row.build();
    assert_eq!(built.status.code(), Some(0), "{fixture}: {built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    let native = Command::new(row.root.path().join(executable.trim()))
        .current_dir(row.root.path())
        .output()
        .unwrap();
    assert_eq!(
        native.status.code(),
        Some(expected),
        "{fixture}: {native:?}"
    );
    assert_eq!(native.stdout, interpreted.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, interpreted.stderr, "{fixture}: stderr");
}

fn refuses(fixture: &'static str, reason: &str) {
    let row = Row::new(fixture);
    let built = row.build();
    let stderr = String::from_utf8(built.stderr).unwrap();
    assert_eq!(built.status.code(), Some(1), "{fixture}: {stderr}");
    let error = stderr.lines().find(|line| line.starts_with("error["));
    assert!(
        error.is_some_and(|line| line.ends_with(reason)),
        "{fixture}: {stderr}"
    );
    assert_eq!(
        fs::read_dir(row.root.path().join("build")).unwrap().count(),
        0,
        "{fixture}: the refused build left an artifact"
    );
}

#[test]
fn an_error_arm_that_builds_a_literal_agrees() {
    agrees("y3_error_arm.ken", 84);
}

#[test]
fn a_field_bound_by_the_branch_agrees() {
    agrees("y7_bound_field.ken", 2);
}

#[test]
fn a_literal_field_agrees() {
    agrees("w2_literal_field.ken", 5);
}

/// `v` is bound to a match whose arms return two different variables, and the
/// continuation of the read captures it. Each turn takes another arm, and the
/// answer counts both.
#[test]
fn a_bound_choice_between_two_variables_agrees() {
    agrees("w5_bound_choice.ken", 52);
}

#[test]
fn a_primitive_field_agrees() {
    agrees("w4_primitive_field.ken", 3);
    agrees("y8_computed_field.ken", 42);
}

#[test]
fn a_primitive_over_a_parameter_agrees() {
    agrees("a2_primitive_of_parameter.ken", 11);
}

/// The same shape under one bracket refused through the bracket plane, with
/// the same reason in a different wrapper.
#[test]
fn an_answer_under_one_bracket_agrees() {
    agrees("q4_one_bracket.ken", 10);
}

#[test]
fn a_declaration_call_field_agrees() {
    agrees("m1_call_field.ken", 23);
}

#[test]
fn a_branch_field_agrees() {
    agrees("k4_branch_field.ken", 33);
    agrees("w3_branch_on_result_field.ken", 61);
}

/// A closure written in the field leaves the answer without a source, so the
/// program is built with its stored functions as data.
#[test]
fn a_closure_field_agrees() {
    agrees("f3_closure_field.ken", 43);
}

/// The same where the function cannot be stored, as another function uses one
/// of its own type. When such a type can be stored too, the row needs another
/// one that cannot.
#[test]
fn a_closure_field_of_a_type_that_is_not_stored_refuses() {
    refuses(
        "f3_closure_field_not_stored.ken",
        "StaticBracketResponsePlane: a bracket-bearing response plane is statically \
         infeasible: a K capture has no closed static source coordinate",
    );
}

/// The field is a call that answers data with a function in it. `holder` is
/// recursive, so the call survives to the planner; a non-recursive one is unfolded
/// into its body first.
#[test]
fn a_field_of_a_record_that_a_call_answers_agrees() {
    agrees("m3_call_returns_holder.ken", 43);
}

/// A function by its name, and one with too few arguments, get their `λ` before
/// the planner sees them. So they are stored as a closure is that is written in
/// the field.
#[test]
fn a_field_that_holds_a_function_by_its_name_agrees() {
    agrees("f4_function_name.ken", 21);
    agrees("f5_partial_call.ken", 43);
    agrees("f6_partial_primitive.ken", 43);
}

/// The field is a call of a recursive function that answers a function. That one
/// gets its `λ` too, but it is not stored where the call answers it. Promise
/// class: transition sentinel. Retired by a build that stores what a recursive
/// call answers.
#[test]
fn a_field_that_holds_the_function_that_a_call_answers_refuses() {
    refuses(
        "m2_call_returns_function.ken",
        "a K capture has no closed static source coordinate",
    );
}
