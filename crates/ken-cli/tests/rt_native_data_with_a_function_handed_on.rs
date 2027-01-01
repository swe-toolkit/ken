//! LANG-NATIVE-DATA-THAT-HOLDS-A-FUNCTION: a recursive function takes a value of a data type
//! that has one constructor and a function among its fields. Each program runs through the
//! interpreter and as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer) and §3 (a
//! constructor is strict in its fields).
//!
//! Durable invariant for every row but those of `still_refused`. MEASURED: the native build
//! succeeds, and both lanes end with the stated exit code for no argument up to three; where
//! a field divides by zero, both stop, and the same program answers for another number.
//! CLAIMED: native code reads each field from the place where it was put, and computes it
//! once and where the interpreter does. THE GAP: the listed types. The value is written as
//! its constructor somewhere in the program; `still_refused` names the forms where the run
//! decides which value it is.
//!
//! `still_refused` holds transition sentinels, with a promise of their own: the build refuses
//! and makes no wrong program. Each names its boundary and what retires it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure, host_bind, host_console)
import Capability.Console.Text (print_line)

fn count (xs : List Bytes) : Int = match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int 1 (count r) }
const two : List Int = Cons Int 4 (Cons Int 2 (Nil Int))
data Box = MkBox (Int → Int → Int) Int
";

/// Exits with `answer n`, where `n : Int` is the number of its arguments.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (count arguments)))) }
";

/// Reads both fields at each step.
const RUN: &str = "
fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ run b (add_int k (f s x)) r } }";

struct Program {
    folder: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(declarations: &str) -> Self {
        Self::of(&format!("{HEAD}{declarations}{MAIN}"))
    }

    fn of(text: &str) -> Self {
        // Under the workspace: `ken run` looks for the catalog above the program.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = folder.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        Self { folder, source }
    }

    /// The native program, or why the build refuses.
    fn built(&self) -> Result<PathBuf, String> {
        let [profile, native] =
            ["profile.json", "native"].map(|name| self.folder.path().join(name));
        std::fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([&self.source, &native, &profile])
            .output()
            .unwrap();
        match built.status.code() {
            Some(0) => Ok(native.join("ken-starter")),
            Some(1) => Err(String::from_utf8_lossy(&built.stderr).into_owned()),
            _ => panic!("the build ended otherwise: {built:?}"),
        }
    }

    fn interpreted(&self, arguments: usize) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        run.args(vec!["a"; arguments]).output().unwrap()
    }

    /// Both lanes end with the code given for 0, 1, … arguments, and say nothing. `None`
    /// stands for a division by zero. The interpreter names it. Native code says "malformed
    /// borrowed process input" for that and for other faults, until
    /// RT-NATIVE-DIVISION-BY-ZERO-DIAGNOSTIC lands. So a row with a fault also has a number
    /// of arguments with which the same program divides by another number and answers.
    #[track_caller]
    fn ends(&self, name: &str, codes: &[Option<i32>]) {
        assert!(codes.iter().any(Option::is_some), "{name} never answers");
        let native = self
            .built()
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        for (arguments, code) in codes.iter().enumerate() {
            let native = Command::new(&native)
                .args(vec!["a"; arguments])
                .output()
                .unwrap();
            let lanes = [
                (self.interpreted(arguments), 101, "zero divisor"),
                (native, 1, "ken native trap"),
            ];
            for (ended, fault, text) in lanes {
                let (code, text) = code.map_or((fault, text), |code| (code, ""));
                let said = String::from_utf8_lossy(&ended.stderr);
                assert_eq!(
                    ended.status.code(),
                    Some(code),
                    "{name}, {arguments}: {ended:?}"
                );
                assert_eq!(
                    said.is_empty(),
                    text.is_empty(),
                    "{name}, {arguments}: {ended:?}"
                );
                assert!(said.contains(text), "{name}, {arguments}: {ended:?}");
            }
        }
    }

    #[track_caller]
    fn answers(&self, name: &str, codes: [i32; 4]) {
        self.ends(name, &codes.map(Some));
    }
}

