//! LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER: a value that is a function in one
//! arm and data in another can be chosen while a native program runs.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §2 and §3.3; Architect evt_1n296pagq46fz and
//! evt_45se5ns62pqt3.
//!
//! **Promise classes.** That both lanes end and write alike, and that a program does not
//! double with each match on a choice, are durable invariants. The statuses are normative
//! compatibility vectors. The refusals are transition sentinels: one retires when native code
//! can store which function a value holds, and that of an indexed family when a match on one
//! needs no equation about its index.
//!
//! **MEASURED:** how both lanes end for 0 to 4 operands and what they write, and the size of an
//! object. **CLAIMED:** the match on such a value computes what the source computes, in its
//! order and once, and no arm of it that is large is written twice. **THE GAP:** the function in
//! an arm is known from the text. One that is handed to a recursive function, or that stands in
//! a list made by one, is refused, as is a value that a recursive function answers. So is a
//! program with a large arm for two ends of a choice that no decision can hold; an arm that
//! writes its `host_bind` out, where it could call a procedure, counts as large.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use std::process::{Command, Output, Stdio};

const HEAD: &str = "program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)

data E4 = Fn (Int → Int) | Num Int
fn runs (h : E4) (x : Int) : Int = match h { Fn g ↦ g x; Num b ↦ add_int b x }
fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (count r) }
fn sum (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x r ↦ add_int x (sum r) }
fn map (f : Int → Int) (xs : List Int) : List Int =
  match xs { Nil ↦ Nil Int; Cons x r ↦ Cons Int (f x) (map f r) }
const three : List Int = Cons Int 1 (Cons Int 2 (Cons Int 3 (Nil Int)))
proc say (t : Bytes) : HostIO FullAccess Unit visits [FS, Console] =
  host_bind FullAccess (Result IOError Unit) Unit
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout t)) (λ_. host_pure FullAccess Unit MkUnit)
fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))
";

const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦ go (count words) }
";

/// What a program ends with if it divides by zero.
const FAULT: i32 = -1;

/// Both lanes end with `statuses` for 0 to 4 operands.
type Ends = [i32; 5];

struct Program(Folder);

impl Program {
    #[track_caller]
    fn of(functions: &str) -> Self {
        let (program, built) = Self::tried(functions);
        let error = String::from_utf8_lossy(&built.stderr);
        assert!(
            built.status.success(),
            "{}: {error}{functions}",
            built.status
        );
        program
    }

    fn tried(functions: &str) -> (Self, Output) {
        let folder = Folder::with_catalog(&[]);
        folder.write("main.ken", &format!("{HEAD}{functions}{MAIN}"));
        let mut build = folder.ken();
        build.args(["main.ken", "out"].map(|name| folder.path(name)));
        build.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
        let built = build.output().unwrap();
        (Self(folder), built)
    }

    #[track_caller]
    fn writes(&self, ends: [(i32, &str); 5]) {
        for (count, (status, text)) in ends.into_iter().enumerate() {
            let operands = vec!["w"; count];
            let mut source = Command::new(env!("CARGO_BIN_EXE_ken"));
            source.arg("run").arg(self.0.path("main.ken")).arg("--");
            let source = source.args(&operands).stdin(Stdio::null()).output();
            for (lane, run, fault, says) in [
                ("ken run", source.unwrap(), 101, "zero divisor"),
                ("native", self.0.run(&operands), 1, "division by zero"),
            ] {
                let error = String::from_utf8_lossy(&run.stderr);
                let output = String::from_utf8_lossy(&run.stdout);
                assert_eq!(output, text, "{lane}, {count} operands: {error}");
                let faults = status == FAULT;
                let expected = if faults { fault } else { status };
                assert_eq!(
                    run.status.code(),
                    Some(expected),
                    "{lane}, {count} operands: {error}"
                );
                assert_eq!(error.contains(says), faults, "{lane}: {error}");
            }
        }
    }

    fn size(&self) -> u64 {
        std::fs::metadata(object_of(&self.0)).unwrap().len()
    }
}

/// `n` is the number of operands in `answer`.
fn answering(functions: &str, answer: &str) -> String {
    format!(
        "{functions}
fn answer (n : Int) : Int = {answer}
proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] = leave (answer n)"
    )
}

