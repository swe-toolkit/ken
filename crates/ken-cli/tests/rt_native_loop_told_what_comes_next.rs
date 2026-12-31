//! RT-NATIVE-LOOP-WITH-A-NEXT-CALLED-FROM-TWO-PLACES: a loop over a resource that
//! is told what comes next, as a function, and is called from several places.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: stdout,
//! stderr and exit status of the linked program and of the interpreter, with no,
//! one and two arguments. Every expected value is stated here. CLAIMED: each call
//! runs the loop with its own handles and its own `next`, however many places call
//! it. THE GAP: a buffer's release cannot be seen from outside.
//!
//! Such a loop is compiled once for each caller. The place that continues after the
//! bracket's body asked for the one unit of its source, found one for each copy, and
//! refused the program. It needs only the constructor's fields there, which every
//! copy names alike; the copy it calls is told by the function being emitted.
//!
//! The rows `neighbour_*` change one part each and always built.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Stdio};

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

const ARGUMENTS: [&[&str]; 3] = [&[], &["a"], &["a", "b"]];

/// Builds `source` with the `ken` binary. The run with `ARGUMENTS[i]` writes
/// `expected[i]` after "one" and ends with its status, in both lanes.
fn assert_ends(source: &str, expected: [(&str, i32); 3]) {
    // Inside the package, so that the catalog is found.
    let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("program directory");
    let path = directory.path().join("program.ken");
    let profile = directory.path().join("profile.json");
    let artifact = directory.path().join("native");
    std::fs::write(&path, source).expect("write the program");
    std::fs::write(&profile, PROFILE).expect("write the profile");
    std::fs::create_dir(&artifact).expect("artifact directory");
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let check = |lane: &str, base: &dyn Fn() -> Command| {
        for (arguments, (stdout, status)) in ARGUMENTS.into_iter().zip(expected) {
            let done = base()
                .args(arguments)
                .stdin(Stdio::null())
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    String::from_utf8_lossy(&done.stdout).into_owned(),
                    String::from_utf8_lossy(&done.stderr).into_owned(),
                    done.status.code()
                ),
                (format!("one\n{stdout}"), String::new(), Some(status)),
                "{lane}, {arguments:?}"
            );
        }
    };
    check("ken run", &|| {
        let mut command = Command::new(ken);
        command.arg("run").arg(&path).arg("--");
        command
    });
    let built = Command::new(ken)
        .arg("native-build")
        .args([&path, &artifact, &profile])
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("ken runs");
    assert!(
        built.status.success(),
        "native-build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    check("native", &|| Command::new(artifact.join("ken-starter")));
}

fn assert_always(source: &str, stdout: &str, status: i32) {
    assert_ends(source, [(stdout, status); 3]);
}

const PRELUDE: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

const Outcome : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const Body : Type = ResourceBodyResult Unit Unit

const Said : Type = Result IOError Unit

data Handles = MkHandles Nat Nat

const one : Nat = Suc Zero

const two : Nat = Suc one

const passed : HostIO FullAccess Body = host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit)

proc say (text : String) : HostIO FullAccess Said visits [Console] =
  host_console FullAccess Said (write ConsoleStream.Stdout (bytes_encode text))

fn digit (n : Nat) : String =
  match n { Zero ↦ "0\n"; Suc m ↦ match m { Zero ↦ "1\n"; Suc _ ↦ "2\n" } }

fn done_with (code : UInt8) : HostIO FullAccess ExitCode = host_pure FullAccess ExitCode (ExitCode.Failure code)
"#;

/// The bracket's body writes the first of the handles.
const HELD: &str = "match handles { MkHandles first _ ↦ \
                    host_bind FullAccess Said Body (say (digit first)) (λ_. passed) }";

/// Opens a bracket and then takes the next turn.
const TURN_THEN_REST: &str = "host_bind FullAccess Outcome ExitCode \
     (withBuffer FullAccess Unit Unit (8 : Int) (λ_. held handles)) (λ_. turns handles rest next)";

