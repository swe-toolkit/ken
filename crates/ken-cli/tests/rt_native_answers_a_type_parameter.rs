//! A recursive function whose answer is a value of one of its own type parameters, such as a
//! fold over a list. Each program runs through the interpreter and as a linked native binary.
//!
//! SOURCE: `spec/30-surface/33-declarations.md` (a function takes types as parameters) and
//! `spec/40-runtime/42-evaluation.md` §3.3 (a match gives the arm of the constructor that it
//! finds).
//!
//! **The rows that end in both lanes** are a durable invariant. MEASURED: each program
//! builds, and both lanes print the stated text and end with the stated exit code, for no
//! argument up to two or three; where the program divides by zero, both stop with a
//! message. CLAIMED: a match whose answer has a type parameter for its type builds and runs
//! as any other. THE GAP: the four forms below, and a parameter that stands for a
//! proposition, which is refused and has its rows in `nc14_data_match_lowering.rs` of
//! `ken-elaborator`.
//!
//! **The four rows named `…_is_refused`** are transition sentinels. MEASURED: `ken run` ends
//! with the stated text and exit code, and the native build is refused with the stated
//! reason, so there is no native program to run. CLAIMED: native code has no form yet for
//! such an answer, and says so instead of building something else. THE GAP: one program for
//! each form. Each row says where the boundary is, why it stands, and what retires it. A
//! row that goes red because its program builds becomes a row of the first kind, through
//! [`assert_ends`] and with the same numbers; if the numbers then differ, the build is wrong.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `(numbers args)` is 1, 2, … for as many arguments as the program has, and `(sum …)` adds
/// numbers up.
const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (print_line)
import Data.Collections.List (foldl)

fn numbered (k : Int) (args : List Bytes) : List Int =
  match args { Nil ↦ Nil Int; Cons _ rest ↦ Cons Int k (numbered (add_int k 1) rest) }
fn numbers (args : List Bytes) : List Int = numbered 1 args
fn sum (xs : List Int) : Int = match xs { Nil ↦ 0; Cons h t ↦ add_int h (sum t) }
proc say (text : String) : HostIO FullAccess Unit visits [Console] =
  host_console FullAccess Unit (print_line text)
fn ended (code : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw code))
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput args _ _ ↦ ACTION }
"#;

/// The program that performs `action`, built in a directory inside the checkout, so it finds
/// the catalog. `action` may use `args`.
fn build(declarations: &str, action: &str) -> (tempfile::TempDir, Output) {
    let source = format!("{HEAD}{declarations}{}", MAIN.replace("ACTION", action));
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    std::fs::write(directory.path().join("program.ken"), source).unwrap();
    std::fs::write(directory.path().join("profile.json"), PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args(["program.ken", "native", "profile.json"].map(|name| directory.path().join(name)))
        .output()
        .unwrap();
    (directory, built)
}

/// What `ken run` does with `count` arguments.
fn interpreted(directory: &Path, count: usize) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(directory.join("program.ken"))
        .arg("--")
        .args(vec!["x"; count])
        .output()
        .unwrap()
}

/// What the native program does with `count` arguments.
fn native(directory: &Path, count: usize) -> Output {
    Command::new(directory.join("native/ken-starter"))
        .args(vec!["x"; count])
        .output()
        .unwrap()
}

/// In both lanes the program prints the text and ends with the code given for 0, 1, …
/// arguments.
#[track_caller]
fn assert_ends(declarations: &str, action: &str, expected: &[(&str, i32)]) {
    let (directory, built) = build(declarations, action);
    assert!(built.status.success(), "{built:?}");
    for (count, (text, code)) in expected.iter().enumerate() {
        for ended in [
            interpreted(directory.path(), count),
            native(directory.path(), count),
        ] {
            assert_eq!(
                (std::str::from_utf8(&ended.stdout), ended.status.code()),
                (Ok(*text), Some(*code)),
                "{count} arguments: {ended:?}"
            );
            // A trap also ends with 1, and says so.
            assert!(ended.stderr.is_empty(), "{count} arguments: {ended:?}");
        }
    }
}

/// The program ends with the number `answer`, made from `args`.
#[track_caller]
fn assert_exits(declarations: &str, answer: &str, codes: [i32; 4]) {
    let action = format!("ended ({answer})");
    assert_ends(declarations, &action, &codes.map(|code| ("", code)));
}