/// AC-1. The function is applied with the weight 3, and the number is one of the run.
#[test]
fn a_constructor_with_a_function_and_a_number() {
    for (name, declarations, codes) in [
        (
            "read by a helper",
            "fn step (b : Box) (s : Int) (x : Int) : Int = match b { MkBox f k ↦ add_int k (f s x) }
fn run (b : Box) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ run b (step b s x) r }",
            [23, 27, 31, 35],
        ),
        ("matched in the loop", RUN, [23, 27, 31, 35]),
        (
            "the next call inside the function's argument",
            "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ f (add_int k (run b s r)) x } }",
            [19, 31, 43, 55],
        ),
        (
            "another value at each call",
            "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ run (MkBox f (add_int k 1)) (f s k) r } }",
            [10, 14, 18, 22],
        ),
        (
            "another function at each call",
            "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ run (MkBox (λp. λq. add_int k (f q p)) k) (f s x) r } }",
            [13, 14, 15, 16],
        ),
        (
            "nobody reads it",
            "fn run (b : Box) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ run b (add_int s x) r }",
            [7, 7, 7, 7],
        ),
    ] {
        Program::new(&format!(
            "{declarations}
fn answer (n : Int) : Int = run (MkBox (λs. λx. add_int (mul_int s 3) x) n) 1 two"
        ))
        .answers(name, codes);
    }
}

/// AC-1. The function reads a number of the run. A function alone in its constructor, which
/// is a value of its own, unlike a pair with one part that runs.
#[test]
fn a_constructor_with_a_function_alone() {
    let run = "(s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkFun f ↦ run b (add_int x (f s)) r } }
fn answer (n : Int) : Int = run (MkFun";
    let to_apply = "(λx. mul_int x (add_int n 2))";
    Program::new(&format!(
        "data Fun = MkFun (Int → Int)\nfn run (b : Fun) {run} {to_apply}) 1 two"
    ))
    .answers("alone", [14, 23, 34, 47]);
    Program::new(&format!(
        "data Fun a = MkFun a\nfn run (b : Fun (Int → Int)) {run} (Int → Int) {to_apply}) 1 two"
    ))
    .answers("of a parameter's type", [14, 23, 34, 47]);
    Program::new(&format!(
        "data Fun : Type where {{ MkFun : (f : Int → Int) → ((x : Int) → Equal Int (f x) (f x)) → Fun }}
theorem same (f : Int → Int) (x : Int) : Equal Int (f x) (f x) = Refl
fn run (b : Fun) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match b {{ MkFun f _ ↦ run b (add_int x (f s)) r }} }}
fn answer (n : Int) : Int = run (MkFun {to_apply} (same {to_apply})) 1 two"
    ))
    .answers("beside a law", [14, 23, 34, 47]);
}

/// AC-1. Three functions, as in the catalog's `Nfa`, and a type with a parameter, used at
/// two types.
#[test]
fn a_type_with_parameters_and_several_functions() {
    Program::new(
        "data Nfa q a = MkNfa (q → a → q → Bool) (q → Bool) (q → Bool)
fn leads (q : Type) (a : Type) (m : Nfa q a) (s : q) (t : q) (w : List a) : Bool = match m { MkNfa step begin end ↦
  match w {
    Nil ↦ match begin s { True ↦ end t; False ↦ False };
    Cons x r ↦ match step s x t { True ↦ leads q a m t s r; False ↦ False } } }
fn answer (n : Int) : Int =
  match leads Int Int (MkNfa Int Int (λs. λx. λt. leq_int x (add_int 1 (add_int s (add_int n t))))
      (λs. leq_int 1 s) (λt. leq_int t 2)) 1 n two { True ↦ 7; False ↦ 9 }",
    )
    // 4 ≤ 1 + 1 + n + n; n ≤ 2.
    .answers("three functions", [9, 7, 7, 9]);
    Program::new(
        "data Ops a = MkOps (a → a → a) (a → Bool) a
fn run (a : Type) (o : Ops a) (w : List a) : a = match w {
  Nil ↦ match o { MkOps _ _ z ↦ z };
  Cons x r ↦ match o { MkOps f p z ↦ match p x { True ↦ f x (run a o r); False ↦ run a o r } } }
fn answer (n : Int) : Int = add_int
  (run Int (MkOps Int (λx. λy. add_int x (mul_int n y)) (λx. leq_int 3 x) 5) two)
  (match run Bool (MkOps Bool (λx. λy. y) (λx. x) True) (Cons Bool True (Nil Bool)) { True ↦ 1; False ↦ 0 })",
    )
    .answers("two types", [5, 10, 15, 20]);
}