#[track_caller]
fn ends(functions: &str, answer: &str, statuses: Ends) {
    Program::of(&answering(functions, answer)).writes(statuses.map(|status| (status, "")));
}

#[track_caller]
fn refused(functions: &str, answer: &str, reason: &str) {
    let (_, built) = Program::tried(&answering(functions, answer));
    let error = String::from_utf8(built.stderr).unwrap();
    assert!(!built.status.success());
    assert!(error.contains("error[N0001]"), "{error}");
    assert!(error.contains(reason), "{error}");
}

/// AC-1. The number beside the function is known when the program runs.
#[test]
fn a_function_or_a_number_is_chosen() {
    let chosen = "match leq_int n 2 { True ↦ Fn (λx. add_int x n); False ↦ Num n }";
    ends(
        "",
        &format!("match ({chosen}) {{ Fn g ↦ g (add_int n 1); Num b ↦ mul_int b n }}"),
        [1, 3, 5, 9, 16],
    );
    ends(
        "",
        &format!("let h : E4 = {chosen} in sum (map (λx. runs h x) three)"),
        [6, 9, 12, 15, 18],
    );
    ends(
        "",
        "let h : E4 = match leq_int n 2 { True ↦ Fn (λx. mul_int x n); False ↦ Num (mul_int n n) } in
         add_int 1 (sum (map (λx. runs h x) three))",
        [1, 7, 13, 34, 55],
    );
    ends(
        "",
        "let h : Result (Int → Int) Int = match leq_int n 2 {
           True ↦ Err (Int → Int) Int (λx. add_int x n); False ↦ Ok (Int → Int) Int n } in
         sum (map (λx. match h { Err g ↦ g x; Ok b ↦ mul_int b x }) three)",
        [6, 9, 12, 18, 24],
    );
}

/// AC-1b and AC-1c: what `uniq` and `tsort` do.
#[test]
fn a_value_of_three_constructors_and_a_function_beside_a_list() {
    ends(
        "data Kind = Operand Bool | End | Options (Int → Int)
fn kind (x : Int) (n : Int) : Kind = match eq_int x n {
  True ↦ Options (λseen. mul_int seen (add_int x 1));
  False ↦ match eq_int x 3 { True ↦ End; False ↦ Operand (leq_int n 3) } }
fn walk (seen : Int) (n : Int) (xs : List Int) : Int = match xs { Nil ↦ seen;
  Cons x rest ↦ match kind x n {
    Operand b ↦ match b { True ↦ walk (add_int seen 1) n rest; False ↦ seen };
    End ↦ add_int seen 50; Options f ↦ walk (f seen) n rest } }",
        "walk 2 n three",
        [54, 55, 59, 16, 2],
    );
    let table = "data Kept = MkKept (Int → List Int) (List Int)
data Flat = Empty | Full (Int → List Int) (List Int)
fn upto (k : Nat) : List Int = match k { Zero ↦ Nil Int; Suc m ↦ Cons Int 3 (upto m) }
fn to (n : Int) : List Int = upto (match leq_int n 0 { True ↦ Zero;
  False ↦ match leq_int n 2 { True ↦ Suc Zero; False ↦ Suc (Suc Zero) } })
fn at (table : List (List Int)) (i : Int) : List Int = match table { Nil ↦ Nil Int;
  Cons x r ↦ match eq_int i 0 { True ↦ x; False ↦ at r (sub_int i 1) } }";
    let kept = "Cons _ _ ↦ let kept = at (Cons (List Int) xs (Nil (List Int))) in";
    ends(
        &format!(
            "{table}
fn make (xs : List Int) : Option Kept = match xs {{ Nil ↦ None Kept;
  {kept} Some Kept (MkKept kept xs) }}"
        ),
        "match make (to n) { None ↦ 7; Some k ↦ match k {
           MkKept f ys ↦ add_int (sum (f 0)) (mul_int 2 (sum ys)) } }",
        [7, 9, 9, 18, 18],
    );
    ends(
        &format!(
            "{table}
fn make (xs : List Int) : Flat = match xs {{ Nil ↦ Empty; {kept} Full kept xs }}"
        ),
        "match make (to n) { Empty ↦ 7; Full f ys ↦ add_int (sum (f 0)) (mul_int 2 (sum ys)) }",
        [7, 9, 9, 18, 18],
    );
}