/// For a transition sentinel: `ken run` ends as `expected`, and the native build is refused
/// with `reason`.
#[track_caller]
fn assert_refused(declarations: &str, action: &str, expected: &[(&str, i32)], reason: &str) {
    let (directory, built) = build(declarations, action);
    for (count, (text, code)) in expected.iter().enumerate() {
        let ended = interpreted(directory.path(), count);
        assert_eq!(
            (std::str::from_utf8(&ended.stdout), ended.status.code()),
            (Ok(*text), Some(*code)),
            "{ended:?}"
        );
    }
    assert!(!built.status.success(), "{built:?}");
    let said = String::from_utf8_lossy(&built.stderr);
    assert!(said.contains(reason), "{said}");
}

const FROM_THE_LEFT: &str = r#"fn from_left (a : Type) (b : Type) (f : b → a → b) (z : b) (xs : List a) : b =
  match xs { Nil ↦ z; Cons h t ↦ from_left a b f (f z h) t }
"#;
const FROM_THE_RIGHT: &str = r#"fn from_right (a : Type) (b : Type) (f : a → b → b) (z : b) (xs : List a) : b =
  match xs { Nil ↦ z; Cons h t ↦ f h (from_right a b f z t) }
"#;
/// Both depend on the order of the numbers.
const DOUBLE_AND_ADD: &str = "λs. λx. add_int (mul_int s 2) x";

mod a_fold_over_a_list {
    use super::*;

    #[test]
    fn from_the_left() {
        let answer = format!("from_left Int Int ({DOUBLE_AND_ADD}) 1 (numbers args)");
        assert_exits(FROM_THE_LEFT, &answer, [1, 3, 8, 19]);
    }

    #[test]
    fn from_the_right() {
        let answer = "from_right Int Int (λx. λs. add_int (mul_int s 2) x) 1 (numbers args)";
        assert_exits(FROM_THE_RIGHT, answer, [1, 3, 9, 25]);
    }

    #[test]
    fn of_the_catalog() {
        let answer = format!("foldl Int Int ({DOUBLE_AND_ADD}) 1 (numbers args)");
        assert_exits("", &answer, [1, 3, 8, 19]);
    }

    #[test]
    fn of_the_catalog_to_a_record() {
        let declarations = r#"data Seen = MkSeen Int Int
fn see (s : Seen) (x : Int) : Seen =
  match s { MkSeen many total ↦ MkSeen (add_int many 1) (add_int (mul_int total 2) x) }
fn weigh (s : Seen) : Int = match s { MkSeen many total ↦ add_int many (mul_int total 4) }
"#;
        let answer = "weigh (foldl Int Seen see (MkSeen 1 0) (numbers args))";
        assert_exits(declarations, answer, [1, 6, 19, 48]);
    }

    #[test]
    fn with_a_function_that_keeps_a_local_value() {
        let declarations = format!(
            "{FROM_THE_LEFT}fn scaled (xs : List Int) : Int =
  let k : Int = add_int (sum xs) 2 in from_left Int Int (λs. λx. add_int s (mul_int x k)) 1 xs\n"
        );
        assert_exits(&declarations, "scaled (numbers args)", [1, 4, 16, 49]);
    }
}

#[test]
fn a_fold_over_a_tree_with_two_calls() {
    let declarations = r#"data Tree a = Leaf | Node (Tree a) a (Tree a)
fn grown (k : Int) (args : List Bytes) : Tree Int =
  match args { Nil ↦ Leaf Int; Cons _ rest ↦ Node Int (grown (add_int k 1) rest) k (grown (add_int k 2) rest) }
fn fold (a : Type) (b : Type) (z : b) (f : b → a → b → b) (t : Tree a) : b =
  match t { Leaf ↦ z; Node l x r ↦ f (fold a b z f l) x (fold a b z f r) }
"#;
    let answer = "fold Int Int 1 (λl. λx. λr. add_int (add_int (mul_int l 2) x) (mul_int r 3)) (grown 1 args)";
    assert_exits(declarations, answer, [1, 6, 39, 244]);
}

mod the_answer_is {
    use super::*;