/// AC-1. A constructor in a record, a record in a constructor, and a constructor in another.
#[test]
fn a_value_inside_another_one() {
    let function = "(λs. λx. add_int (mul_int s 3) x)";
    Program::new(&format!(
        "record Out {{ inner : Box, more : Int }}
fn run (o : Out) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ add_int s o.more; Cons x r ↦ match o.inner {{ MkBox f k ↦ run o (add_int k (f s x)) r }} }}
fn answer (n : Int) : Int = run {{ inner = MkBox {function} n, more = add_int n 2 }} 1 two"
    ))
    .answers("in a record", [25, 30, 35, 40]);
    Program::new(
        "data Fun = MkFun (Int → Int)
theorem same (n : Int) : Equal Int n n = Refl
fn run (o : (f : Fun) × ((x : Int) → Equal Int x x)) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match o.1 { MkFun f ↦ run o (add_int x (f s)) r } }
fn answer (n : Int) : Int = run (MkFun (λx. mul_int x (add_int n 2)), same) 1 two",
    )
    .answers("in a pair with a law", [14, 23, 34, 47]);
    Program::new(&format!(
        "record Cmp {{ go : Int → Int → Int, other : Int }}
data Out = MkOut Cmp Int
fn run (o : Out) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match o {{ MkOut c k ↦ run o (add_int (add_int k c.other) (c.go s x)) r }} }}
fn answer (n : Int) : Int = run (MkOut {{ go = {function}, other = n }} (add_int n 2)) 1 two"
    ))
    .answers("a record", [31, 39, 47, 55]);
    Program::new(&format!(
        "data Out = MkOut Box (Int → Int)
fn run (o : Out) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match o {{ MkOut b g ↦ match b {{ MkBox f k ↦ run o (g (add_int k (f s x))) r }} }} }}
fn answer (n : Int) : Int = run (MkOut (MkBox {function} n) (λx. add_int x n)) 1 two"
    ))
    .answers("a constructor", [23, 31, 39, 47]);
}

