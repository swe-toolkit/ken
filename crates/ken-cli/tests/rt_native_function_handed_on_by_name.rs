//! LANG-NATIVE-RECURSIVE-FUNCTION-PASSED-BY-NAME: a function that is handed on by its bare
//! name, as in `get key leq table`, builds natively like the same function with a `λ`
//! around it.
//!
//! **Promise classes.** That the native program answers, or faults, as `ken run` does is a
//! durable invariant (`spec/40-runtime/42-evaluation.md` §2), and so is that these programs
//! build. The answers are what the text of each program says.
//!
//! **MEASURED:** the exit status in both lanes for zero to three arguments, whose number
//! the program computes with. **CLAIMED:** a definition, a primitive or a constructor may
//! be handed on by its name, with some of its arguments, and as the answer of a choice, and
//! what is given to it is computed once, before it is handed on. **GAP:** the listed forms.
//! Refused are a list of functions, a recursive function that answers a function, and in a
//! field of a record a choice between functions or a function with an argument that can
//! fault. Functions that answer a host computation are not the subject of this file.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What the rows share. `tally d k` adds up the numbers `x` with `d k x`, each with one more.
const SHARED: &str =
    "fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ add_int 1 (int_of m) }
fn sum (xs : List Int) : Int = match xs { Nil ↦ (0 : Int); Cons x r ↦ add_int x (sum r) }
fn map (a : Type) (b : Type) (f : a → b) (xs : List a) : List b =
  match xs { Nil ↦ Nil b; Cons x r ↦ Cons b (f x) (map a b f r) }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
fn at_most (a : Nat) (b : Nat) : Bool =
  match a { Zero ↦ True; Suc x ↦ match b { Zero ↦ False; Suc y ↦ at_most x y } }
fn same (a : Nat) (b : Nat) : Bool = match a {
  Zero ↦ (match b { Zero ↦ True; Suc _ ↦ False });
  Suc x ↦ match b { Zero ↦ False; Suc y ↦ same x y } }
fn upto (n : Nat) : List Nat =
  match n { Zero ↦ Cons Nat Zero (Nil Nat); Suc m ↦ Cons Nat n (upto m) }
fn tally (d : Nat → Nat → Bool) (k : Nat) (xs : List Nat) : Int = match xs { Nil ↦ (0 : Int);
  Cons x r ↦ match d k x { True ↦ add_int (int_of x) (tally d k r); False ↦ tally d k r } }
fn keep (d : Nat → Bool) (xs : List Nat) : Int = match xs { Nil ↦ (0 : Int);
  Cons x r ↦ match d x { True ↦ add_int (int_of x) (keep d r); False ↦ keep d r } }
fn never (d : Nat → Bool) (xs : List Nat) : Int =
  match xs { Nil ↦ (0 : Int); Cons x r ↦ add_int (int_of x) (never d r) }
-- It divides by zero for one.
fn seven (n : Nat) : Nat =
  match leq_int (div_int 7 (sub_int (int_of n) 2)) 0 { True ↦ Zero; False ↦ n2 }
const n2 : Nat = Suc (Suc Zero)
const n5 : Nat = Suc (Suc (Suc n2))
";

/// A program that exits with `act` of the number of its arguments.
fn program(declarations: &str) -> String {
    format!(
        "program capabilities FS AFull

import Capability.Process.Exit (host_pure)

{SHARED}
{declarations}

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (act (count arguments)))) }}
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

/// AC-1. A recursive comparison by its name, given to a function that walks a tree.
#[test]
fn a_recursive_function() {
    answers(
        "data Table k v = Leaf | Node (Table k v) k v (Table k v)
fn get (k : Type) (v : Type) (leq : k → k → Bool) (key : k) (t : Table k v) : Option v =
  match t { Leaf ↦ None v; Node l k2 v2 r ↦ match leq key k2 {
    True ↦ match leq k2 key { True ↦ Some v v2; False ↦ get k v leq key l };
    False ↦ get k v leq key r } }
fn build (n : Nat) : Table Nat Int = match n { Zero ↦ Leaf Nat Int;
  Suc m ↦ Node Nat Int (build m) n (mul_int (int_of n) 10) (Leaf Nat Int) }
fn act (n : Nat) : Int = match get Nat Int at_most n (build n2) {
  None ↦ (7 : Int); Some found ↦ found }",
        [7, 20, 30, 7].map(Some),
    );
}

