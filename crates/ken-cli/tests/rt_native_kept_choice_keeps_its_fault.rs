//! LANG-NATIVE-KEPT-CHOICE-HIDES-A-FAULT: a program computes which of two functions it uses,
//! and keeps the choice. What a function computes between two of its arguments then happens
//! where it gets the first one, also if the other function does nothing there.
//!
//! **Promise classes.** That the native program answers, or faults, as `ken run` does is a
//! durable invariant (`spec/40-runtime/42-evaluation.md` §2 and §3.2).
//!
//! **MEASURED:** the exit status in both lanes for zero to three arguments, whose number the
//! program computes with. **CLAIMED:** the choice is written as one function only as far as
//! nothing is left to compute in either of the two. **GAP:** the listed forms. That a value
//! counts as finished, and not only a written `λ`, is held by `forty_functions_in_a_chain` in
//! `rt_native_chosen_functions_in_a_chain`: its choices grow without end otherwise.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What the rows share. `int_of` is the number of arguments. `late` divides after its first
/// argument, by zero in a program without arguments. `idle` gives its function one argument
/// and does not use what comes back.
const SHARED: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }
fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn later (a : Int) : Int → Int = let v : Int = div_int 50 a in λb. mul_int v b
fn plus (a : Int) (b : Int) : Int = add_int a b
fn many (n : Nat) (a : Int) (b : Int) : Int =
  match n { Zero ↦ add_int a b; Suc m ↦ add_int 1 (many m a b) }
fn idle (f : Int → Int → Int) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Int → Int = f x in 7); Suc m ↦ idle f x m }
fn full (f : Int → Int → Int) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ f x 4; Suc m ↦ full f x m }
fn twice (f : Int → Int → Int) (x : Int) (n : Nat) : Int = match n {
  Zero ↦ (let h : Int → Int = f x in add_int (h 1) (h 2)); Suc m ↦ twice f x m }
fn idle3 (f : Int → Int → Int → Int) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Int → Int = f x x in 7); Suc m ↦ idle3 f x m }
fn plus3 (a : Int) (b : Int) (c : Int) : Int = add_int a (add_int b c)
fn second3 (a : Int) (b : Int) : Int → Int =
  let v : Int = div_int 100 b in λc. add_int v (add_int a c)
fn first3 (a : Int) : Int → Int → Int = let v : Int = div_int 100 a in λb c. add_int v (add_int b c)
data Box = MkBox (Int → Int) Int
fn late_box (a : Int) : Box = let v : Int = div_int 100 a in MkBox (λb. add_int v b) 1
fn box_of_late (a : Int) : Box = MkBox (late a) 1
fn plus_box (a : Int) : Box = MkBox (λb. add_int a b) 2
fn idle_box (f : Int → Box) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Box = f x in 7); Suc m ↦ idle_box f x m }
def Two = (_ : Int → Int) × Int
fn pair_of_late (a : Int) : Two = (late a, 1)
fn plus_pair (a : Int) : Two = (λb. add_int a b, 2)
fn idle_pair (f : Int → Two) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Two = f x in 7); Suc m ↦ idle_pair f x m }
data Three = MkThree Int Int Int | Not
fn three_of (i : Int) : Three = match leq_int i 0 { True ↦ MkThree i i i; False ↦ Not }
fn act (n : Nat) : Int = let i : Int = int_of n in ";

