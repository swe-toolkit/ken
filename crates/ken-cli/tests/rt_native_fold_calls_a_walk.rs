//! A fold over a tree whose arm calls a recursive function that takes a function, such as
//! `map`. Each program runs through the interpreter and as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer, and a
//! fault in a strict position is seen) and §3.3 (the results of an arm).
//!
//! Durable invariant for every row. MEASURED: the native build succeeds, and both lanes end
//! with the stated exit code for no argument up to three, which make a tree of one level up
//! to four; where a program divides by zero, both stop, and its twin with another divisor
//! answers. CLAIMED: whether such an arm also reads the result of a child does not decide
//! if it builds. THE GAP: the containers are a list and `Option`. Two forms are not shown.
//! A function that is chosen while the program runs, or taken out of a data value, is
//! refused with and without a result beside it. And a function that alone reads a result
//! which can fault may be refused: no row says that such a program builds.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The processor time of a native program, for the row whose work could double per level.
/// It needs some milliseconds, and would need minutes.
const SECONDS: u64 = 5;

/// `(chain args)` has the number 5 on each level and one child, down to a leaf with 3.
/// `(pairs args)` has a second child with 2 beside each.
const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)
import Data.Collections.List (foldl)

fn sum (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (sum r) }
fn map (f : Int → Int) (xs : List Int) : List Int =
  match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (f x) (map f r) }
fn sum_of (f : Int → Int) (xs : List Int) : Int =
  match xs { Nil ↦ 0; Cons x r ↦ add_int (f x) (sum_of f r) }
const two : List Int = Cons Int 1 (Cons Int 2 (Nil Int))

data Rose = Node Int (List Rose)
fn chain (args : List Bytes) : Rose =
  match args { Nil ↦ Node 3 (Nil Rose); Cons _ r ↦ Node 5 (Cons Rose (chain r) (Nil Rose)) }
fn pairs (args : List Bytes) : Rose = match args {
  Nil ↦ Node 3 (Nil Rose);
  Cons _ r ↦ Node 5 (Cons Rose (pairs r) (Cons Rose (Node 2 (Nil Rose)) (Nil Rose)))
}
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput args _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (ANSWER))) }
"#;