/// AC-1. One name at three places.
#[test]
fn one_name_at_three_places() {
    answers(
        "fn act (n : Nat) : Int = add_int (tally at_most n (upto n5))
  (add_int (tally at_most n2 (upto n)) (tally at_most n5 (upto n)))",
        [21, 20, 21, 22].map(Some),
    );
}

/// AC-1. The name under a `let`.
#[test]
fn a_name_under_a_let() {
    answers(
        "fn act (n : Nat) : Int = let f : Nat → Nat → Bool = at_most in
  add_int (tally f n (upto n5)) (tally f n2 (upto n))",
        [21, 20, 21, 22].map(Some),
    );
}

/// AC-1. A primitive by its name.
#[test]
fn a_primitive() {
    answers(
        "fn put (a : Type) (d : a → a → Bool) (x : a) (xs : List a) : List a = match xs { Nil ↦ Cons a x (Nil a);
  Cons y ys ↦ match d x y { True ↦ Cons a x (Cons a y ys); False ↦ Cons a y (put a d x ys) } }
fn sorted (a : Type) (d : a → a → Bool) (xs : List a) : List a =
  match xs { Nil ↦ Nil a; Cons y ys ↦ put a d y (sorted a d ys) }
fn weigh (xs : List Int) (w : Int) : Int =
  match xs { Nil ↦ 0; Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }
fn act (n : Nat) : Int =
  weigh (sorted Int leq_int (Cons Int 9 (Cons Int (int_of n) (Cons Int 4 (Nil Int))))) 1",
        [36, 37, 38, 39].map(Some),
    );
}

/// AC-1. A primitive as the only field of an instance.
#[test]
fn a_primitive_in_an_instance() {
    answers(
        "class Before a { before : a → a → Bool }
instance Before Int { before = leq_int }
fn put (a : Type) (d : Before a) (x : a) (xs : List a) : List a = match xs { Nil ↦ Cons a x (Nil a);
  Cons y ys ↦ match d.before x y { True ↦ Cons a x (Cons a y ys); False ↦ Cons a y (put a d x ys) } }
fn sorted (a : Type) (d : Before a) (xs : List a) : List a =
  match xs { Nil ↦ Nil a; Cons y ys ↦ put a d y (sorted a d ys) }
fn weigh (xs : List Int) (w : Int) : Int =
  match xs { Nil ↦ 0; Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }
fn act (n : Nat) : Int = add_int
  (weigh (sorted Int Before_instance_Int (Cons Int 9 (Cons Int (int_of n) (Cons Int 4 (Nil Int))))) 1)
  (weigh (put Int Before_instance_Int (int_of n) (Cons Int 2 (Nil Int))) 1)",
        [41, 43, 46, 49].map(Some),
    );
}

/// AC-1. A name in the only field of a record.
#[test]
fn a_name_in_a_field() {
    answers(
        "record Order { before : Nat → Nat → Bool }
fn ordered (d : Order) (k : Nat) (xs : List Nat) : Int = match xs { Nil ↦ (0 : Int);
  Cons x r ↦ match d.before k x { True ↦ add_int (int_of x) (ordered d k r); False ↦ ordered d k r } }
fn act (n : Nat) : Int = ordered { before = at_most } n (upto n5)",
        [21, 20, 18, 15].map(Some),
    );
}

/// AC-2. A field of a record holds a function with an argument that is computed.
#[test]
fn a_name_with_an_argument_in_a_field() {
    answers(
        "record Rule { holds : Nat → Bool, more : Int }
fn ruled (d : Rule) (xs : List Nat) : Int = match xs { Nil ↦ d.more;
  Cons x r ↦ match d.holds x { True ↦ add_int (int_of x) (ruled d r); False ↦ ruled d r } }
fn act (n : Nat) : Int = ruled ({ holds = at_most (plus n n), more = 3 } : Rule) (upto n5)",
        [24, 21, 14, 3].map(Some),
    );
}

/// AC-2. The function has one argument already, and it is computed.
#[test]
fn a_name_with_an_argument() {
    answers(
        "fn act (n : Nat) : Int = keep (at_most (plus n n)) (upto n5)",
        [21, 18, 11, 1].map(Some),
    );
}

