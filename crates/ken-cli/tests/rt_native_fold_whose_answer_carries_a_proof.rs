//! A fold over a tree whose nodes hold their children in a container, where the answer is a
//! value with a proof about it. Each program runs through the interpreter and as a linked
//! native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §3.3 (an arm receives a lifted result for each
//! nested argument) and `spec/40-runtime/47-erasure-runtime-ir.md` §1 (a value with a proof
//! runs as the value alone).
//!
//! Durable invariant for every row. MEASURED: both lanes end with the stated exit code, for
//! no argument up to three. CLAIMED: the result of a child is the fold of that child, also
//! where the program reads the value out of it or puts it beside a proof. THE GAP: an answer
//! that holds a function is refused, and has its sentinel in
//! `lang_ih_collapsed_sigma_spine.rs`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_pure)
import Core.Classes.LawfulClasses (charToInt, intToChar)

fn count (args : List Bytes) : Nat = match args { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn wrap (k : Int) : (x : Int) × Equal Int x x = (k, Refl)
"#;

/// A tree as deep as the program has arguments. Its innermost leaf holds 7.
const LISTS: &str = r#"data T = Leaf Int | Node (List T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 7; Suc m ↦ Node (Cons T (deep m) (Cons T (Leaf 4) (Nil T))) }
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput args _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (ANSWER))) }
"#;

/// The program in a directory inside the checkout, so it finds the catalog.
fn program(source: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::write(directory.path().join("program.ken"), source).unwrap();
    std::fs::write(directory.path().join("profile.json"), PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args(["program.ken", "native", "profile.json"].map(|name| directory.path().join(name)))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    directory
}

/// What `ken run` and the native program do with `count` arguments.
fn both_lanes(directory: &Path, count: usize) -> [Output; 2] {
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter
        .arg("run")
        .arg(directory.join("program.ken"))
        .arg("--");
    let native = Command::new(directory.join("native/ken-starter"));
    [interpreter, native].map(|mut lane| lane.args(vec!["x"; count]).output().unwrap())
}

#[track_caller]
fn assert_exits(source: &str, exits: [i32; 4]) {
    let directory = program(source);
    for (count, exit) in exits.into_iter().enumerate() {
        for ended in both_lanes(directory.path(), count) {
            assert_eq!(
                ended.status.code(),
                Some(exit),
                "{count} arguments: {ended:?}"
            );
            // A trap also ends with 1, and says so.
            assert!(ended.stderr.is_empty(), "{count} arguments: {ended:?}");
        }
    }
}

/// `answer` is a number made from the tree `(deep (count args))`.
fn folded(fold: &str, answer: &str) -> String {
    format!("{HEAD}{fold}{}", MAIN.replace("ANSWER", answer))
}

/// A fold `sum` over [`LISTS`] that answers `$ty`, with an arm for a leaf that holds `k`, one
/// for no children, and one for the first child `p` and the rest `more`.
fn over_a_list(helper: &str, ty: &str, leaf: &str, none: &str, some: &str) -> String {
    format!(
        "{LISTS}{helper}fn sum (t : T) : {ty} = match t {{ Leaf k ↦ {leaf};
  Node c ↦ match c {{ Nil ↦ {none}; Cons p more ↦ {some} }} }}\n"
    )
}

const NUMBER: &str = "(x : Int) × Equal Int x x";
/// The fold's answer for the whole tree.
const WHOLE: &str = "(sum (deep (count args)))";

/// A fold that answers [`NUMBER`], where `some` is the arm for a child.
#[track_caller]
fn number(some: &str, exits: [i32; 4]) {
    let fold = over_a_list("", NUMBER, "wrap k", "wrap 2", some);
    assert_exits(&folded(&fold, &format!("{WHOLE}.1")), exits);
}

mod the_value_is_read {
    use super::*;

    #[test]
    fn out_of_the_result() {
        number(
            "wrap (add_int (recursive result for p).1 3)",
            [7, 10, 13, 16],
        );
    }

    #[test]
    fn after_a_let() {
        number(
            "let r : (x : Int) × Equal Int x x = recursive result for p in wrap (add_int r.1 3)",
            [7, 10, 13, 16],
        );
    }

    #[test]
    fn by_a_function() {
        let helper = "fn more_by (k : Int) (r : (x : Int) × Equal Int x x) : (x : Int) × Equal Int x x = wrap (add_int r.1 k)\n";
        let fold = over_a_list(
            helper,
            NUMBER,
            "wrap k",
            "wrap 2",
            "more_by 3 (recursive result for p)",
        );
        assert_exits(&folded(&fold, &format!("{WHOLE}.1")), [7, 10, 13, 16]);
    }

