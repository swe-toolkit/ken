//! RT-NATIVE-A-LET-COPIES-WHAT-FOLLOWS-IT: in a fold over a container, a match that gives the
//! value of a `let` joins before the body of the `let`, so the body is compiled once.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §2; Architect evt_5fnc5k2c29jzx.
//!
//! **Promise classes.** That both lanes end alike, and that a program does not double with each
//! such `let`, are durable invariants. The statuses are normative compatibility vectors.
//!
//! **MEASURED:** how both lanes end for a small and a large number in the tests, and the size of
//! the object with one and with four such `let`s. **CLAIMED:** what follows a `let` stands once
//! in the program, whatever its match answers, and the order of faults stays. **THE GAP:** a
//! match that answers a function is not joined; no program here has one left in a `let`, since
//! a choice between functions is kept as data before. A unit row of the planner pins that.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use std::process::{Command, Stdio};

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

data Two a = Nn | MkTwo a a
data R = E Int | N Int Int (Two R)
data Held = Keep (Int → Int)
fn total (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (total r) }
fn size (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (size m) }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
fn grow (v : Int) (l : Nat) : R = match l { Zero ↦ E 3;
  Suc m ↦ let t : R = grow v m in N v 4 (MkTwo R t t) }
";

/// The number in each node is 5 without an operand and 2,000 with one.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput words _ _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw
    (add_int 10 (mod_int (fold (grow (match words { Nil ↦ 5; Cons _ _ ↦ 2000 }) (Suc (Suc Zero)))) 100)))) }
";

/// What a program ends with if it divides by zero.
const FAULT: i32 = -1;

/// The size of the object of the fold with this `arm` for a node with two children. Both lanes
/// end with `ends` for the small and the large number.
#[track_caller]
fn folds(arm: &str, ends: [i32; 2]) -> u64 {
    let folder = Folder::with_catalog(&[]);
    let source = format!(
        "{HEAD}
fn fold (t : R) : Int = match t {{ E v ↦ v; N x y c ↦ match c {{ Nn ↦ 0;
  MkTwo a b ↦ {arm} }} }}{MAIN}"
    );
    folder.write("main.ken", &source);
    let mut build = folder.ken();
    build.args(["main.ken", "out"].map(|name| folder.path(name)));
    build.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
    let built = build.output().unwrap();
    let error = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{}: {error}{arm}", built.status);
    for (operands, end) in [&[][..], &["large"]].into_iter().zip(ends) {
        let mut source = Command::new(env!("CARGO_BIN_EXE_ken"));
        source.arg("run").arg(folder.path("main.ken")).arg("--");
        let source = source.args(operands).stdin(Stdio::null()).output();
        for (lane, run, fault) in [
            ("ken run", source.unwrap(), 101),
            ("native", folder.run(operands), 1),
        ] {
            let expected = if end == FAULT { fault } else { end };
            let error = String::from_utf8_lossy(&run.stderr);
            let status = run.status.code();
            assert_eq!(status, Some(expected), "{lane}, {operands:?}: {error}{arm}");
        }
    }
    std::fs::metadata(object_of(&folder)).unwrap().len()
}

/// `count` `let`s one after the other, each with the match that `value` writes, and then a use
/// of each.
fn lets(count: usize, value: &dyn Fn(usize) -> String, last: &str) -> String {
    let uses = (0..count).fold(last.to_string(), |sum, at| {
        format!("(add_int {sum} (mul_int w{at} w{at}))")
    });
    let lets = (0..count).map(|at| format!("let w{at} : Int = {} in ", value(at)));
    format!("{}mod_int {uses} 1000", lets.collect::<String>())
}

/// Rows 1. The ends are numbers and recursive results, and the test has a match in it or not.
/// With the rest of the arm at each end, the third kind would have ten times the size.
#[test]
fn what_follows_a_let_stands_once() {
    let child = |at: usize| ["a", "b"][at % 2];
    let first = |at: usize| format!("leq_int x {}", at * 100 + 50);
    let nested = |at: usize| {
        let first = first(at);
        format!("(match {first} {{ True ↦ leq_int y {at}; False ↦ False }})")
    };
    let result = |test: String, at: usize| {
        let child = child(at);
        format!("match {test} {{ True ↦ 0; False ↦ recursive result for {child} }}")
    };
    let number = |test: String, at: usize| {
        let by = at + 2;
        format!("match {test} {{ True ↦ 0; False ↦ mul_int x {by} }}")
    };
    let rest = "(recursive result for a)";
    for (kind, value, last, ends) in [
        (
            "a result",
            &(|at| result(first(at), at)) as &dyn Fn(usize) -> String,
            "x",
            [[15, 91], [15, 94]],
        ),
        (
            "a match in the test",
            &|at| number(nested(at), at),
            rest,
            [[13, 13], [13, 13]],
        ),
        (
            "both",
            &|at| result(nested(at), at),
            "x",
            [[11, 91], [39, 94]],
        ),
    ] {
        let [one, four] = [(1, ends[0]), (4, ends[1])]
            .map(|(count, ends)| folds(&lets(count, value, last), ends));
        assert!(four < 2 * one, "{kind}: {one}, then {four}");
    }
}