/// LANG-NATIVE-DATA-THAT-HOLDS-ITS-OWN-TYPE-AND-A-FUNCTION, AC-1. A command with its
/// subcommands and what it does. The list of subcommands is handed on whole, beside the
/// function. Two such values in one argument are both taken apart.
#[test]
fn a_type_that_stands_in_its_own_fields() {
    let run = "fn run (b : Chain) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkChain _ f ↦ run b (add_int x (f s)) r } }";
    let one = "MkChain (Nil Chain) (λx. mul_int x (add_int n 2))";
    let other = "MkChain (Nil Chain) (λx. sub_int x n)";
    for (name, declarations, answer, codes) in [
        ("handed on", run, format!("run ({one}) 1 two"), [14, 23, 34, 47]),
        (
            "both fields are read",
            "fn many (cs : List Chain) : Int = match cs { Nil ↦ 0; Cons _ r ↦ add_int 1 (many r) }
fn run (b : Chain) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkChain cs f ↦ run b (add_int (many cs) (f s)) r } }",
            format!("run ({one}) 1 two"),
            [4, 9, 16, 25],
        ),
        (
            "a subcommand that is known before the run",
            &format!(
                "{run}
fn first (b : Chain) : Chain = match b {{ MkChain cs _ ↦ match cs {{ Nil ↦ b; Cons c _ ↦ c }} }}"
            ),
            format!("run (first (MkChain (Cons Chain ({one}) (Nil Chain)) (λx. x))) 1 two"),
            [14, 23, 34, 47],
        ),
        (
            "two arguments",
            "fn run (b : Chain) (c : Chain) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s;
  Cons x r ↦ match b { MkChain _ f ↦ match c { MkChain _ g ↦ run b c (add_int (g x) (f s)) r } } }",
            format!("run ({one}) ({other}) 1 two"),
            [14, 19, 24, 29],
        ),
        (
            "two in one argument",
            "record Both { left : Chain, right : Chain }
fn run (b : Both) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s;
  Cons x r ↦ match b.left { MkChain _ f ↦ match b.right { MkChain _ g ↦ run b (add_int (g x) (f s)) r } } }",
            format!("run {{ left = {one}, right = {other} }} 1 two"),
            [14, 19, 24, 29],
        ),
    ] {
        Program::new(&format!(
            "data Chain = MkChain (List Chain) (Int → Int)
{declarations}
fn answer (n : Int) : Int = {answer}"
        ))
        .answers(name, codes);
    }
    Program::new(
        "data Link a = MkLink (List (Link a)) a
fn run (b : Link (Int → Int)) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkLink _ f ↦ run b (add_int x (f s)) r } }
fn answer (n : Int) : Int =
  run (MkLink (Int → Int) (Nil (Link (Int → Int))) (λx. mul_int x (add_int n 2))) 1 two",
    )
    .answers("a function for its parameter", [14, 23, 34, 47]);
}

/// The same work order, AC-3. A type that is given to itself comes back among the parts of its
/// values too, but it does not stand in its own fields. Both are taken apart.
#[test]
fn a_type_that_is_given_to_itself() {
    Program::new(
        "data Held a = MkHeld a Int
fn run (b : Held (Held (Int → Int))) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkHeld c _ ↦ match c { MkHeld f _ ↦ run b (add_int x (f s)) r } } }
fn answer (n : Int) : Int =
  run (MkHeld (Held (Int → Int)) (MkHeld (Int → Int) (λx. mul_int x (add_int n 2)) 1) 2) 1 two",
    )
    .answers("one in the other", [14, 23, 34, 47]);
}

/// AC-1. The constructor stands behind a name, in a function that makes it, in an arm that
/// is known before the run, or in an `Option`; or the loop is handed on with it.
#[test]
fn a_value_that_is_written_somewhere_else() {
    for (name, answer, codes) in [
        (
            "behind names, for two calls",
            "let k : Int = add_int n 1 in
  let b : Box = MkBox (λs. λx. add_int (mul_int s k) x) (add_int k n) in
  add_int (run b 1 two) (run b 2 two)",
            [19, 50, 95, 154],
        ),
        ("made by a function", "run (by n) 1 two", [9, 20, 35, 54]),
        (
            "in an arm that is known",
            "add_int n (run (known Zero) 1 two)",
            [9, 10, 11, 12],
        ),
        (
            "in an `Option`",
            "from (Some Box (by n)) n",
            [8, 20, 44, 86],
        ),
        (
            "a loop that is handed on",
            "each (run (by n) 1) (Cons (List Int) two (Cons (List Int) (Nil Int) (Nil (List Int))))",
            [10, 21, 36, 55],
        ),
    ] {
        Program::new(&format!(
            "{RUN}
fn by (n : Int) : Box = let k : Int = add_int n 1 in MkBox (λs. λx. add_int (mul_int s k) x) k
fn known (n : Nat) : Box = match n {{ Zero ↦ by 0; Suc _ ↦ by 5 }}
fn from (o : Option Box) (n : Int) : Int = match o {{ None ↦ 1; Some b ↦ run b n two }}
fn each (f : List Int → Int) (ws : List (List Int)) : Int =
  match ws {{ Nil ↦ 0; Cons w r ↦ add_int (f w) (each f r) }}
fn answer (n : Int) : Int = {answer}"
        ))
        .answers(name, codes);
    }
}