    /// The last of a list, or `z`, where both have the type `$ty` and `$types` are its
    /// variables.
    fn last(types: &str, names: &str, ty: &str) -> String {
        format!(
            "fn last {types} (z : {ty}) (xs : List ({ty})) : {ty} =
  match xs {{ Nil ↦ z; Cons h t ↦ last {names} h t }}\n"
        )
    }

    #[test]
    fn a_variable_with_an_argument() {
        let last = last("(f : Type → Type) (a : Type)", "f a", "f a");
        let answer = "add_int 10 (sum (last List Int (Nil Int) (Cons (List Int) (Cons Int 9 (Nil Int)) (Cons (List Int) (numbers args) (Nil (List Int))))))";
        assert_exits(&last, answer, [10, 11, 13, 16]);
    }

    /// Transition sentinel. Boundary: the declared answer is a function that ends in the
    /// parameter, `Int → a`. Why: the function gets that argument as a parameter of its own, but
    /// the function that it then calls is another one in each turn, taken out of the list.
    /// Retired when native code can keep a function made at run time in data.
    #[test]
    fn a_function_to_it_is_refused() {
        let last = last("(a : Type)", "a", "Int → a");
        let action = "ended (last Int (λx. x) (Cons (Int → Int) (λx. add_int x (sum (numbers args))) (Nil (Int → Int))) 5)";
        assert_refused(
            &last,
            action,
            &[("", 5), ("", 6), ("", 8)],
            "parameter 1 of decl:native-program::last is not passed unchanged at a recursive call",
        );
    }

    /// Transition sentinel. Boundary: the declared answer is a pair whose second part has a
    /// parameter for its type. Why: a pair has another native form if its second part is a
    /// proof, and `checked_stored_answer`, which reads the declared answer, does not learn
    /// what the parameter is. Retired when that reader is given the sorts of the function's
    /// own type parameters.
    #[test]
    fn a_pair_of_two_is_refused() {
        let last = last("(a : Type) (b : Type)", "a b", "(x : a) × b");
        let pair = "(x : Int) × Int";
        let action = format!(
            "ended (last Int Int (3, 0) (Cons ({pair}) (add_int 1 (sum (numbers args)), 40) (Nil ({pair})))).1"
        );
        assert_refused(
            &last,
            &action,
            &[("", 1), ("", 2), ("", 4)],
            "callable codomain head is not decided",
        );
    }
}

#[test]
fn a_match_inside_a_function_that_answers_a_list() {
    let declarations = r#"fn heads (a : Type) (z : a) (xs : List (List a)) : List a =
  match xs { Nil ↦ Nil a; Cons h t ↦ Cons a (match h { Nil ↦ z; Cons y _ ↦ y }) (heads a z t) }
"#;
    let answer = "sum (heads Int 7 (Cons (List Int) (numbers args) (Cons (List Int) (Cons Int 20 (numbers args)) (Nil (List Int)))))";
    assert_exits(declarations, answer, [27, 21, 21, 21]);
}

mod the_parameter_stands_for {
    use super::*;

    /// The number is longer than two machine words from two arguments on. Three of its
    /// 32-bit parts make the code.
    #[test]
    fn a_large_number() {
        let declarations = format!(
            "{FROM_THE_LEFT}fn part (n : Int) (unit : Int) : Int = mod_int (div_int n unit) 4294967296
fn parts (n : Int) : Int =
  add_int (mul_int (part n 18446744073709551616) 100) (add_int (mul_int (part n 4294967296) 10) (part n 1))\n"
        );
        let answer =
            "parts (from_left Int Int (λs. λx. mul_int (add_int s x) 4294967296) 1 (numbers args))";
        assert_exits(&declarations, answer, [1, 20, 220, 230]);
    }

    /// A `Char` is a number with a proof.
    #[test]
    fn a_character() {
        let declarations = format!(
            "{FROM_THE_LEFT}fn letters (args : List Bytes) : List Char =
  match args {{ Nil ↦ Nil Char; Cons _ rest ↦ Cons Char (match rest {{ Nil ↦ 'z'; Cons _ _ ↦ 'b' }}) (letters rest) }}\n"
        );
        let action = "host_bind FullAccess Unit ExitCode (say (list_char_to_string (Cons Char (from_left Char Char (λs. λx. x) 'a' (letters args)) (Nil Char)))) (λ_. ended 3)";
        assert_ends(&declarations, action, &[("a\n", 3), ("z\n", 3), ("z\n", 3)]);
    }