    #[test]
    fn to_choose_and_again_in_each_arm() {
        number(
            "match leq_int (recursive result for p).1 9 {
    True ↦ wrap (add_int (recursive result for p).1 3); False ↦ wrap (add_int (recursive result for p).1 20) }",
            [7, 10, 30, 50],
        );
    }

    /// The value divides by zero for one argument and more. Each lane has its own exit code
    /// for a fault.
    #[test]
    fn and_a_fault_in_it_stops_both_lanes() {
        let fold = over_a_list(
            "",
            NUMBER,
            "wrap k",
            "wrap 2",
            "wrap (div_int 100 (sub_int (recursive result for p).1 7))",
        );
        let directory = program(&folded(&fold, &format!("{WHOLE}.1")));
        let exits = |count| both_lanes(directory.path(), count).map(|ended| ended.status.code());
        assert_eq!(exits(0), [Some(7), Some(7)]);
        assert_eq!(exits(1), [Some(101), Some(1)]);
    }
}

mod the_child_stands {
    use super::*;

    #[test]
    fn in_a_pair_with_a_number() {
        let fold = r#"data T = Leaf Int | Node (List ((x : T) × Int))
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1;
  Suc m ↦ Node (Cons ((x : T) × Int) (deep m, 4) (Cons ((x : T) × Int) (deep m, 3) (Nil ((x : T) × Int)))) }
fn sum (t : T) : (x : Int) × Equal Int x x = match t { Leaf k ↦ wrap k; Node c ↦ match c { Nil ↦ wrap 2;
  Cons p more ↦ wrap (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).1)) } }
"#;
        assert_exits(&folded(fold, &format!("{WHOLE}.1")), [1, 3, 9, 27]);
    }

    #[test]
    fn in_a_pair_with_a_proof() {
        let fold = r#"data T = Leaf Int | Node (List ((x : T) × ((z : Int) → Equal Int z z)))
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 7; Suc m ↦
  Node (Cons ((x : T) × ((z : Int) → Equal Int z z)) (deep m, λz. Refl) (Nil ((x : T) × ((z : Int) → Equal Int z z)))) }
fn sum (t : T) : (x : Int) × Equal Int x x = match t { Leaf k ↦ wrap k; Node c ↦ match c { Nil ↦ wrap 2;
  Cons p more ↦ wrap (add_int (recursive result for p).1 3) } }
"#;
        assert_exits(&folded(fold, &format!("{WHOLE}.1")), [7, 10, 13, 16]);
    }

    #[test]
    fn in_a_container_of_the_program() {
        let fold = r#"data Bag (a : Type) : Type where { Empty : Bag a; One : a → Bag a; Join : Bag a → Bag a → Bag a }
data T = Leaf Int | Node (Bag T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 7; Suc m ↦ Node (Join T (One T (deep m)) (One T (Leaf 4))) }
fn sum (t : T) : (x : Int) × Equal Int x x = match t { Leaf k ↦ wrap k; Node c ↦ match c { Empty ↦ wrap 2;
  One p ↦ wrap (add_int (recursive result for p).1 3);
  Join l r ↦ wrap (add_int (recursive result for l).1 (mul_int 2 (recursive result for r).1)) } }
"#;
        assert_exits(&folded(fold, &format!("{WHOLE}.1")), [7, 24, 41, 58]);
    }
}

mod the_answer_is {
    use super::*;

    #[test]
    fn a_character() {
        let fold = over_a_list(
            "",
            "Char",
            "'a'",
            "'z'",
            "match leq_int (charToInt (recursive result for p)) 97 { True ↦ 'c'; False ↦ 'a' }",
        );
        assert_exits(
            &folded(&fold, &format!("charToInt {WHOLE}")),
            [97, 99, 97, 99],
        );
    }

    /// The fold that `lang_ih_collapsed_sigma_spine.rs` prepares.
    #[test]
    fn a_character_made_from_a_code() {
        let fold = r#"fn char_or_zero (code : Int) : Char = match intToChar code { Some ch ↦ ch; None ↦ '0' }
data Bag (a : Type) : Type where { Empty : Bag a; One : a → Bag a; Join : Bag a → Bag a → Bag a }
data Tree = Leaf | Node Int (Bag Tree)
fn grow (items : List Bytes) : Tree = match items { Nil ↦ Leaf;
  Cons item rest ↦ Node (bytes_length item) (Join Tree (One Tree (grow rest)) (Empty Tree)) }
fn fold (tree : Tree) : Char = match tree { Leaf ↦ '0'; Node code bag ↦ match bag { Empty ↦ '0'; One child ↦ fold child;
  Join left _right ↦ char_or_zero (add_int (charToInt (recursive result for left)) code) } }
"#;
        assert_exits(
            &folded(fold, "charToInt (fold (grow args))"),
            [48, 49, 50, 51],
        );
    }