/// AC-1. Two values side by side, functions that call each other, a loop in a loop,
/// a list of trees, an answer that is a list, and a type that is itself a field.
#[test]
fn loops_of_every_kind() {
    for (name, declarations, answer, codes) in [
        (
            "two values",
            "fn run (b : Box) (c : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s;
  Cons x r ↦ match b { MkBox f k ↦ match c { MkBox g j ↦ run b c (f (g s k) (add_int x j)) r } } }",
            "run (by n) (MkBox (λs. λx. sub_int s x) 2) 9 two",
            [103, 91, 79, 67],
        ),
        (
            "two functions",
            "fn even (b : Box) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ odd b (f s x) r } }
fn odd (b : Box) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ add_int s 1; Cons x r ↦ match b { MkBox f k ↦ even b (add_int s k) r } }",
            "even (by n) 1 two",
            [7, 8, 9, 10],
        ),
        (
            "a loop in a loop",
            "fn inner (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ inner b (add_int k (f s x)) r } }
fn outer (b : Box) (ws : List (List Int)) (s : Int) : Int =
  match ws { Nil ↦ s; Cons w r ↦ outer b r (inner b s w) }",
            "outer (by n) (Cons (List Int) two (Cons (List Int) (Cons Int 1 (Nil Int)) (Nil (List Int)))) 1",
            [70, 83, 96, 109],
        ),
        (
            "a tree",
            "data Tree = Node Int (List Tree)
fn total (b : Box) (t : Tree) : Int =
  match t { Node v ts ↦ match b { MkBox f k ↦ f (add_int k v) (total_all b ts) } }
fn total_all (b : Box) (ts : List Tree) : Int =
  match ts { Nil ↦ 0; Cons t r ↦ add_int (total b t) (total_all b r) }",
            "total (by n) (Node 1 (Cons Tree (Node 2 (Nil Tree)) (Cons Tree (Node n (Nil Tree)) (Nil Tree))))",
            [9, 21, 33, 45],
        ),
        (
            "a list as the answer",
            "fn run (b : Box) (w : List Int) : List Int = match w {
  Nil ↦ Nil Int; Cons x r ↦ match b { MkBox f k ↦ Cons Int (f k x) (run b r) } }
fn sum (w : List Int) : Int = match w { Nil ↦ 0; Cons x r ↦ add_int x (sum r) }",
            "sum (run (by n) two)",
            [6, 12, 18, 24],
        ),
    ] {
        Program::new(&format!(
            "{declarations}
fn by (n : Int) : Box = MkBox (λs. λx. add_int (mul_int s 3) x) n
fn answer (n : Int) : Int = {answer}"
        ))
        .answers(name, codes);
    }
    Program::new(
        "data Any : Type 1 where { MkAny : (t : Type) → t → (t → Int) → Any }
fn run (o : Any) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match o { MkAny t v f ↦ run o (add_int x (add_int s (f v))) r } }
fn answer (n : Int) : Int = run (MkAny Int n (λx. mul_int x 5)) 1 two",
    )
    .answers("a type as a field", [7, 17, 27, 37]);
}

/// AC-1. The function performs, as the writer of `tee` does.
#[test]
fn a_function_that_performs() {
    let program = Program::of(&format!(
        "{HEAD}
data Out = MkOut Int (Int → HostIO FullAccess Unit)
proc go (o : Out) (w : List Int) : HostIO FullAccess Unit visits [FS, Console] = match w {{
  Nil ↦ host_pure FullAccess Unit MkUnit;
  Cons x r ↦ match o {{ MkOut k say ↦ host_bind FullAccess Unit Unit (say (add_int k x)) (λ_. go o r) }} }}
fn word (n : Int) : String = match leq_int n 4 {{ True ↦ \"small\"; False ↦ \"large\" }}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ host_bind FullAccess Unit ExitCode
    (go (MkOut (count arguments) (λn. host_console FullAccess Unit (print_line (word n)))) two)
    (λ_. host_pure FullAccess ExitCode ExitCode.Success) }}
"
    ));
    let native = program
        .built()
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    for (arguments, said) in ["small\nsmall\n", "large\nsmall\n"].into_iter().enumerate() {
        let native = Command::new(&native)
            .args(vec!["a"; arguments])
            .output()
            .unwrap();
        for ended in [program.interpreted(arguments), native] {
            assert!(ended.status.success(), "{arguments}: {ended:?}");
            assert_eq!(String::from_utf8_lossy(&ended.stdout), said, "{arguments}");
        }
    }
}