    #[test]
    fn two_types_in_one_program() {
        let declarations = format!(
            "{FROM_THE_LEFT}fn value (o : Option Int) : Int = match o {{ None ↦ 99; Some v ↦ v }}\n"
        );
        let answer = "add_int (value (from_left Int (Option Int) (λs. λx. Some Int x) (None Int) (numbers args))) (from_left Int Int (λs. λx. add_int s x) 20 (numbers args))";
        assert_exits(&declarations, answer, [119, 22, 25, 29]);
    }

    /// Transition sentinel. Boundary: the parameter stands for an action. Why: the answer of
    /// a recursive function comes back as a finished value, and an action is still to be
    /// performed. Retired when native code can perform an action that a recursive function
    /// answered, in the order that `ken run` keeps. `RT-NATIVE-STORED-ACTION-IS-NEVER-PERFORMED`
    /// alone does not retire it, since that package may refuse such a program.
    #[test]
    fn an_action_is_refused() {
        let action = r#"host_bind FullAccess Unit ExitCode (from_left Int (HostIO FullAccess Unit) (λbefore. λx. host_bind FullAccess Unit Unit before (λ_. say (match eq_int x 1 { True ↦ "first"; False ↦ "later" }))) (host_pure FullAccess Unit MkUnit) (numbers args)) (λ_. ended 7)"#;
        assert_refused(
            FROM_THE_LEFT,
            action,
            &[("", 7), ("first\n", 7), ("first\nlater\n", 7)],
            "a carried recursive hypothesis is an eliminated value, not a callable",
        );
    }

    /// Transition sentinel. Boundary: the parameter stands for a function. Why: as in
    /// `a_function_to_it_is_refused`, but the declared answer is only `b`, so the refusal
    /// comes later, where the program calls what it got back. Retired by the same event.
    #[test]
    fn a_function_is_refused() {
        let action = "ended ((from_left Int (Int → Int) (λg. λx. (λy. add_int (g y) x)) (λy. y) (numbers args)) 10)";
        assert_refused(
            FROM_THE_LEFT,
            action,
            &[("", 10), ("", 11), ("", 13)],
            "callee is not a closure",
        );
    }
}

/// The first value of the fold divides by the number of arguments. Both lanes say so and
/// print nothing where there are none.
#[test]
fn a_division_by_zero_in_the_first_value_stops_the_program() {
    let action = "ended (from_left Int Int (λs. λx. add_int s x) (div_int 6 (sum (numbers args))) (numbers args))";
    let (directory, built) = build(FROM_THE_LEFT, action);
    assert!(built.status.success(), "{built:?}");
    for (ended, code) in [
        (interpreted(directory.path(), 0), 101),
        (native(directory.path(), 0), 1),
    ] {
        assert_eq!(ended.status.code(), Some(code), "{ended:?}");
        assert!(ended.stdout.is_empty(), "{ended:?}");
        assert!(!ended.stderr.is_empty(), "{ended:?}");
    }
    for (count, code) in [(1, 7), (2, 5), (3, 7)] {
        for ended in [
            interpreted(directory.path(), count),
            native(directory.path(), count),
        ] {
            assert_eq!(ended.status.code(), Some(code), "{ended:?}");
        }
    }
}

/// The arms of the inner match take a proof before they answer the parameter.
#[test]
fn an_inner_match_whose_arms_take_a_proof() {
    let declarations = r#"fn Fine (n : Nat) : Prop = match n { Zero ↦ Top; Suc m ↦ Fine m }
theorem fine (n : Nat) : Fine n = match n { Zero ↦ Proved; Suc m ↦ fine m }
fn many (args : List Bytes) : Nat = match args { Nil ↦ Zero; Cons _ rest ↦ Suc (many rest) }
fn down (a : Type) (n : Nat) (k : Nat) (none : a) (some : a) : a =
  match n {
    Zero ↦ let chosen : Fine k → a = match k { Zero ↦ λp. none; Suc j ↦ λp. some } in chosen (fine k);
    Suc m ↦ down a m k none some
  }
"#;
    let answer = "down Int (many args) (many args) 30 (sum (numbers args))";
    assert_exits(declarations, answer, [30, 1, 3, 6]);
}
