//! RT-NATIVE-FINISHED-ACTION-HANDED-TO-A-STEP: a program hands an action that is
//! only finished, `host_pure e`, to a function parameter that performs actions.
//!
//! Such a program was built and ended with 1 at the first call. The caller
//! passed the answer `e`, and the callee looked for an action.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: each
//! program is run with 0 to 3 operands. The interpreter's output and exit status
//! are the stated ones, and the native program has the same. In the `division_*`
//! rows both stop at a division by zero, after the same output. CLAIMED: an
//! argument that is a finished action reaches its callee as an action, and its
//! answer is computed where `ken run` computes it. THE GAP: the callee is a
//! parameter of the caller with one or two arguments, and the action answers a
//! number or `Unit`. An action that performs something stays refused as an
//! argument, and one row holds the text.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

fn count (w : List Bytes) : Nat = match w { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
def Act = HostIO FullAccess Int
fn ret (n : Int) : Act = host_pure FullAccess Int n
fn then_do (a : Act) (k : Int → Act) : Act = host_bind FullAccess Int Int a k
def R = Result IOError Unit
proc say (t : Bytes) (n : Int) : Act visits [Console] =
  host_bind FullAccess R Int (host_console FullAccess R (write ConsoleStream.Stdout t)) (λ_. ret n)
"#;

/// `declarations`, and a `main` whose exit status is 20 more than what `call`
/// answers for the number `n` of operands.
fn program(declarations: &str, call: &str) -> String {
    format!(
        r#"{PRELUDE}{declarations}
proc start (n : Nat) : Act visits [Console] = {call}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput words _ _ ↦
      host_bind FullAccess Int ExitCode (start (count words))
        (λr. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 20 r))))
  }}
"#
    )
}

/// A step that performs its action and adds the answer to the number it has.
const ADDS_THE_ANSWER: &str =
    "fn one (a : Int) (act : Act) : Act = then_do act (λr. ret (add_int a r))";