/// `small` if the number in the node is small, else `large`.
fn by_size(small: &str, large: &str) -> String {
    format!("match leq_int x 50 {{ True ↦ {small}; False ↦ {large} }}")
}

/// Row 2. A fault in an arm is met only if the arm is taken, and before a fault that follows.
#[test]
fn a_fault_in_the_value_of_a_let_stays_in_its_arm() {
    let first = by_size("7", "div_int y (sub_int x 2000)");
    let second = by_size("div_int 9 y", "3");
    let used = "add_int (mul_int u w) (mod_int (recursive result for a) 5)";
    folds(
        &format!("let u : Int = {first} in let w : Int = {second} in {used}"),
        [26, FAULT],
    );
    let first = by_size("div_int y (sub_int x 5)", "7");
    folds(
        &format!("let u : Int = {first} in let w : Int = div_int 8 (sub_int x 2000) in {used}"),
        [FAULT, FAULT],
    );
}

/// Row 3. What holds a function, and an exit code.
#[test]
fn what_no_word_carries_builds_as_before() {
    let rest = "(mod_int (recursive result for a) 5)";
    let function = by_size("λz. add_int z y", "λz. mul_int z x");
    folds(
        &format!("let g : Int → Int = {function} in add_int (g y) (add_int (g 3) {rest})"),
        [28, 13],
    );
    let held = by_size("Keep (λz. add_int z y)", "Keep (λz. mul_int z 2)");
    folds(
        &format!(
            "let u : Held = {held} in match u {{ Keep g ↦ g (mod_int (recursive result for a) 7) }}"
        ),
        [14, 22],
    );
    let code = by_size("ExitCode.Success", "ExitCode.Failure 3");
    folds(
        &format!(
            "let u : ExitCode = {code} in add_int (match u {{ ExitCode.Success ↦ 4;
  ExitCode.Failure k ↦ uint8_to_int k }}) {rest}"
        ),
        [16, 14],
    );
}

/// Row 4. Data, which a later match or fold takes apart.
#[test]
fn a_match_that_answers_data_joins_too() {
    let rest = "(mod_int (recursive result for a) 5)";
    let child = "(recursive result for b)";
    let first = by_size("Cons Int y (Cons Int 2 (Nil Int))", "Nil Int");
    let second = by_size("Nil Int", &format!("Cons Int {child} (Nil Int)"));
    folds(
        &format!(
            "let u : List Int = {first} in let w : List Int = {second} in
  add_int (add_int (total u) (total w)) (add_int (match u {{ Nil ↦ 1; Cons h _ ↦ h }}) {rest})"
        ),
        [23, 20],
    );
    let first = by_size("(y, 2)", &format!("(x, {child})"));
    let second = by_size("(u.2, 1)", "(3, u.1)");
    folds(
        &format!(
            "let u : (i : Int) × Int = {first} in let w : (i : Int) × Int = {second} in
  mod_int (add_int (add_int u.1 w.2) (add_int w.1 (recursive result for a))) 1000"
        ),
        [27, 19],
    );
    let first = by_size("Suc (Suc Zero)", "Zero");
    let second = by_size("Zero", "plus (Suc (Suc (Suc Zero))) u");
    folds(
        &format!(
            "let u : Nat = {first} in let w : Nat = {second} in
  add_int (size u) (add_int (size w) {rest})"
        ),
        [12, 14],
    );
    let first = by_size("None Int", &format!("Some Int {child}"));
    let second = by_size("Some Int y", "None Int");
    folds(
        &format!(
            "let u : Option Int = {first} in let w : Option Int = {second} in
  add_int (match u {{ None ↦ 1; Some k ↦ mod_int k 9 }})
    (add_int (match w {{ None ↦ 2; Some k ↦ k }}) {rest})"
        ),
        [18, 23],
    );
}