    #[test]
    fn a_proof_inside_a_proof() {
        let ty = "(q : (x : Int) × Equal Int x x) × ((z : Int) → Equal Int z z)";
        let helper = format!("fn both (k : Int) : {ty} = (wrap k, λz. Refl)\n");
        let some = "both (add_int (recursive result for p).1.1 3)";
        let fold = over_a_list(&helper, ty, "both k", "both 2", some);
        assert_exits(&folded(&fold, &format!("{WHOLE}.1.1")), [7, 10, 13, 16]);
    }

    /// The answer holds two numbers and one proof. `numbers` reads both, and `make` builds it.
    #[track_caller]
    fn two_numbers(ty: &str, make: &str, numbers: [&str; 2]) {
        let helper = format!("fn two (k : Int) (l : Int) : {ty} = {make}\n");
        let [first, second] = numbers;
        let result = "(recursive result for p)";
        let some =
            format!("two (add_int {result}{first} 3) (add_int {result}{second} {result}{first})");
        let fold = over_a_list(&helper, ty, "two k 1", "two 2 5", &some);
        let answer = format!("add_int {WHOLE}{first} (mul_int 3 {WHOLE}{second})");
        assert_exits(&folded(&fold, &answer), [10, 34, 67, 109]);
    }

    #[test]
    fn a_proof_over_two_numbers() {
        two_numbers(
            "(q : (x : Int) × Int) × Equal ((y : Int) × Int) q q",
            "((k, l), Refl)",
            [".1.1", ".1.2"],
        );
    }

    #[test]
    fn a_proof_between_two_numbers() {
        two_numbers(
            "(x : Int) × ((e : Equal Int x x) × Int)",
            "(k, (Refl, l))",
            [".1", ".2.2"],
        );
    }

    #[test]
    fn a_proof_before_a_number() {
        let ty = "(e : (z : Int) → Equal Int z z) × Int";
        let helper = format!("fn proved (k : Int) : {ty} = (λz. Refl, k)\n");
        let some = "proved (add_int (recursive result for p).2 3)";
        let fold = over_a_list(&helper, ty, "proved k", "proved 2", some);
        assert_exits(&folded(&fold, &format!("{WHOLE}.2")), [7, 10, 13, 16]);
    }

    /// A record with one field left at run time, which is then the field alone.
    #[track_caller]
    fn a_record(fields: &str, value: &str) {
        let helper = format!(
            "record Box {{ {fields} }}
fn val_of (b : Box) : Int = b.val
fn box (k : Int) : Box = {{ {value} }}\n"
        );
        let some = "box (add_int (val_of (recursive result for p)) 3)";
        let fold = over_a_list(&helper, "Box", "box k", "box 2", some);
        assert_exits(&folded(&fold, &format!("{WHOLE}.val")), [7, 10, 13, 16]);
    }

    #[test]
    fn a_record_with_one_field() {
        a_record("val : Int", "val = k");
    }

    #[test]
    fn a_record_of_a_number_and_a_proof() {
        a_record(
            "val : Int, ok : (z : Int) → Equal Int z z",
            "val = k, ok = λz. Refl",
        );
    }

    /// The child's action is performed after another one.
    #[test]
    fn an_action_with_a_proof() {
        let ty = "(act : HostIO FullAccess Int) × ((z : Int) → Equal Int z z)";
        let helper = format!(
            "fn answer (n : Int) : {ty} = (host_pure FullAccess Int n, λz. Refl)
fn act_of (r : {ty}) : HostIO FullAccess Int = r.1\n"
        );
        let some = "(host_bind FullAccess Int Int (host_pure FullAccess Int 0) (λ_. act_of (recursive result for p)), λz. Refl)";
        let fold = over_a_list(&helper, ty, "answer k", "answer 2", some);
        let main = MAIN.replace(
            "host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (ANSWER)))",
            "host_bind FullAccess Int ExitCode (act_of (sum (deep (count args))))
    (λn. host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n)))",
        );
        assert_exits(&format!("{HEAD}{fold}{main}"), [7, 7, 7, 7]);
    }
}

/// The fold answers a plain number, and its result for a child goes into a pair with a proof.
/// `pick` recurses over a number of the tree, so the pair is an argument at run time.
#[test]
fn a_plain_result_is_put_beside_a_proof() {
    let fold = r#"data T = Leaf Int | Node Nat (List T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 7; Suc m ↦ Node m (Cons T (deep m) (Cons T (Leaf 4) (Nil T))) }
fn pick (n : Nat) (r : (x : Int) × Equal Int x x) : Int = match n { Zero ↦ r.1; Suc m ↦ add_int 5 (pick m r) }
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node n c ↦ match c { Nil ↦ 2; Cons p more ↦ pick n (recursive result for p, Refl) } }
"#;
    assert_exits(&folded(fold, WHOLE), [7, 7, 12, 22]);
}