/// What a program does with one list of operands.
enum Does {
    /// Writes this and exits with this status.
    Exits(&'static str, i32),
    /// Stops at a division by zero, after this output.
    Divides(&'static str),
}
use Does::{Divides, Exits};

/// Writes nothing, and exits with these.
fn silent(statuses: [i32; 4]) -> [Does; 4] {
    statuses.map(|status| Exits("", status))
}

/// A program whose `loop` makes one turn for each operand, `turn`, which hands an
/// action to `step`. The number starts at 1.
fn looping(one: &str, turn: &str) -> String {
    let declarations = format!(
        "{one}
fn loop (n : Nat) (a : Int) (step : Int → Act → Act) : Act =
  match n {{ Zero ↦ ret a; Suc s ↦ {turn} }}"
    );
    program(&declarations, "loop n 1 one")
}

/// The same, where each turn hands over `action` and goes on with the answer.
fn handing(one: &str, action: &str) -> String {
    looping(
        one,
        &format!("then_do (step a ({action})) (λr. loop s r step)"),
    )
}

fn output(command: &mut Command, operands: usize) -> Output {
    command
        .args(std::iter::repeat_n("x", operands))
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Runs `source` in the interpreter, checks the stated answers, and builds it.
fn run_and_build(source: &str, stated: &[Does; 4]) -> (tempfile::TempDir, Output) {
    // Inside the package, so that the catalog is found.
    let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let at = |name: &str| folder.path().join(name);
    std::fs::write(at("program.ken"), source).unwrap();
    std::fs::write(at("profile.json"), PROFILE).unwrap();
    for (operands, does) in stated.iter().enumerate() {
        let run = output(
            Command::new(KEN)
                .arg("run")
                .arg(at("program.ken"))
                .arg("--"),
            operands,
        );
        match does {
            Exits(printed, status) => {
                assert_eq!(text(&run.stdout), *printed, "{operands}: {run:?}");
                assert_eq!(run.status.code(), Some(*status), "{operands}: {run:?}");
            }
            Divides(before) => {
                assert_eq!(text(&run.stdout), *before, "{operands}: {run:?}");
                assert!(!run.status.success(), "{operands}: {run:?}");
                assert!(
                    text(&run.stderr).contains("zero divisor"),
                    "{operands}: {run:?}"
                );
            }
        }
    }
    let build = Command::new(KEN)
        .arg("native-build")
        .args([at("program.ken"), at("native"), at("profile.json")])
        .output()
        .unwrap();
    (folder, build)
}

/// The native program answers as the interpreter does.
fn answers(source: &str, stated: [Does; 4]) {
    let (folder, build) = run_and_build(source, &stated);
    assert!(build.status.success(), "{build:?}");
    for (operands, does) in stated.iter().enumerate() {
        let native = output(
            Command::new(folder.path().join("native/ken-starter")).env_remove("RUST_MIN_STACK"),
            operands,
        );
        match does {
            Exits(printed, status) => {
                assert_eq!(text(&native.stdout), *printed, "{operands}: {native:?}");
                assert_eq!(
                    native.status.code(),
                    Some(*status),
                    "{operands}: {native:?}"
                );
            }
            Divides(before) => {
                assert_eq!(text(&native.stdout), *before, "{operands}: {native:?}");
                assert_eq!(native.status.code(), Some(1), "{operands}: {native:?}");
                assert!(
                    text(&native.stderr).contains("division by zero"),
                    "{operands}: {native:?}"
                );
            }
        }
    }
}

#[test]
fn a_finished_action_is_performed_by_the_step() {
    answers(&handing(ADDS_THE_ANSWER, "ret 4"), silent([21, 25, 29, 33]));
}

#[test]
fn an_action_chosen_between_two_finished_ones() {
    answers(
        &handing(
            ADDS_THE_ANSWER,
            "match leq_int a 3 { True ↦ ret 4; False ↦ ret 5 }",
        ),
        silent([21, 25, 30, 35]),
    );
}

#[test]
fn the_step_ends_the_loop() {
    answers(
        &looping(
            ADDS_THE_ANSWER,
            "match s { Zero ↦ step a (ret 4); Suc _ ↦ loop s (add_int a 1) step }",
        ),
        silent([21, 25, 26, 27]),
    );
}

/// This one ended in another trap than the ones that answer a number.
#[test]
fn a_finished_action_that_answers_unit() {
    let declarations = "def Done = HostIO FullAccess Unit
fn one (a : Int) (act : Done) : Act =
  host_bind FullAccess Unit Int act (λ_. ret (add_int a 2))
fn loop (n : Nat) (a : Int) (step : Int → Done → Act) : Act =
  match n {
    Zero ↦ ret a;
    Suc s ↦ then_do (step a (host_pure FullAccess Unit MkUnit)) (λr. loop s r step)
  }";
    answers(
        &program(declarations, "loop n 1 one"),
        silent([21, 23, 25, 27]),
    );
}

#[test]
fn the_step_performs_the_action_twice() {
    answers(
        &handing(
            "fn one (a : Int) (act : Act) : Act =
               then_do act (λr. then_do act (λq. ret (add_int a (add_int r q))))",
            "ret 4",
        ),
        silent([21, 29, 37, 45]),
    );
}

#[test]
fn an_action_with_a_name_and_a_computed_answer() {
    answers(
        &looping(
            ADDS_THE_ANSWER,
            "let act : Act = ret (add_int a 1) in then_do (step a act) (λr. loop s r step)",
        ),
        silent([21, 23, 27, 35]),
    );
}

#[test]
fn two_finished_actions_for_one_step() {
    let declarations = "fn one (p : Act) (q : Act) : Act =
  then_do q (λr. then_do p (λt. ret (add_int r (add_int t 1))))
fn loop (n : Nat) (a : Int) (step : Act → Act → Act) : Act =
  match n { Zero ↦ ret a; Suc s ↦ then_do (step (ret a) (ret 2)) (λr. loop s r step) }";
    answers(
        &program(declarations, "loop n 1 one"),
        silent([21, 24, 27, 30]),
    );
}

/// The loop writes `t` and the step writes `s`. The action is an argument, so its
/// answer is computed after the one and before the other.
fn dividing(rest_of_step: &str) -> String {
    let declarations = format!(
        "proc one (a : Int) (act : Act) : Act visits [Console] =
  then_do (say b\"s\" 0) (λ_. {rest_of_step})
proc loop (n : Nat) (a : Int) (step : Int → Act → Act) : Act visits [Console] =
  match n {{
    Zero ↦ ret a;
    Suc s ↦ then_do (say b\"t\" 0)
      (λ_. then_do (step a (ret (div_int 8 (sub_int 2 a)))) (λr. loop s r step))
  }}"
    );
    program(&declarations, "loop n 1 one")
}

#[test]
fn division_by_zero_in_an_action_that_the_step_performs() {
    answers(
        &dividing("then_do act (λ_. ret (add_int a 1))"),
        [
            Exits("", 21),
            Exits("ts", 22),
            Divides("tst"),
            Divides("tst"),
        ],
    );
}

#[test]
fn division_by_zero_in_an_action_that_the_step_ignores() {
    answers(
        &dividing("ret (add_int a 1)"),
        [
            Exits("", 21),
            Exits("ts", 22),
            Divides("tst"),
            Divides("tst"),
        ],
    );
}

// Programs that were right before.

#[test]
fn the_action_is_the_loops_own_parameter() {
    let declarations = "fn loop (n : Nat) (a : Int) (act : Act) : Act =
  match n { Zero ↦ ret a; Suc s ↦ then_do act (λr. loop s (add_int a r) act) }";
    answers(
        &program(declarations, "loop n 1 (ret 4)"),
        silent([21, 25, 29, 33]),
    );
}

#[test]
fn the_step_ignores_the_action() {
    answers(
        &handing(
            "fn one (a : Int) (act : Act) : Act = ret (add_int a 2)",
            "ret 4",
        ),
        silent([21, 23, 25, 27]),
    );
}

#[test]
fn the_step_is_written_in_the_loop() {
    let declarations = format!(
        "{ADDS_THE_ANSWER}
fn loop (n : Nat) (a : Int) : Act =
  match n {{ Zero ↦ ret a; Suc s ↦ then_do (one a (ret 4)) (λr. loop s r) }}"
    );
    answers(
        &program(&declarations, "loop n 1"),
        silent([21, 25, 29, 33]),
    );
}

/// A loop that hands its step a number, `number`.
fn handing_a_number(declarations: &str, number: &str) -> String {
    let declarations = format!(
        "{declarations}
fn one (a : Int) (x : Int) : Act = ret (add_int a x)
fn loop (n : Nat) (a : Int) (step : Int → Int → Act) : Act =
  match n {{ Zero ↦ ret a; Suc s ↦ then_do (step a ({number})) (λr. loop s r step) }}"
    );
    program(&declarations, "loop n 1 one")
}

#[test]
fn a_number_from_a_recursion() {
    answers(
        &handing_a_number(
            "fn sum (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ add_int 1 (sum m) }",
            "sum s",
        ),
        silent([21, 22, 24, 27]),
    );
}

/// The number comes from a call that is given a function, and that function
/// answers a finished action. The action is not the argument of the step.
#[test]
fn a_number_from_a_call_that_is_given_a_function_with_a_finished_action() {
    answers(
        &handing_a_number(
            "fn width (n : Nat) (f : Int → Act) : Int =
               match n { Zero ↦ 1; Suc m ↦ add_int 1 (width m f) }",
            "width s (λx. ret x)",
        ),
        silent([21, 22, 24, 27]),
    );
}

/// An argument runs when the call is made, and `ken run` performs this action
/// where the step uses it.
#[test]
fn an_action_that_writes_stays_refused() {
    let declarations = format!(
        "{ADDS_THE_ANSWER}
proc loop (n : Nat) (a : Int) (step : Int → Act → Act) : Act visits [Console] =
  match n {{ Zero ↦ ret a; Suc s ↦ then_do (step a (say b\"x\" 4)) (λr. loop s r step) }}"
    );
    let (_folder, build) = run_and_build(
        &program(&declarations, "loop n 1 one"),
        &[
            Exits("", 21),
            Exits("x", 25),
            Exits("xx", 29),
            Exits("xxx", 33),
        ],
    );
    let said = text(&build.stderr);
    assert!(!build.status.success(), "{said}");
    assert!(said.contains("[host_computation_argument]"), "{said}");
    assert!(
        said.contains("performs a HostIO computation when the call is made"),
        "{said}"
    );
}