/// AC-3. A constructor is strict: a field that faults does so before the loop, though the
/// loop or the whole program never reads it, and a field of a later value at its own step.
#[test]
fn a_field_that_can_fault() {
    let three = "(λs. λx. add_int (mul_int s 3) x)";
    for (name, declarations, answer, codes) in [
        (
            "the loop does not read it",
            "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f _ ↦ run b (f s x) r } }",
            format!("run (MkBox {three} (div_int 7 n)) 1 two"),
            [None, Some(23), Some(23), Some(23)],
        ),
        (
            "nor the function",
            "fn run (b : Box) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ run b (add_int s x) r }",
            format!("run (MkBox {three} (div_int 7 n)) 1 two"),
            [None, Some(7), Some(7), Some(7)],
        ),
        (
            "over an empty list",
            RUN,
            format!("run (MkBox {three} (div_int 7 n)) 5 (Nil Int)"),
            [None, Some(5), Some(5), Some(5)],
        ),
        (
            "in front of the function",
            RUN,
            "run (MkBox (let q : Int = div_int 7 n in λs. λx. add_int (mul_int s q) x) 2) 1 two"
                .to_string(),
            [None, Some(95), Some(31), Some(20)],
        ),
        (
            "of a later value",
            "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s;
  Cons x r ↦ match b { MkBox f k ↦ run (MkBox f (div_int 9 (sub_int k 1))) (f s x) r } }",
            format!("run (MkBox {three} n) 1 two"),
            [Some(23), None, Some(23), Some(23)],
        ),
        // An argument in front of the value is computed too, and either may be the one that
        // faults: the first at 1, the second at 0.
        (
            "in front of the value, after another argument",
            "fn run (s : Int) (b : Box) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ run (add_int k (f s x)) b r } }",
            "run (div_int 9 (sub_int n 1))
  (let q : Int = div_int 7 n in MkBox (λs. λx. add_int (mul_int s q) x) (add_int q n)) two"
                .to_string(),
            [None, None, Some(115), Some(41)],
        ),
    ] {
        Program::new(&format!(
            "{declarations}\nfn answer (n : Int) : Int = {answer}"
        ))
        .ends(name, &codes);
    }
}

/// AC-3. The function itself divides before it asks for its second argument. That happens
/// though nobody gives it one, whether the loop drops what comes back or hands it on.
#[test]
fn a_function_that_can_fault_before_its_last_argument() {
    let late = "
fn late (a : Int) : Int → Int = let v : Int = div_int 100 a in λb. add_int v b
fn keep (g : Int → Int) (w : List Int) : Int = match w { Nil ↦ 7; Cons _ r ↦ keep g r }
data Fun = MkFun (Int → Int → Int)
fn run";
    for (name, declarations, answer) in [
        (
            "dropped",
            "(b : Box) (x : Int) (w : List Int) : Int = match w {
  Nil ↦ match b { MkBox f k ↦ let h : Int → Int = f x in k }; Cons _ r ↦ run b x r }",
            "run (MkBox late 7) n two",
        ),
        (
            "dropped, alone in its constructor",
            "(b : Fun) (x : Int) (w : List Int) : Int = match w {
  Nil ↦ match b { MkFun f ↦ let h : Int → Int = f x in 7 }; Cons _ r ↦ run b x r }",
            "run (MkFun late) n two",
        ),
        (
            "handed on",
            "(b : Box) (x : Int) (w : List Int) : Int = match w {
  Nil ↦ match b { MkBox f k ↦ keep (f x) two }; Cons _ r ↦ run b x r }",
            "run (MkBox late 7) n two",
        ),
    ] {
        Program::new(&format!(
            "{late} {declarations}\nfn answer (n : Int) : Int = {answer}"
        ))
        .ends(name, &[None, Some(7), Some(7), Some(7)]);
    }
}

