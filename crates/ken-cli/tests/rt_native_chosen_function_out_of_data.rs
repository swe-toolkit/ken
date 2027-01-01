//! LANG-NATIVE-CHOSEN-FUNCTION-GETS-A-CONSTANT: a function that is chosen while the
//! program runs, and stands in a data value, is taken out of it and called. The program
//! builds also if the answer of the call is at once the answer of the `match`.
//!
//! **Promise classes.** That the native program answers, or faults, as `ken run` does is a
//! durable invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these programs
//! build. The answers are what the text of each program says.
//!
//! **MEASURED:** the exit status in both lanes for zero to three arguments, which choose
//! the function. **CLAIMED:** where the answer of the call goes does not decide whether
//! such a program builds. **GAP:** the listed forms. Refused are a data value with a second
//! field that a call computes, a pair or a record in the place of the data value, an arm
//! with a part of a call of a recursive function, a recursive function that answers the
//! data value, and a `match` directly on the constructor that such a call stands in.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The data value of most rows. Without an argument the function adds 50.
const BOXED: &str = "data Fn = MkFn (Int → Int)
fn boxed (a : List Bytes) : Fn =
  match a { Nil ↦ MkFn (λp. add_int p (50 : Int)); Cons _ _ ↦ MkFn (λp. p) }
";

/// A program that exits with `act` of its arguments.
fn program(declarations: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn len (xs : List Bytes) : Int =
  match xs {{ Nil ↦ (0 : Int); Cons _ r ↦ add_int (1 : Int) (len r) }}

{declarations}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (act arguments))) }}
"
    )
}

/// How a run ends: with a status, or, for `None`, because it divides by zero.
fn end(output: &Output, fault: i32, message: &str) -> Option<i32> {
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(fault) && stderr.contains(message) {
        return None;
    }
    assert!(
        output.status.code().is_some() && stderr.is_empty(),
        "{output:?}"
    );
    output.status.code()
}

/// The program builds, and both lanes end as `expected` says for no argument, for one, and
/// so on.
#[track_caller]
fn answers(declarations: &str, expected: [Option<i32>; 4]) {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| folder.path().join(name);
    std::fs::write(path("program.ken"), program(declarations)).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap();
    assert!(built.status.success(), "{declarations}\n{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    for (count, expected) in expected.into_iter().enumerate() {
        let arguments = &["a", "b", "c"][..count];
        let native = Command::new(Path::new(executable.trim()))
            .args(arguments)
            .output()
            .unwrap();
        let interpreted = Command::new(KEN)
            .arg("run")
            .arg(path("program.ken"))
            .arg("--")
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            [
                end(&native, 1, "ken native trap: "),
                end(&interpreted, 101, "_int has zero divisor"),
            ],
            [expected; 2],
            "{declarations}\n{count} arguments: native, then interpreter"
        );
    }
}

/// Each of `calls` with `BOXED` gives the chosen function a four.
#[track_caller]
fn answers_for_four(calls: [&str; 2]) {
    for act in calls {
        answers(&format!("{BOXED}{act}"), [54, 4, 4, 4].map(Some));
    }
}

/// AC-1. One call, whose answer is that of the `match`: with a literal, and in a function
/// of its own.
#[test]
fn a_chosen_function_is_called_once_with_a_literal() {
    answers_for_four([
        "fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (4 : Int) }",
        "fn app (h : Fn) (n : Int) : Int = match h { MkFn f ↦ f n }
fn act (a : List Bytes) : Int = app (boxed a) (4 : Int)",
    ]);
}

/// AC-1. The same with a bound constant and with a sum of two.
#[test]
fn a_chosen_function_is_called_once_with_a_constant_that_is_computed() {
    answers_for_four([
        "fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ let k : Int = 4 in f k }",
        "fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (add_int (3 : Int) (1 : Int)) }",
    ]);
}

/// AC-1. The type of the function has a name of its own.
#[test]
fn a_chosen_function_under_a_name_for_its_type_gets_a_constant() {
    answers(
        "const Handler : Type = Int → Int
data Fn = MkFn Handler
fn boxed (a : List Bytes) : Fn =
  match a { Nil ↦ MkFn (λp. add_int p (50 : Int)); Cons _ _ ↦ MkFn (λp. p) }
fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (4 : Int) }",
        [54, 4, 4, 4].map(Some),
    );
}

/// AC-1. The constant is a record.
#[test]
fn a_chosen_function_gets_a_constant_record() {
    answers(
        "record Two { one : Int, other : Int }
data Fn = MkFn (Two → Int)
fn boxed (a : List Bytes) : Fn = match a {
  Nil ↦ MkFn (λp. add_int p.one (50 : Int));
  Cons _ _ ↦ MkFn (λp. add_int p.one (mul_int (10 : Int) p.other)) }
fn act (a : List Bytes) : Int =
  match boxed a { MkFn f ↦ f { one = (4 : Int), other = (6 : Int) } }",
        [54, 64, 64, 64].map(Some),
    );
}

/// AC-1. The function divides by the constant zero, so only the program that chooses it
/// faults.
#[test]
fn a_chosen_function_that_divides_faults_only_if_it_is_chosen() {
    answers(
        "data Fn = MkFn (Int → Int)
fn boxed (a : List Bytes) : Fn =
  match a { Nil ↦ MkFn (λp. add_int p (50 : Int)); Cons _ _ ↦ MkFn (λp. div_int (7 : Int) p) }
fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (0 : Int) }",
        [Some(50), None, None, None],
    );
}