/// A program that exits with `act` of the number of its arguments.
fn program(act: &str) -> String {
    format!(
        "{SHARED}{act}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (act (count arguments)))) }}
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

fn build(folder: &Path, act: &str) -> Output {
    let path = |name: &str| folder.join(name);
    std::fs::write(path("program.ken"), program(act)).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    Command::new(KEN)
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap()
}

fn interpreted(folder: &Path, arguments: &[&str]) -> Option<i32> {
    let run = Command::new(KEN)
        .arg("run")
        .arg(folder.join("program.ken"))
        .arg("--")
        .args(arguments)
        .output()
        .unwrap();
    end(&run, 101, "_int has zero divisor")
}

/// The program builds, and both lanes end as `expected` says for no argument, for one, and
/// so on.
#[track_caller]
fn answers(act: &str, expected: [Option<i32>; 4]) {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let built = build(folder.path(), act);
    assert!(built.status.success(), "{act}\n{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    for (count, expected) in expected.into_iter().enumerate() {
        let arguments = &["a", "b", "c"][..count];
        let native = Command::new(Path::new(executable.trim()))
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            [
                end(&native, 1, "ken native trap: "),
                interpreted(folder.path(), arguments),
            ],
            [expected; 2],
            "{act}\n{count} arguments: native, then interpreter"
        );
    }
}

/// The program that was found. The other function is a `λ` for both arguments.
#[test]
fn one_divides_after_its_first_argument() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ late; False ↦ plus } in idle (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

/// The same with the arms exchanged. It divides by zero for one argument.
#[test]
fn the_other_one_divides() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ plus; False ↦ late } in idle (λa. g a) (sub_int i 1) n",
        [Some(7), None, Some(7), Some(7)],
    );
}

#[test]
fn one_divides_after_its_second_argument_of_three() {
    answers(
        "let g : Int → Int → Int → Int = match leq_int i 0 { True ↦ second3; False ↦ plus3 } in idle3 (λa b. g a b) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

#[test]
fn one_divides_after_its_first_argument_of_three() {
    answers(
        "let g : Int → Int → Int → Int = match leq_int i 0 { True ↦ first3; False ↦ plus3 } in idle3 (λa b. g a b) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

/// A choice in one arm of the choice.
#[test]
fn a_choice_in_a_choice() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ (match leq_int i 3 { True ↦ late; False ↦ plus }); False ↦ plus } in idle (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

/// The arm that divides also binds values, which the other one does not have.
#[test]
fn the_arm_that_divides_binds_values() {
    answers(
        "let k : Int → Int → Int = λa. let v : Int = div_int 100 a in λb. add_int v b in
  let g : Int → Int → Int =
    match three_of i { Not ↦ plus; MkThree p q r ↦ λa. k (add_int a q) } in
  add_int (idle (λa. g a) i n) (k 1 1)",
        [None, Some(108), Some(108), Some(108)],
    );
}

/// What divides stands in a field of what the function answers.
#[test]
fn the_function_stands_in_a_field() {
    answers(
        "let g : Int → Box = match leq_int i 0 { True ↦ box_of_late; False ↦ plus_box } in idle_box (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

#[test]
fn the_function_stands_in_a_pair() {
    answers(
        "let g : Int → Two = match leq_int i 0 { True ↦ pair_of_late; False ↦ plus_pair } in idle_pair (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

/// Neither is a `λ` below the first one, so the choice stays there.
#[test]
fn both_divide_after_their_first_argument() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ late; False ↦ later } in idle (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

#[test]
fn one_divides_before_it_makes_a_value() {
    answers(
        "let g : Int → Box = match leq_int i 0 { True ↦ late_box; False ↦ plus_box } in idle_box (λa. g a) i n",
        [None, Some(7), Some(7), Some(7)],
    );
}

/// A recursive function keeps its name below the first `λ`. With one argument it is finished,
/// so the choice is written as one function of both.
#[test]
fn a_recursive_function_with_both_arguments() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ many n; False ↦ plus } in full (λa b. g a b) i n",
        [4, 5, 6, 7].map(Some),
    );
}

#[test]
fn a_recursive_function_that_nobody_calls() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ many n; False ↦ plus } in idle (λa. g a) i n",
        [7; 4].map(Some),
    );
}

#[test]
fn a_recursive_function_that_is_called_twice() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ plus; False ↦ many n } in twice (λa b. g a b) i n",
        [3, 7, 11, 15].map(Some),
    );
}

#[test]
fn a_primitive_beside_a_definition() {
    answers(
        "let g : Int → Int → Int = match leq_int i 0 { True ↦ add_int; False ↦ plus } in full (λa b. g a b) i n",
        [4, 5, 6, 7].map(Some),
    );
}