/// AC-2. A fault in what decides the choice, in a field, in an arm of the match and in the
/// function comes where the source has it, and one in the arm that is not chosen never does.
#[test]
fn a_fault_stays_where_it_is() {
    // 1 operand: a field that nobody reads. 2: the arm of the match. 4: what decides. With none
    // the field of the other arm would divide by zero.
    ends(
        "data Two = F2 (Int → Int) Int | N2 Int Int",
        "match (match leq_int (div_int 9 (sub_int n 4)) (sub_int 0 4) {
           True ↦ N2 (div_int 8 n) 2; False ↦ F2 (λx. add_int x 3) (div_int 6 (sub_int n 1)) }) {
           F2 g _ ↦ g 4; N2 b _ ↦ div_int b (sub_int n 2) }",
        [7, FAULT, FAULT, 2, FAULT],
    );
    // The match answers a function, which is made once and called twice.
    ends(
        "fn pick (h : E4) : Int → Int = match h { Fn g ↦ g; Num b ↦ λx. add_int b x }",
        "let f = pick (match leq_int n 1 { True ↦ Fn (λx. add_int x n); False ↦ Num (div_int 6 (sub_int 3 n)) }) in
         let q = div_int 5 (sub_int 4 n) in add_int (f 1) (add_int q (f 3))",
        [5, 7, 18, FAULT, FAULT],
    );
}

/// The second choice uses the function of the first.
#[test]
fn one_choice_uses_the_function_of_another() {
    ends(
        "",
        "let h : E4 = match leq_int n 2 { True ↦ Fn (λx. add_int x n); False ↦ Num n } in
         let k : E4 = match h { Fn g ↦ match eq_int n 1 { True ↦ Num (g 7); False ↦ Fn (λx. mul_int (g x) 2) };
           Num b ↦ Fn (λx. sub_int x b) } in add_int (runs k 9) (runs k 10)",
        [38, 35, 46, 13, 11],
    );
}