/// AC-3. Each loop is a field of the next one and is read there twice, so 40 of them would
/// take 2^40 steps if a field were computed where it is read.
#[test]
fn a_field_is_computed_once() {
    Program::new(
        "fn run (b : Box) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkBox f k ↦ run b (sub_int (f s k) x) r } }
fn deep (w : List Int) (n : Int) : Int = match w {
  Nil ↦ n; Cons _ r ↦ run (MkBox (λs. λx. sub_int x s) (deep r n)) 0 two }
fn after (v : List Int) (w : List Int) : List Int = match v { Nil ↦ w; Cons x r ↦ Cons Int x (after r w) }
fn twice (w : List Int) : List Int = after w w
const five : List Int = Cons Int 1 (after two two)
fn answer (n : Int) : Int = add_int 100 (deep (twice (twice (twice five))) n)"
    )
    // k - 0 - 4, then k - (k - 4) - 2.
    .answers("40 loops", [102, 102, 102, 102]);
}

/// No value of these types can be written, but a function over one can. The compiler has to
/// come to an end when it lists the parts of such a type. It does if the type stays whole
/// where it comes back among them.
#[test]
fn a_type_without_a_last_part() {
    for (name, field) in [("in itself", "Loop"), ("in another one", "(Held Loop)")] {
        Program::new(&format!(
            "data Held a = MkHeld a
data Loop = MkLoop {field} (Int → Int)
fn run (b : Loop) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match b {{ MkLoop _ f ↦ run b (add_int x (f s)) r }} }}
fn go (o : Option Loop) (n : Int) : Int = match o {{ None ↦ add_int n 7; Some b ↦ run b n two }}
fn answer (n : Int) : Int = go (None Loop) n"
        ))
        .answers(name, [7, 8, 9, 10]);
    }
}

/// Transition sentinels, not a promise that these forms stay out: each says which boundary
/// it stands at and what retires it. Their promise is that the build refuses, so that no
/// wrong program is made. All of them run in the interpreter.
mod still_refused {
    use super::*;

    #[track_caller]
    fn refused(name: &str, declarations: &str, answer: &str, codes: [i32; 2]) {
        let program = Program::new(&format!(
            "{declarations}\nfn answer (n : Int) : Int = {answer}"
        ));
        for (arguments, code) in codes.into_iter().enumerate() {
            let run = program.interpreted(arguments);
            assert_eq!(
                run.status.code(),
                Some(code),
                "{name}, {arguments}: {run:?}"
            );
        }
        let refusal = program.built().expect_err(name);
        assert!(refusal.contains("error[N0001]"), "{name}: {refusal}");
    }

