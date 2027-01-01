//! RT-NATIVE-CHOSEN-ACTION-THEN-RECURSIVE-CALL: a program keeps an action in a
//! data value, takes it out, performs it, and goes on with code that needs its
//! local values, such as a call of itself.
//!
//! Such a program was built and lost the action: it trapped, or died of signal 4.
//! The code that goes on needs a second form of what follows an action, and an
//! action that comes out of a data value is kept in the first form. The build
//! now refuses, before any code is made (Architect `evt_2zpkej140dhe7`).
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED:
//! `refused_*` run under `ken run`, and `native-build` refuses them with the
//! text of this check and leaves no file; `built_*` have the same stdout, stderr
//! and exit status in both lanes, with and without an argument. CLAIMED: an
//! action from a data value is performed natively, or the build says that it
//! cannot be. THE GAP: the data value is an `Option`, a `List` or a type of the
//! program, one level deep, and the action is a write to the console. That the
//! direct way to write such a program works has one row,
//! `built_the_choice_between_the_actions_themselves`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::process::{Command, Output, Stdio};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const REFUSAL: &str =
    "a step taken out of a data value is performed before code that needs local values";

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_bind, host_console, host_pure)

const Act : Type = HostIO FullAccess Int

data Box = Empty | Full Act

fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc say (text : String) (n : Int) : Act visits [Console] =
  host_bind FullAccess Unit Int (host_console FullAccess Unit (print_line text)) (λ_. host_pure FullAccess Int n)

proc finish (k : Nat) (n : Int) : HostIO FullAccess ExitCode visits [Console] =
  match k {
    Zero ↦ leave n;
    Suc j ↦ host_bind FullAccess Int ExitCode (say "f" n) (λv. finish j v)
  }
"#;

/// An action that `walk` keeps in an `Option` if its number is not 0.
const KEPT: &str =
    r#"(match eq_int n (0 : Int) { True ↦ None Act; False ↦ Some Act (say "x" 5) })"#;
const AGAIN: &str = "walk j v";
const ANOTHER: &str = "finish (Suc Zero) v";

/// A program whose `walk` has the number `n`, which is 1 with an argument and 0
/// without, and takes one step, `step`.
fn walking(step: &str) -> String {
    given("", "", "", step)
}

/// The same, and `walk` gets `full` with an argument and `empty` without, as `c`.
fn given(formal: &str, empty: &str, full: &str, step: &str) -> String {
    format!(
        "{PRELUDE}
proc walk (k : Nat) (n : Int) {formal} : HostIO FullAccess ExitCode visits [Console] =
  match k {{ Zero ↦ leave n; Suc j ↦ {step} }}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ walk (Suc Zero) (0 : Int) {empty};
      Cons _ _ ↦ walk (Suc Zero) (1 : Int) {full}
    }}
  }}
"
    )
}

fn given_an_option(step: &str) -> String {
    given(
        "(c : Option Act)",
        "(None Act)",
        r#"(Some Act (say "x" 5))"#,
        step,
    )
}

/// Performs `action`, and goes on with `rest`, which has the answer as `v`.
fn perform(action: &str, rest: &str) -> String {
    format!("host_bind FullAccess Int ExitCode ({action}) (λv. {rest})")
}

/// Takes the action out of `kept` as `a`. `none` stands for an empty one.
fn taken(kept: &str, none: &str, some: &str) -> String {
    format!("match {kept} {{ None ↦ {none}; Some a ↦ {some} }}")
}

const SAY_NONE: &str = r#"say "none" 6"#;
const PURE_SIX: &str = "host_pure FullAccess Int (6 : Int)";
const THEN_AFTER: &str = r#"host_bind FullAccess Int Int a (λv. say "after" v)"#;

struct Built {
    folder: tempfile::TempDir,
    output: Output,
}

impl Built {
    fn new(program: &str) -> Self {
        // Inside the package, so that the catalog is found.
        let folder = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
        std::fs::write(folder.path().join("program.ken"), program).unwrap();
        std::fs::write(folder.path().join("profile.json"), PROFILE).unwrap();
        std::fs::create_dir(folder.path().join("artifact")).unwrap();
        let output = Command::new(KEN)
            .args(["native-build", "program.ken", "artifact", "profile.json"])
            .current_dir(folder.path())
            .output()
            .unwrap();
        Self { folder, output }
    }