/// Takes the other turns first and opens the bracket when they are done.
const REST_THEN_TURN: &str = "host_bind FullAccess ExitCode ExitCode (turns handles rest next) \
     (λcode. host_bind FullAccess Outcome ExitCode \
     (withBuffer FullAccess Unit Unit (8 : Int) (λ_. held handles)) (λ_. host_pure FullAccess ExitCode code))";

/// `held` is the bracket's body, `turns` the loop, and `rest` runs after "one".
fn program(held: &str, turns: &str, rest: &str) -> String {
    format!(
        "{PRELUDE}
proc held (handles : Handles) : HostIO FullAccess Body visits [Console] =
  {held}

{turns}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ host_bind FullAccess Said ExitCode (say \"one\\n\") (λsaid. {rest})
  }}
"
    )
}

/// The loop, which does `turn` while turns are left and then calls `next`.
fn looping(turn: &str) -> String {
    format!(
        "proc turns (handles : Handles) (left : Nat) (next : Nat → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match left {{ Zero ↦ next Zero; Suc rest ↦ {turn} }}"
    )
}

/// A call of the loop with the handle `first`, `left` turns and then `next`.
fn call(first: &str, left: &str, next: &str) -> String {
    format!("turns (MkHandles {first} Zero) {left} (λ_. {next})")
}

/// Writes `text` and ends with `code`.
fn end(text: &str, code: u8) -> String {
    format!("host_bind FullAccess Said ExitCode (say \"{text}\\n\") (λ_. done_with ({code} : UInt8))")
}

fn call_a() -> String {
    call("Zero", "two", &end("na", 5))
}

fn call_b() -> String {
    call("one", "one", &end("nb", 6))
}

/// `none` without an argument, `some` with one or more.
fn by_argument(none: &str, some: &str) -> String {
    format!("match arguments {{ Nil ↦ {none}; Cons _ more ↦ {some} }}")
}

/// `failed` if writing "one" failed, and otherwise `worked`.
fn by_outcome(failed: &str, worked: &str) -> String {
    format!("match said {{ Err _ ↦ {failed}; Ok _ ↦ {worked} }}")
}

const SUCCESS: &str = "host_pure FullAccess ExitCode ExitCode.Success";

#[test]
fn the_arms_of_a_step_pass_different_functions() {
    let rest = by_outcome(
        &call("Zero", "two", "done_with (2 : UInt8)"),
        &call("Zero", "two", SUCCESS),
    );
    assert_always(&program(HELD, &looping(TURN_THEN_REST), &rest), "0\n0\n", 0);
}

#[test]
fn the_arms_of_a_step_pass_the_same_function() {
    let arm = call("Zero", "two", SUCCESS);
    assert_always(
        &program(HELD, &looping(TURN_THEN_REST), &by_outcome(&arm, &arm)),
        "0\n0\n",
        0,
    );
}

#[test]
fn two_callers_with_their_own_handles_and_next() {
    let rest = by_argument(&call_a(), &call_b());
    assert_ends(
        &program(HELD, &looping(TURN_THEN_REST), &rest),
        [("0\n0\nna\n", 5), ("1\nnb\n", 6), ("1\nnb\n", 6)],
    );
}

#[test]
fn three_callers() {
    let third = call("two", "two", &end("nc", 7));
    let some = format!("match more {{ Nil ↦ {}; Cons _ _ ↦ {third} }}", call_b());
    assert_ends(
        &program(
            HELD,
            &looping(TURN_THEN_REST),
            &by_argument(&call_a(), &some),
        ),
        [("0\n0\nna\n", 5), ("1\nnb\n", 6), ("2\n2\nnc\n", 7)],
    );
}

#[test]
fn the_second_caller_is_the_next_of_the_first() {
    let rest = call("Zero", "two", &call_b());
    assert_always(
        &program(HELD, &looping(TURN_THEN_REST), &rest),
        "0\n0\n1\nnb\n",
        6,
    );
}