    /// Boundary: which constructor or which value it is, the run decides, and native code
    /// has no value for the function in it. Retired by
    /// LANG-NATIVE-FUNCTION-IN-ONE-CONSTRUCTOR-DATA-IN-ANOTHER for the first, and by a
    /// package that takes a chosen value apart in front of a loop for the second.
    #[test]
    fn a_value_that_the_run_chooses() {
        refused(
            "two constructors",
            "data Step = Add (Int → Int → Int) | Plain Int
fn run (b : Step) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { Add f ↦ run b (f s x) r; Plain k ↦ run b (add_int s k) r } }",
            "run (Add (λs. λx. add_int (mul_int s (add_int n 1)) x)) 1 two",
            [7, 14],
        );
        refused(
            "a choice",
            &format!(
                "{RUN}
fn pick (n : Int) : Box = match leq_int n 0 {{
  True ↦ MkBox (λs. λx. add_int s x) n; False ↦ MkBox (λs. λx. mul_int s x) n }}"
            ),
            "run (pick n) 1 two",
            [7, 11],
        );
    }

    /// Boundary: the parts of a type are those of its one constructor. For a type with an
    /// index that constructor may have another type than the argument. Retired when `made` in
    /// `taken_apart.rs` takes such a type.
    #[test]
    fn a_type_with_an_index() {
        refused(
            "an index",
            "data Tag : Nat → Type where { MkTag : (Int → Int) → Tag Zero }
fn run (b : Tag Zero) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ run b (add_int s x) r }",
            "add_int n (run (MkTag (λx. x)) 1 two)",
            [7, 8],
        );
    }

    /// Boundary: a list is handed on whole, and native code has no value for a function in it.
    /// That holds for a list of functions as for a command with subcommands, also if nobody
    /// reads the list. Retired by LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME.
    #[test]
    fn a_function_in_a_list() {
        refused(
            "a list of functions",
            "fn run (fs : List (Int → Int)) (s : Int) (w : List Int) : Int =
  match w { Nil ↦ s; Cons x r ↦ run fs (add_int s x) r }",
            "run (Cons (Int → Int) (λx. mul_int x n) (Nil (Int → Int))) n two",
            [6, 7],
        );
        let chain = "data Chain = MkChain (List Chain) (Int → Int)
const none : List Chain = Nil Chain";
        refused(
            "a command with a subcommand",
            &format!(
                "{chain}
fn run (b : Chain) (s : Int) (w : List Int) : Int = match w {{
  Nil ↦ s; Cons x r ↦ match b {{ MkChain _ f ↦ run b (add_int x (f s)) r }} }}"
            ),
            "run (MkChain (Cons Chain (MkChain none (λx. x)) none) (λx. mul_int x (add_int n 2))) 1 two",
            [14, 23],
        );
        refused(
            "a subcommand by its place",
            &format!(
                "{chain}
fn at (k : Int) (cs : List Chain) (other : Chain) : Chain = match cs {{
  Nil ↦ other; Cons c r ↦ match leq_int k 0 {{ True ↦ c; False ↦ at (sub_int k 1) r other }} }}
fn sub (b : Chain) (k : Int) (s : Int) : Int =
  match b {{ MkChain cs _ ↦ match at k cs b {{ MkChain _ g ↦ g s }} }}"
            ),
            "sub (MkChain (Cons Chain (MkChain none (λx. add_int x 10))
  (Cons Chain (MkChain none (λx. mul_int x 7)) none)) (λx. x)) n 3",
            [13, 21],
        );
    }

    /// Boundary: a type that stands in its own fields is taken apart once, and stays whole
    /// among its own parts, so that the compiler comes to an end. Here it is also its own
    /// parameter. Retired when the type is remembered with its parameters.
    #[test]
    fn a_type_in_its_own_fields_that_is_given_to_itself() {
        refused(
            "one in the other",
            "data Link a = MkLink (List (Link a)) a
fn run (b : Link (Link (Int → Int))) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkLink _ c ↦ match c { MkLink _ f ↦ run b (add_int x (f s)) r } } }",
            "run (MkLink (Link (Int → Int)) (Nil (Link (Link (Int → Int))))
  (MkLink (Int → Int) (Nil (Link (Int → Int))) (λx. mul_int x (add_int n 2)))) 1 two",
            [14, 23],
        );
    }

    /// Boundary: the function is compiled for every type `a`, and only a call says that `a`
    /// is a type of functions. Retired by a build that compiles it once for each such type.
    #[test]
    fn a_function_that_only_a_type_argument_shows() {
        refused(
            "a type argument",
            "data Held a = MkHeld a
fn run (a : Type) (by : a → Int → Int) (b : Held a) (s : Int) (w : List Int) : Int = match w {
  Nil ↦ s; Cons x r ↦ match b { MkHeld f ↦ run a by b (add_int x (by f s)) r } }",
            "run (Int → Int) (λf. λx. f x) (MkHeld (Int → Int) (λx. mul_int x (add_int n 2))) 1 two",
            [14, 23],
        );
    }
}