/// What a function or an arm performs is performed where the match is reached.
#[test]
fn a_function_that_performs() {
    Program::of(
        "data Act = Do (Int → HostIO FullAccess Int) | Say Int
proc twice (x : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Unit Int (say b\"t\") (λ_. host_bind FullAccess Unit Int (say b\"t\") (λ_. host_pure FullAccess Int (add_int x x)))
proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  let h : Act = match leq_int n 1 { True ↦ Do (λx. twice (add_int x n)); False ↦ Say (div_int 12 (mul_int (sub_int n 3) (sub_int n 3))) } in
  host_bind FullAccess Unit ExitCode (say b\"a\") (λ_. match h {
    Do f ↦ host_bind FullAccess Int ExitCode (f 5) (λk. leave k);
    Say b ↦ host_bind FullAccess Unit ExitCode (say b\"s\") (λ_. leave b) })",
    )
    .writes([(10, "att"), (12, "att"), (12, "as"), (FAULT, ""), (12, "as")]);
}

/// The choice is a field of a record, and two of its three ends make the function. Then a
/// constructor with a proof about an earlier field, and a match whose arms call the recursion.
#[test]
fn where_the_choice_stands() {
    ends(
        "data R = MkR E4 Int
fn mk (n : Int) : R = match leq_int n 1 { True ↦ MkR (Fn (λx. add_int x n)) n;
  False ↦ match leq_int n 3 { True ↦ MkR (Num (add_int n 7)) 1; False ↦ MkR (Fn (λx. mul_int x n)) 2 } }",
        "match mk n { MkR h k ↦ add_int 1 (add_int (runs h k) (runs h n)) }",
        [1, 5, 22, 25, 25],
    );
    ends(
        "data P : Type where { Pf : (n : Int) → Equal Int n n → (Int → Int) → P; Q : Int → P; Z : P }
fn mk (n : Int) : P = match leq_int n 1 { True ↦ Pf n Refl (λx. add_int x n);
  False ↦ match leq_int n 3 { True ↦ Q (mul_int n 2); False ↦ Z } }",
        "match mk n { Pf m _ g ↦ add_int 1 (g m); Q b ↦ b; Z ↦ 9 }",
        [1, 3, 4, 6, 9],
    );
    ends(
        "fn walk (xs : List Int) (n : Int) : Int = match xs { Nil ↦ n;
  Cons x r ↦ match (match leq_int x 2 { True ↦ Fn (λy. add_int y x);
    False ↦ match eq_int x 3 { True ↦ Num x; False ↦ Fn (λy. mul_int y x) } }) {
      Fn g ↦ walk r (g n); Num b ↦ add_int b (walk r n) } }",
        "walk (Cons Int n (Cons Int 3 (Cons Int 4 (Cons Int 1 (Nil Int))))) n",
        [4, 12, 20, 19, 68],
    );
}

/// Each arm makes the same constructor, so the choice is kept first although the record is
/// taken apart only once, in front of the loops.
#[test]
fn a_record_of_two_functions_is_taken_apart_in_front_of_a_loop() {
    ends(
        "data Two = MkTwo (Int → Int) (Int → Int) Int",
        "match (match leq_int n 2 { True ↦ MkTwo (λx. add_int x n) (λx. x) n;
           False ↦ MkTwo (λx. mul_int x n) (λx. sub_int x 1) 2 }) {
           MkTwo g h k ↦ add_int k (add_int (sum (map g three)) (sum (map h three))) }",
        [12, 16, 20, 23, 29],
    );
}

/// Two ends make `None`, and no decision can hold the third: the type of one field names the
/// function before it, as the order in `tsort` is one of the graph that the function gives.
const CERTIFIED: &str = "
data Tagged (f : Int → Int) : Type where { MkTagged : Int → Tagged f }
data Cert : Type where { MkCert : (f : Int → Int) → List Int → Tagged f → Cert }
fn numbers (n : Int) : List Int = match leq_int n 0 { True ↦ Nil Int; False ↦ match eq_int n 1 {
  True ↦ Cons Int 1 (Nil Int); False ↦ match eq_int n 2 {
  True ↦ Cons Int 2 (Cons Int 1 (Nil Int)); False ↦ Cons Int n three } } }
fn at (xs : List Int) (i : Int) : Int = match xs { Nil ↦ 0;
  Cons x r ↦ match leq_int i 0 { True ↦ x; False ↦ at r (sub_int i 1) } }
fn last (xs : List Int) : Option (List Int) = match xs { Nil ↦ None (List Int);
  Cons x r ↦ match r { Nil ↦ Some (List Int) (Cons Int x (Nil Int)); Cons _ _ ↦ last r } }
fn check (f : Int → Int) (xs : List Int) : Option (Tagged f) = match xs {
  Nil ↦ Some (Tagged f) (MkTagged f (f 1));
  Cons x r ↦ match leq_int 3 x { True ↦ None (Tagged f); False ↦ check f r } }
fn worth (f : Int → Int) (t : Tagged f) : Int = match t { MkTagged n ↦ add_int n (f 0) }
fn make (xs : List Int) : Option Cert = match last xs { None ↦ None Cert;
  Some c ↦ let f = at c in match check f xs { None ↦ None Cert; Some t ↦ Some Cert (MkCert f c t) } }
fn again (n : Int) (xs : List Int) (o : Option Cert) : Option Cert = match o { None ↦ None Cert;
  Some k ↦ match k { MkCert f ys _ ↦ let g : Int → Int = λx. add_int (f x) n in
    match check g xs { None ↦ None Cert; Some t ↦ Some Cert (MkCert g ys t) } } }";

/// AC-1c. The small arm for `None` is written twice, and a fault in it stays there. An arm that
/// performs is small if it calls a procedure; one that writes its `host_bind` out is not.
#[test]
fn a_choice_that_no_decision_can_hold() {
    ends(
        CERTIFIED,
        "let xs = numbers n in match make xs { None ↦ div_int 60 (sum xs); Some k ↦ match k {
           MkCert f ys t ↦ add_int (div_int 9 (sub_int 3 (sum xs))) (add_int (worth f t) (sum ys)) } }",
        [FAULT, 6, FAULT, 6, 6],
    );
    Program::of(&format!(
        "{CERTIFIED}
proc told (t : Bytes) (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Unit ExitCode (say t) (λ_. leave n)
proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  let xs = numbers n in match make xs {{
    None ↦ told b\"none\" (add_int 7 (sum xs));
    Some k ↦ match k {{
      MkCert f ys t ↦ told b\"some\" (add_int (sum xs) (add_int (worth f t) (sum ys))) }} }}"
    ))
    .writes([
        (7, "none"),
        (3, "some"),
        (5, "some"),
        (16, "none"),
        (17, "none"),
    ]);
}

/// A sum of more than 200 nodes.
fn large() -> String {
    (1..90).fold("1".to_string(), |sum, k| {
        format!("(add_int (mul_int n {k}) {sum})")
    })
}

/// A limit of the compiler, not of the language: an arm of 200 nodes or more is written once.
#[test]
fn a_large_arm_is_not_written_twice() {
    let large = large();
    refused(
        CERTIFIED,
        &format!(
            "match make (numbers n) {{ None ↦ {large}; Some k ↦ match k {{
               MkCert f ys t ↦ add_int (worth f t) (sum ys) }} }}"
        ),
        "a closure cannot cross the boundary",
    );
}