/// AC-2. The same at two places.
#[test]
fn a_name_with_an_argument_at_two_places() {
    answers(
        "fn act (n : Nat) : Int =
  add_int (keep (at_most (plus n n)) (upto n5)) (keep (at_most (plus n n)) (upto n))",
        [22, 18, 11, 1].map(Some),
    );
}

/// AC-2. The argument comes from a call of the function around it.
#[test]
fn a_name_with_the_answer_of_the_function_around_it() {
    answers(
        "fn size (i : Int) : Nat = match leq_int i 0 { True ↦ Zero; False ↦ n2 }
fn deep (xs : List Nat) : Int = match xs { Nil ↦ (0 : Int);
  Cons x r ↦ add_int (int_of x) (keep (at_most (size (deep r))) (upto n2)) }
fn act (n : Nat) : Int = deep (upto n)",
        [7, 5, 6, 7].map(Some),
    );
}

/// AC-1. A choice between two names, for both answers of it.
#[test]
fn a_choice_between_two_names() {
    answers(
        "fn act (n : Nat) : Int =
  tally (match same n Zero { True ↦ at_most; False ↦ same }) n (upto n5)",
        [21, 2, 3, 4].map(Some),
    );
}

/// AC-1. The same choice under a `let`.
#[test]
fn a_choice_between_two_names_under_a_let() {
    answers(
        "fn act (n : Nat) : Int = let g : Nat → Nat → Bool = match same n Zero { True ↦ at_most; False ↦ same } in
  tally g n (upto n5)",
        [21, 2, 3, 4].map(Some),
    );
}

/// AC-2a. A choice between two written functions, for both answers of it.
#[test]
fn a_choice_between_two_lambdas() {
    answers(
        "fn act (n : Nat) : Int =
  let g : Int → Int = match leq_int (int_of n) 2 { True ↦ λy. y; False ↦ λy. add_int y 1 } in
  sum (map Int Int g (Cons Int (int_of n) (Cons Int 2 (Nil Int))))",
        [3, 4, 7, 8].map(Some),
    );
}

/// AC-2. A choice between two functions that have an argument each.
#[test]
fn a_choice_between_two_names_with_an_argument() {
    answers(
        "fn act (n : Nat) : Int =
  keep (match same n n2 { True ↦ at_most (plus n n); False ↦ same (Suc n) }) (upto n5)",
        [2, 3, 11, 5].map(Some),
    );
}

/// What is given to a function is computed before the function is handed on. So the program
/// ends in the fault for one argument, though nobody calls the function.
#[test]
fn a_fault_in_an_argument_of_a_function_that_nobody_calls() {
    answers(
        "fn act (n : Nat) : Int = keep (at_most (seven n)) (Nil Nat)",
        [Some(1), None, Some(1), Some(1)],
    );
}

/// The same for what decides a choice.
#[test]
fn a_fault_in_a_choice_of_a_function_that_nobody_calls() {
    answers(
        "fn act (n : Nat) : Int =
  never (match same (seven n) Zero { True ↦ at_most n; False ↦ same (Suc n) }) (upto n)",
        [Some(1), None, Some(6), Some(10)],
    );
}

/// A constructor by its name.
#[test]
fn a_constructor() {
    answers(
        "fn act (n : Nat) : Int = sum (map Nat Int int_of (map Nat Nat Suc (upto n)))",
        [2, 5, 9, 14].map(Some),
    );
}

/// A constructor of a type with a parameter.
#[test]
fn a_constructor_with_a_type_argument() {
    answers(
        "fn total (xs : List (Option Nat)) : Int = match xs { Nil ↦ (0 : Int);
  Cons o r ↦ match o { None ↦ total r; Some x ↦ add_int (int_of x) (total r) } }
fn act (n : Nat) : Int = total (map Nat (Option Nat) (Some Nat) (upto n))",
        [1, 3, 6, 10].map(Some),
    );
}

/// A constructor with a field that is computed.
#[test]
fn a_constructor_with_an_argument() {
    answers(
        "fn first (xs : List (List Nat)) : List Nat = match xs { Nil ↦ Nil Nat; Cons x _ ↦ x }
fn act (n : Nat) : Int = sum (map Nat Int int_of
  (first (map (List Nat) (List Nat) (Cons Nat (plus n n)) (Cons (List Nat) (upto n) (Nil (List Nat))))))",
        [2, 6, 11, 17].map(Some),
    );
}