#[track_caller]
fn answers_each<const N: usize>(acts: [(&str, [i32; 4]); N]) {
    for (act, expected) in acts {
        answers(
            &format!("{BOXED}fn act (a : List Bytes) : Int = {act}"),
            expected.map(Some),
        );
    }
}

/// AC-2. These built before: an argument from the run, and two calls.
#[test]
fn a_chosen_function_that_gets_an_argument_from_the_run_still_builds() {
    answers_each([
        (
            "match boxed a { MkFn f ↦ f (add_int (3 : Int) (len a)) }",
            [53, 4, 5, 6],
        ),
        (
            "match boxed a { MkFn f ↦ add_int (f (4 : Int)) (f (len a)) }",
            [104, 5, 6, 7],
        ),
    ]);
}

/// AC-2. The same: an operation on the answer, a function that nobody calls, and no data
/// value around the function.
#[test]
fn a_chosen_function_whose_answer_is_no_answer_of_the_match_still_builds() {
    answers_each([
        (
            "match boxed a { MkFn f ↦ add_int (f (4 : Int)) (1 : Int) }",
            [55, 5, 5, 5],
        ),
        ("match boxed a { MkFn f ↦ (7 : Int) }", [7; 4]),
        (
            "(match a { Nil ↦ (λp. add_int p (50 : Int)); Cons _ _ ↦ (λp. p) } : Int → Int) (4 : Int)",
            [54, 4, 4, 4],
        ),
    ]);
}

/// The answer of the call goes into data, which the planner knows for no number before it
/// lowers anything: into an `Option` and into a type of the program. A recursion reads it.
#[test]
fn the_answer_of_a_chosen_function_goes_into_data() {
    for (act, expected) in [
        (
            "fn made (a : List Bytes) : Option Int = match boxed a { MkFn f ↦ Some Int (f (4 : Int)) }
fn look (o : Option Int) (n : Nat) : Int =
  match n { Zero ↦ match o { None ↦ (1 : Int); Some k ↦ k }; Suc m ↦ look o m }
fn act (a : List Bytes) : Int = look (made a) (Suc (Suc Zero))",
            [54, 4, 4, 4],
        ),
        (
            "data Bx = MkBx Int
fn made (a : List Bytes) : Bx = match boxed a { MkFn f ↦ MkBx (f (4 : Int)) }
fn look (o : Bx) (xs : List Bytes) : Int =
  match xs { Nil ↦ match o { MkBx k ↦ k }; Cons _ r ↦ look o r }
fn act (a : List Bytes) : Int = look (made a) a",
            [54, 4, 4, 4],
        ),
    ] {
        answers(&format!("{BOXED}{act}"), expected.map(Some));
    }
}

/// The same into a list, and through two more matches.
#[test]
fn the_answer_of_a_chosen_function_goes_into_a_list() {
    for (act, expected) in [
        (
            "fn made (a : List Bytes) : List Int = match boxed a { MkFn f ↦ Cons Int (f (4 : Int)) (Nil Int) }
fn sum (xs : List Int) (acc : Int) : Int =
  match xs { Nil ↦ acc; Cons x r ↦ sum r (add_int acc x) }
fn act (a : List Bytes) : Int = sum (made a) (len a)",
            [54, 5, 6, 7],
        ),
        (
            "fn made (a : List Bytes) : Option Int = match boxed a { MkFn f ↦ Some Int (f (4 : Int)) }
fn act (a : List Bytes) : Int = match (match made a {
  None ↦ Cons Int (1 : Int) (Nil Int); Some n ↦ Cons Int n (Nil Int) }) {
  Nil ↦ (3 : Int); Cons x _ ↦ x }",
            [54, 4, 4, 4],
        ),
    ] {
        answers(&format!("{BOXED}{act}"), expected.map(Some));
    }
}

/// Further choices: three functions, one of which holds a number from the run, and
/// functions in one constructor and a number in the other.
#[test]
fn a_function_is_chosen_in_other_ways() {
    for (declarations, expected) in [
        (
            "data Fn = MkFn (Int → Int)
fn boxed (a : List Bytes) : Fn = match a {
  Nil ↦ MkFn (λp. add_int p (50 : Int));
  Cons _ r ↦ match r { Nil ↦ MkFn (λp. p); Cons _ _ ↦ MkFn (λp. mul_int p (len r)) } }
fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (4 : Int) }",
            [54, 4, 4, 8],
        ),
        (
            "data Fn = MkFn (Int → Int) | Plain Int
fn boxed (a : List Bytes) : Fn = match a {
  Nil ↦ Plain (7 : Int);
  Cons _ r ↦ match r { Nil ↦ MkFn (λp. p); Cons _ _ ↦ MkFn (λp. mul_int p (3 : Int)) } }
fn act (a : List Bytes) : Int = match boxed a { MkFn f ↦ f (4 : Int); Plain n ↦ n }",
            [7, 4, 12, 12],
        ),
    ] {
        answers(declarations, expected.map(Some));
    }
}

/// The functions answer a list, and the program adds it up.
#[test]
fn a_chosen_function_answers_a_list() {
    answers(
        "data Fn = MkFn (Int → List Int)
fn boxed (a : List Bytes) : Fn = match a {
  Nil ↦ MkFn (λp. Nil Int); Cons _ _ ↦ MkFn (λp. Cons Int p (Cons Int (3 : Int) (Nil Int))) }
fn sum (xs : List Int) : Int = match xs { Nil ↦ (1 : Int); Cons x r ↦ add_int x (sum r) }
fn act (a : List Bytes) : Int = sum (match boxed a { MkFn f ↦ f (4 : Int) })",
        [1, 8, 8, 8].map(Some),
    );
}