/// `depth` functions in a row that take such a choice and answer one.
fn certified_again(depth: usize) -> String {
    let made = (1..depth).fold("(make xs)".to_string(), |made, k| {
        format!("(again {k} xs {made})")
    });
    answering(
        CERTIFIED,
        &format!(
            "let xs = numbers n in match {made} {{ None ↦ 7; Some k ↦ match k {{
               MkCert f ys t ↦ add_int (worth f t) (sum ys) }} }}"
        ),
    )
}

/// `depth` such choices, one after the other, with an arm that calls a small procedure.
fn certified_and_told(depth: usize) -> String {
    let rest = (0..depth)
        .rev()
        .fold("leave (add_int n 1)".to_string(), |rest, k| {
            format!(
                "host_bind FullAccess Int ExitCode (match make (numbers (add_int n {k})) {{
    None ↦ tell {k}; Some o ↦ match o {{ MkCert f ys t ↦ tell (add_int (worth f t) (sum ys)) }} }})
  (λa{k}. {rest})"
            )
        });
    format!(
        "{CERTIFIED}
proc tell (k : Int) : HostIO FullAccess Int visits [FS, Console] =
  host_bind FullAccess Unit Int (say (match leq_int k 1 {{ True ↦ b\"-\"; False ↦ b\"+\" }}))
    (λ_. host_pure FullAccess Int k)
proc go (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  {rest}"
    )
}

/// `depth` choices, each in an arm of the match on the one before, and the rest of the program
/// with it. Three of the four ends of a choice make the same constructor.
fn nested(depth: usize) -> String {
    let rest = (0..depth).rev().fold(format!("v{depth}"), |rest, k| {
        let next = k + 1;
        format!(
            "let h{k} : E4 = match leq_int v{k} 2 {{ True ↦ Fn (λx. add_int x v{k});
  False ↦ match leq_int v{k} 4 {{ True ↦ Fn (λx. sub_int x {k});
  False ↦ match leq_int v{k} 9 {{ True ↦ Num v{k}; False ↦ Fn (λx. mul_int x 2) }} }} }} in
match h{k} {{ Fn g{k} ↦ let v{next} = add_int (g{k} {next}) (sum (map g{k} three)) in {rest};
  Num b{k} ↦ add_int b{k} {k} }}"
        )
    });
    answering("", &format!("let v0 = add_int n 1 in {rest}"))
}

/// Takes a choice and answers one. Each constructor is made twice.
const STEP: &str = "fn step (n : Int) (h : E4) : E4 = match h {
  Fn g ↦ match leq_int n 2 { True ↦ Fn (λx. add_int (g x) n); False ↦ Num (g n) };
  Num b ↦ match leq_int b 5 { True ↦ Fn (λx. add_int x b); False ↦ Num (add_int b n) } }";

/// `depth` functions in a row that take a choice and answer one.
fn in_a_row(depth: usize) -> String {
    let steps = (0..depth).fold("(Num n)".to_string(), |last, k| {
        format!("(step (add_int n {k}) {last})")
    });
    answering(STEP, &format!("runs {steps} n"))
}

/// The values that `step` takes out of a choice stand in a decision, so no arm is written twice
/// and a large one is no reason to refuse.
#[test]
fn a_large_arm_after_functions_in_a_row() {
    let large = large();
    ends(
        &format!(
            "{STEP}
fn last (h : E4) (n : Int) : Int = match h {{ Fn g ↦ g n; Num b ↦ add_int b {large} }}"
        ),
        "mod_int (last (step (add_int n 2) (step (add_int n 1) (step n (Num n)))) n) 98",
        [3, 92, 7, 72, 62],
    );
}

/// `second` may add twice what `first` did: that is less than doubling, and room for the
/// functions in a row, which grow with the square of their number, as the function that one
/// makes holds all before it.
#[track_caller]
fn does_not_double(
    kind: &dyn Fn(usize) -> String,
    at_two: [(i32, &str); 5],
    at_six: [(i32, &str); 5],
) {
    let [two, four, six] = [2, 4, 6].map(|depth| Program::of(&kind(depth)));
    two.writes(at_two);
    six.writes(at_six);
    let (first, second) = (four.size() - two.size(), six.size() - four.size());
    assert!(second <= 2 * first, "{first}, then {second}");
}

/// With an arm written for each end, both kinds would be at least twice as large with each
/// further match.
#[test]
fn a_program_does_not_double_with_each_match() {
    let silent = |statuses: Ends| statuses.map(|status| (status, ""));
    does_not_double(
        &nested,
        silent([16, 16, 8, 8, 5]),
        silent([24, 24, 8, 8, 5]),
    );
    does_not_double(
        &in_a_row,
        silent([1, 4, 7, 10, 13]),
        silent([15, 22, 25, 36, 43]),
    );
}

/// Here an arm is written for two ends, and is small.
#[test]
fn a_program_does_not_double_with_each_small_arm() {
    let silent = |statuses: Ends| statuses.map(|status| (status, ""));
    does_not_double(
        &certified_again,
        silent([7, 4, 4, 7, 7]),
        silent([7, 32, 32, 7, 7]),
    );
    does_not_double(
        &certified_and_told,
        [(1, "-+"), (2, "++"), (3, "+-"), (4, "--"), (5, "--")],
        [
            (1, "-+++++"),
            (2, "++++++"),
            (3, "+-++++"),
            (4, "--++++"),
            (5, "--++++"),
        ],
    );
}

const CHOSEN: &str = "(match leq_int n 2 { True ↦ Fn (λx. add_int x n); False ↦ Num n })";

/// A loop is handed the choice, so native code has to know at each turn which function it is.
/// That is not the work of this file's subject: the program builds as its stored functions are
/// data (`rt_native_functions_in_a_list.rs`).
#[test]
fn a_choice_that_a_loop_is_handed() {
    ends(
        "fn walk (k : Nat) (h : E4) (x : Int) : Int = match k { Zero ↦ x; Suc m ↦ walk m h (runs h x) }",
        &format!("walk (Suc (Suc Zero)) {CHOSEN} n"),
        [1, 3, 6, 9, 12],
    );
}

/// Native code would have to store which function it is, or take a match on an indexed family
/// for one that computes. Under the function of `front` an arm would divide at each call.
#[test]
fn what_stays_refused() {
    refused(
        "fn front (h : E4) (k : Int) : Int → Int = match h { Fn g ↦ g; Num b ↦ let q = div_int 60 (sub_int k 3) in λx. add_int q x }",
        &format!("(front {CHOSEN} n) 4"),
        "a closure cannot cross the boundary",
    );
    refused(
        "data Tag : Bool → Type where { TI : Int → Tag True; TB : Bool → Tag False }
fn tag (n : Int) : Tag True = match leq_int n 4 { True ↦ TI n; False ↦ TI 9 }
data Hold = MkHold (Int → Int)
fn held (h : Hold) (x : Int) : Int = match h { MkHold g ↦ g x }",
        "let h : Hold = match tag n { TI a ↦ MkHold (λx. add_int x a) } in sum (map (λx. held h x) three)",
        "callee is not a closure",
    );
}