    fn assert_run(&self, mut command: Command, arguments: &[&str], expected: (&str, i32)) {
        let done = command
            .args(arguments)
            .current_dir(self.folder.path())
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(
            (
                String::from_utf8_lossy(&done.stdout).as_ref(),
                String::from_utf8_lossy(&done.stderr).as_ref(),
                done.status.code()
            ),
            (expected.0, "", Some(expected.1)),
            "{command:?}"
        );
    }

    /// `ken run`, without an argument and with one.
    fn assert_interpreted(&self, without: (&str, i32), with: (&str, i32)) {
        for (arguments, expected) in [(&[][..], without), (&["--", "a"][..], with)] {
            let mut command = Command::new(KEN);
            command.args(["run", "program.ken"]);
            self.assert_run(command, arguments, expected);
        }
    }
}

#[track_caller]
fn assert_refused(program: &str, without: (&str, i32), with: (&str, i32)) {
    let built = Built::new(program);
    built.assert_interpreted(without, with);
    let said = String::from_utf8_lossy(&built.output.stderr);
    assert_eq!(built.output.status.code(), Some(1), "{said}");
    assert!(said.contains(REFUSAL), "{said}");
    let left = std::fs::read_dir(built.folder.path().join("artifact")).unwrap();
    assert_eq!(left.count(), 0);
}

#[track_caller]
fn assert_built(program: &str, without: (&str, i32), with: (&str, i32)) {
    let built = Built::new(program);
    assert!(built.output.status.success(), "{:?}", built.output);
    built.assert_interpreted(without, with);
    let executable = String::from_utf8(built.output.stdout.clone()).unwrap();
    for (arguments, expected) in [(&[][..], without), (&["a"][..], with)] {
        let mut command = Command::new(executable.trim());
        command.env_remove("RUST_MIN_STACK");
        built.assert_run(command, arguments, expected);
    }
}

#[test]
fn refused_an_action_from_an_option() {
    let step = perform(&taken(KEPT, SAY_NONE, "a"), AGAIN);
    assert_refused(&walking(&step), ("none\n", 6), ("x\n", 5));
}

#[test]
fn refused_an_action_from_a_type_of_the_program() {
    let action = r#"match (match eq_int n (0 : Int) { True ↦ Empty; False ↦ Full (say "x" 5) })
        { Empty ↦ say "none" 6; Full a ↦ a }"#;
    assert_refused(&walking(&perform(action, AGAIN)), ("none\n", 6), ("x\n", 5));
}

#[test]
fn refused_an_action_from_an_option_with_a_name() {
    let action = format!("let c = {KEPT} in {}", taken("c", SAY_NONE, "a"));
    assert_refused(
        &walking(&perform(&action, AGAIN)),
        ("none\n", 6),
        ("x\n", 5),
    );
}

#[test]
fn refused_an_action_from_an_argument() {
    let step = perform(&taken("c", SAY_NONE, "a"), "walk j v c");
    assert_refused(&given_an_option(&step), ("none\n", 6), ("x\n", 5));
}

#[test]
fn refused_an_action_from_a_list() {
    let step = perform(
        &format!("match c {{ Nil ↦ {SAY_NONE}; Cons a _ ↦ a }}"),
        "walk j v c",
    );
    let program = given(
        "(c : List Act)",
        "(Nil Act)",
        r#"(Cons Act (say "x" 5) (Nil Act))"#,
        &step,
    );
    assert_refused(&program, ("none\n", 6), ("x\n", 5));
}