/// `total`, whose arm for a tree with the number `x` and a first child `k` is `arm`.
fn total(arm: &str) -> String {
    format!(
        "fn total (t : Rose) : Int = match t {{ Node x kids ↦ match kids {{ Nil ↦ x; Cons k more ↦ {arm} }} }}\n"
    )
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Built {
    /// The program that ends with the number `answer`, made from `args`. Its directory is
    /// inside the checkout, so it finds the catalog.
    #[track_caller]
    fn new(declarations: &str, answer: &str) -> Self {
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        let profile = directory.path().join("profile.json");
        let main = MAIN.replace("ANSWER", answer);
        std::fs::write(&source, format!("{HEAD}{declarations}{main}")).unwrap();
        std::fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([&source, &directory.path().join("native"), &profile])
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        Self { directory, source }
    }

    /// What `ken run` and the native program do with `count` arguments.
    fn lanes(&self, count: usize) -> [Output; 2] {
        let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreted.arg("run").arg(&self.source).arg("--");
        let mut native = Command::new(self.directory.path().join("native/ken-starter"));
        let limit = libc::rlimit {
            rlim_cur: SECONDS,
            rlim_max: SECONDS,
        };
        // SAFETY: `setrlimit` may be called between fork and exec.
        unsafe {
            native.pre_exec(move || match libc::setrlimit(libc::RLIMIT_CPU, &limit) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        [interpreted, native].map(|mut lane| lane.args(vec!["x"; count]).output().unwrap())
    }

    /// Both lanes end with the code given for 0, 1, … arguments, and say nothing.
    #[track_caller]
    fn exits(&self, codes: &[i32]) {
        for (count, code) in codes.iter().enumerate() {
            for ended in self.lanes(count) {
                assert_eq!(ended.status.code(), Some(*code), "{count}: {ended:?}");
                // A trap also ends with 1, and says so.
                assert!(ended.stderr.is_empty(), "{count}: {ended:?}");
            }
        }
    }

    /// Both lanes stop, the interpreter for a division by zero. Native code says "malformed
    /// borrowed process input" for that and for other faults, until
    /// RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC lands. So each row also has a twin that differs
    /// only in the divisor, and which answers.
    #[track_caller]
    fn faults(&self, count: usize) {
        let ends = [(101, "zero divisor"), (1, "ken native trap")];
        for (ended, (code, text)) in self.lanes(count).iter().zip(ends) {
            assert_eq!(ended.status.code(), Some(code), "{count}: {ended:?}");
            let said = String::from_utf8_lossy(&ended.stderr);
            assert!(said.contains(text), "{count}: {ended:?}");
        }
    }
}

/// `arm` answers `codes` for a chain of one, two, three and four levels.
#[track_caller]
fn over_a_chain(arm: &str, codes: [i32; 4]) {
    Built::new(&total(arm), "total (chain args)").exits(&codes);
}

mod the_function_uses_the_result {
    use super::*;

    #[test]
    fn where_it_stands() {
        over_a_chain(
            "sum (map (λz. add_int z (recursive result for k)) two)",
            [3, 9, 21, 45],
        );
    }

    #[test]
    fn from_a_let() {
        over_a_chain(
            "let r : Int = recursive result for k in sum (map (λz. add_int z r) two)",
            [3, 9, 21, 45],
        );
    }

    #[test]
    fn as_an_argument_of_another_function() {
        let add_all = "fn add_all (r : Int) : Int = sum (map (λz. add_int z r) two)\n";
        let declarations = format!("{add_all}{}", total("add_all (recursive result for k)"));
        Built::new(&declarations, "total (chain args)").exits(&[3, 9, 21, 45]);
    }

    /// The call is matched on at once.
    #[test]
    fn and_the_answer_is_matched_on() {
        over_a_chain(
            "match map (λz. add_int z (recursive result for k)) two { Nil ↦ 0; Cons a _ ↦ a }",
            [3, 4, 5, 6],
        );
    }

    /// `foldl` answers a value of its own type parameter.
    #[test]
    fn in_the_fold_of_the_catalog() {
        over_a_chain(
            "foldl Int Int (λa. λz. add_int a (add_int z (recursive result for k))) 0 two",
            [3, 9, 21, 45],
        );
    }

    #[test]
    fn inside_another_function() {
        over_a_chain(
            "mod_int (sum (map (λz. sum_of (λy. add_int (mul_int y z) (recursive result for k)) two) two)) 100",
            [3, 21, 93, 81],
        );
    }

    /// Each child's result in a function of its own.
    #[test]
    fn of_two_children() {
        let arm = "match more { Nil ↦ 0; Cons j _ ↦
            add_int (sum (map (λz. add_int z (recursive result for k)) two))
              (sum (map (λz. mul_int z (recursive result for j)) two)) }";
        Built::new(&total(arm), "total (pairs args)").exits(&[3, 15, 39, 87]);
    }

    #[test]
    fn of_a_child_in_an_option() {
        let declarations = "data Line = Has Int (Option Line)
fn line (args : List Bytes) : Line =
  match args { Nil ↦ Has 3 (None Line); Cons _ r ↦ Has 5 (Some Line (line r)) }
fn total (t : Line) : Int = match t { Has x kid ↦ match kid {
  None ↦ x; Some k ↦ sum (map (λz. add_int z (recursive result for k)) two) } }\n";
        Built::new(declarations, "total (line args)").exits(&[3, 9, 21, 45]);
    }
}

mod the_result_stands_beside_the_call {
    use super::*;

    #[test]
    fn of_a_function_that_reads_nothing_else() {
        over_a_chain(
            "add_int (recursive result for k) (sum (map (λz. add_int z 1) two))",
            [3, 8, 13, 18],
        );
    }

    #[test]
    fn of_a_function_that_reads_a_field() {
        over_a_chain(
            "add_int (sum (map (λz. add_int z x) two)) (recursive result for k)",
            [3, 16, 29, 42],
        );
    }

    #[test]
    fn of_a_function_with_a_function_inside() {
        over_a_chain(
            "add_int (recursive result for k) (sum_of (λz. sum_of (λy. add_int (mul_int y z) x) two) two)",
            [3, 32, 61, 90],
        );
    }

    /// The function has binders of its own between its parameter and the field.
    #[test]
    fn of_a_function_with_a_let_and_a_match() {
        over_a_chain(
            "add_int (recursive result for k) (sum (map (λz. let d : Int = mul_int z 2 in match two { Nil ↦ 0; Cons h _ ↦ add_int (add_int d h) x }) two))",
            [3, 21, 39, 57],
        );
    }
}

/// `replaced` gives another function to its own recursive call. The empty list calls the
/// function of the arm, and `two` the one that stands in `replaced`.
#[test]
fn a_function_that_the_recursive_call_replaces() {
    let replaced = "fn replaced (f : Int → Int) (xs : List Int) : Int =
  match xs { Nil ↦ f 0; Cons x r ↦ replaced (λz. add_int z x) r }\n";
    let arm = "add_int (replaced (λz. add_int z (recursive result for k)) (Nil Int))
      (replaced (λz. add_int z (recursive result for k)) two)";
    let declarations = format!("{replaced}{}", total(arm));
    Built::new(&declarations, "total (chain args)").exits(&[3, 5, 7, 9]);
}

mod a_division_by_zero {
    use super::*;

    /// The arm needs the result of the leaf, whatever the function does. The leaf holds 3.
    #[test]
    fn in_the_leaf() {
        let arm = "add_int (recursive result for k) (sum (map (λz. add_int z x) two))";
        let less = |by: &str| {
            let leaf = format!("Nil ↦ div_int 9 (sub_int x {by});");
            Built::new(&total(arm).replace("Nil ↦ x;", &leaf), "total (chain args)")
        };
        let built = less("3");
        built.faults(0);
        built.faults(2);
        less("2").exits(&[9, 22, 35, 48]);
    }

    /// The function divides by zero for the second number. Without an argument nothing
    /// calls it.
    #[test]
    fn in_the_function() {
        let from = |number: &str| {
            let function = format!("(λz. div_int 6 (sub_int {number} z))");
            let arm = format!("add_int (recursive result for k) (sum (map {function} two))");
            Built::new(&total(&arm), "total (chain args)")
        };
        let built = from("2");
        built.exits(&[3]);
        built.faults(1);
        from("3").exits(&[3, 12, 21, 30]);
    }
}

/// Thirty levels, and three numbers on each. Computed again for each number, the result of
/// the leaf would be needed 3³⁰ times. The function reads its second argument on one path
/// only, which no call here takes.
#[test]
fn a_result_in_a_function_is_computed_once_per_level() {
    let arm = "let g : Int → Int → Int = λy. λr. match leq_int y 100 {
          True ↦ mod_int (add_int (mul_int y 3) (add_int (mul_int x 5) (add_int (mul_int y 7) (add_int (mul_int y y) (add_int (mul_int x y) (add_int (mul_int y x) (add_int (mul_int x x) (mul_int y x)))))))) 1009;
          False ↦ mod_int (add_int y r) 1000 } in
        mod_int (sum (map (λz. g z (recursive result for k)) (Cons Int 3 two))) 100";
    let declarations = format!(
        "fn plus (a : Nat) (b : Nat) : Nat = match a {{ Zero ↦ b; Suc l ↦ Suc (plus l b) }}
const five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))
const thirty : Nat = plus five (plus five (plus five (plus five (plus five five))))
fn deep (left : Nat) (t : Rose) : Rose =
  match left {{ Zero ↦ t; Suc l ↦ deep l (Node 1 (Cons Rose t (Nil Rose))) }}\n{}",
        total(arm)
    );
    Built::new(&declarations, "total (deep thirty (chain args))").exits(&[10]);
}