#[test]
fn the_second_caller_runs_after_the_first() {
    let rest = format!(
        "host_bind FullAccess ExitCode ExitCode ({}) (λ_. {})",
        call_a(),
        call_b()
    );
    assert_always(
        &program(HELD, &looping(TURN_THEN_REST), &rest),
        "0\n0\nna\n1\nnb\n",
        6,
    );
}

#[test]
fn two_callers_of_a_loop_that_waits_for_its_rest() {
    let rest = by_argument(&call_a(), &call_b());
    assert_ends(
        &program(HELD, &looping(REST_THEN_TURN), &rest),
        [("na\n0\n0\n", 5), ("nb\n1\n", 6), ("nb\n1\n", 6)],
    );
}

/// The answer of one copy of the loop runs through the match of the other.
#[test]
fn a_waiting_loop_is_the_next_of_a_waiting_loop() {
    let rest = call("Zero", "two", &call_b());
    assert_always(
        &program(HELD, &looping(REST_THEN_TURN), &rest),
        "nb\n1\n0\n0\n",
        6,
    );
}

#[test]
fn neighbour_with_one_caller() {
    assert_always(
        &program(HELD, &looping(TURN_THEN_REST), &call_a()),
        "0\n0\nna\n",
        5,
    );
}

#[test]
fn neighbour_with_one_caller_of_a_waiting_loop() {
    assert_always(
        &program(HELD, &looping(REST_THEN_TURN), &call_a()),
        "na\n0\n0\n",
        5,
    );
}

#[test]
fn neighbour_whose_other_arm_stops() {
    let rest = by_outcome("done_with (4 : UInt8)", &call("Zero", "two", SUCCESS));
    assert_always(&program(HELD, &looping(TURN_THEN_REST), &rest), "0\n0\n", 0);
}

#[test]
fn neighbour_that_is_no_loop() {
    let once = "proc turns (handles : Handles) (left : Nat) (next : Nat → HostIO FullAccess ExitCode)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Outcome ExitCode (withBuffer FullAccess Unit Unit (8 : Int) (λ_. held handles)) (λ_. next left)";
    let rest = by_argument(&call_a(), &call_b());
    assert_ends(
        &program(HELD, once, &rest),
        [("0\nna\n", 5), ("1\nnb\n", 6), ("1\nnb\n", 6)],
    );
}

#[test]
fn neighbour_whose_body_takes_a_step_without_a_match() {
    let held = "host_bind FullAccess Said Body (say \"body\\n\") (λ_. passed)";
    let rest = by_argument(&call_a(), &call_b());
    assert_ends(
        &program(held, &looping(TURN_THEN_REST), &rest),
        [
            ("body\nbody\nna\n", 5),
            ("body\nnb\n", 6),
            ("body\nnb\n", 6),
        ],
    );
}

#[test]
fn neighbour_whose_body_matches_and_takes_no_step() {
    let held = "match handles { MkHandles _ _ ↦ passed }";
    let rest = by_argument(&call_a(), &call_b());
    assert_ends(
        &program(held, &looping(TURN_THEN_REST), &rest),
        [("na\n", 5), ("nb\n", 6), ("nb\n", 6)],
    );
}

#[test]
fn neighbour_that_is_not_told_what_comes_next() {
    let turns = "proc turns (handles : Handles) (left : Nat) : HostIO FullAccess ExitCode visits [FS, Console] =
  match left { Zero ↦ host_pure FullAccess ExitCode ExitCode.Success; Suc rest ↦ host_bind FullAccess Outcome ExitCode
    (withBuffer FullAccess Unit Unit (8 : Int) (λ_. held handles)) (λ_. turns handles rest) }";
    let rest = by_argument(
        "turns (MkHandles Zero Zero) two",
        "turns (MkHandles one Zero) one",
    );
    assert_ends(
        &program(HELD, turns, &rest),
        [("0\n0\n", 0), ("1\n", 0), ("1\n", 0)],
    );
}