/// The match on the data value stands around the step, not inside it.
#[test]
fn refused_an_action_taken_out_before_the_step() {
    let choice = format!("match eq_int n (0 : Int) {{ True ↦ {SAY_NONE}; False ↦ a }}");
    let step = taken(
        "c",
        &perform(r#"say "z" 7"#, "walk j v c"),
        &perform(&choice, "walk j v c"),
    );
    assert_refused(&given_an_option(&step), ("z\n", 7), ("x\n", 5));
}

#[test]
fn refused_a_write_after_the_action() {
    let step = perform(&taken(KEPT, SAY_NONE, THEN_AFTER), AGAIN);
    assert_refused(&walking(&step), ("none\n", 6), ("x\nafter\n", 5));
}

#[test]
fn refused_a_write_after_the_action_beside_no_action() {
    let step = perform(&taken(KEPT, PURE_SIX, THEN_AFTER), AGAIN);
    assert_refused(&walking(&step), ("", 6), ("x\nafter\n", 5));
}

#[test]
fn refused_a_pure_value_after_the_action() {
    let some = "host_bind FullAccess Int Int a (λv. host_pure FullAccess Int v)";
    let step = perform(&taken(KEPT, SAY_NONE, some), AGAIN);
    assert_refused(&walking(&step), ("none\n", 6), ("x\n", 5));
}

#[test]
fn refused_two_steps_around_the_action() {
    let some = r#"host_bind FullAccess Int Int
        (host_bind FullAccess Int Int a (λv. host_pure FullAccess Int v)) (λu. say "up" u)"#;
    let step = perform(&taken(KEPT, SAY_NONE, some), AGAIN);
    assert_refused(&walking(&step), ("none\n", 6), ("x\nup\n", 5));
}

#[test]
fn refused_the_action_twice() {
    let some = "host_bind FullAccess Int Int a (λ_. a)";
    let step = perform(&taken(KEPT, SAY_NONE, some), AGAIN);
    assert_refused(&walking(&step), ("none\n", 6), ("x\nx\n", 5));
}

#[test]
fn built_the_choice_between_the_actions_themselves() {
    let action = format!(
        "match eq_int n (0 : Int) {{ True ↦ {SAY_NONE}; False ↦ {} }}",
        THEN_AFTER.replace(" a ", r#" (say "x" 5) "#)
    );
    assert_built(
        &walking(&perform(&action, AGAIN)),
        ("none\n", 6),
        ("x\nafter\n", 5),
    );
}

#[test]
fn built_a_choice_with_no_data_value() {
    let action = format!(r#"match eq_int n (0 : Int) {{ True ↦ {SAY_NONE}; False ↦ say "x" 5 }}"#);
    assert_built(
        &walking(&perform(&action, AGAIN)),
        ("none\n", 6),
        ("x\n", 5),
    );
}

#[test]
fn built_the_program_ends_after_the_action() {
    let step = perform(&taken(KEPT, SAY_NONE, "a"), "leave v");
    assert_built(&walking(&step), ("none\n", 6), ("x\n", 5));
}

#[test]
fn built_the_action_is_not_performed() {
    let step = perform(&taken(KEPT, SAY_NONE, r#"say "kept" 9"#), AGAIN);
    assert_built(&walking(&step), ("none\n", 6), ("kept\n", 9));
}

/// What the data value holds has no step.
#[test]
fn built_a_pure_value_in_the_data_value() {
    let kept = KEPT.replace(r#"(say "x" 5)"#, "(host_pure FullAccess Int (5 : Int))");
    let step = perform(&taken(&kept, SAY_NONE, "a"), AGAIN);
    assert_built(&walking(&step), ("none\n", 6), ("", 5));
}

#[test]
fn built_a_write_after_a_pure_value_in_the_data_value() {
    let kept = KEPT.replace(r#"(say "x" 5)"#, "(host_pure FullAccess Int (5 : Int))");
    let step = perform(&taken(&kept, SAY_NONE, THEN_AFTER), AGAIN);
    assert_built(&walking(&step), ("none\n", 6), ("after\n", 5));
}

/// Another procedure needs none of the local values.
#[test]
fn built_another_procedure_after_the_action() {
    let step = perform(&taken(KEPT, SAY_NONE, "a"), ANOTHER);
    assert_built(&walking(&step), ("none\nf\n", 6), ("x\nf\n", 5));
}

#[test]
fn built_another_procedure_after_an_action_from_an_argument() {
    let step = perform(&taken("c", SAY_NONE, "a"), ANOTHER);
    assert_built(&given_an_option(&step), ("none\nf\n", 6), ("x\nf\n", 5));
}

#[test]
fn built_another_procedure_after_a_write_after_the_action() {
    let step = perform(&taken(KEPT, SAY_NONE, THEN_AFTER), ANOTHER);
    assert_built(&walking(&step), ("none\nf\n", 6), ("x\nafter\nf\n", 5));
}

#[test]
fn built_another_procedure_after_the_action_beside_no_action() {
    let step = perform(&taken(KEPT, PURE_SIX, "a"), ANOTHER);
    assert_built(&walking(&step), ("f\n", 6), ("x\nf\n", 5));
}
