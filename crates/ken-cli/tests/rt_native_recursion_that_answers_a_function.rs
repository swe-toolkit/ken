//! LANG-NATIVE-RECURSIVE-FUNCTION-ANSWERS-A-FUNCTION: a recursive function whose answer is a
//! function builds natively like the same function with its arguments as parameters, if
//! nothing in front of the answer can fault or runs a recursion to its end.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` section 2; Architect `evt_1srh1cdpy8hjn`.
//!
//! **Promise classes.** That the native program writes and ends, or faults, as `ken run` does
//! is a durable invariant, and so is that the programs of the first rows build. The refusals
//! are transition sentinels: a package that builds such a function with its fault in its
//! place, or without doing its work again, retires them. That it is refused, and not built
//! without the fault, is durable.
//!
//! **MEASURED:** what both lanes write and how they end for zero to four operands, whose
//! number the program computes with. **CLAIMED:** no fault and no work that doubles is moved
//! behind the last argument. **GAP:** the listed forms; the time of a call that goes a long
//! way to its answer is not measured.

#![cfg(target_os = "linux")]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::{Folder, Library, PROFILE};
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// What the rows share. `bad 3` divides by zero, and `pass` never calls its function.
const SHARED: &str = "program capabilities FS ReadOnly
import Capability.Console.Text (print_line)
import Capability.Process.Exit (host_bind, host_console, host_pure)
fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
fn bad (y : Int) : Int = div_int 10 (sub_int y 3)
fn walk (f : Int → Int) (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int (f (num m)) (walk f m) }
fn pass (f : Int → Int) (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ pass f m }
fn both (f : Int → Int) (g : Int → Int) (x : Int) : Int = add_int (f x) (g x)
fn Holds (b : Bool) : Prop = Equal Bool b True
theorem yes (b : Bool) : Equal Bool b b = Refl
proc say (t : String) : HostIO ReadOnly Unit visits [Console] = host_console ReadOnly Unit (print_line t)
";

/// A program ends with 50 and what `run` answers for the number of its operands.
const MAIN: &str = "
proc act (words : List Bytes) : HostIO ReadOnly Int visits [Console] = host_pure ReadOnly Int (run (count words))
";

const START: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [FS, Console] =
  match input { MkProcessInput words _ _ ↦ host_bind ReadOnly Int ExitCode (act words)
    (λr. host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 50 r)))) }
";

/// The whole program for functions that end with `run`, or with an `act` that performs.
fn program(functions: &str) -> String {
    let main = if functions.contains("proc act") {
        ""
    } else {
        MAIN
    };
    format!("{SHARED}{functions}{main}{START}")
}

struct Build {
    folder: tempfile::TempDir,
    output: Output,
}

fn build(functions: &str) -> Build {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = folder.path().join("program.ken");
    std::fs::write(&source, program(functions)).unwrap();
    let output = Command::new(KEN)
        .arg("native-build")
        .args([source, folder.path().join("artifact")])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    Build { folder, output }
}

/// What a run writes and its status, or that it divides by zero.
fn end(output: &Output, fault: i32, message: &str) -> Option<(String, i32)> {
    let error = String::from_utf8_lossy(&output.stderr);
    if output.status.code() == Some(fault) && error.contains(message) {
        return None;
    }
    assert!(error.is_empty(), "{output:?}");
    let written = String::from_utf8(output.stdout.clone()).unwrap();
    Some((written, output.status.code().expect("a status")))
}

fn interpreted(source: &Path, operands: usize) -> Option<(String, i32)> {
    let output = Command::new(KEN)
        .arg("run")
        .arg(source)
        .arg("--")
        .args(std::iter::repeat_n("x", operands))
        .output()
        .unwrap();
    end(&output, 101, "div_int has zero divisor")
}

fn native(program: &Path, operands: usize) -> Option<(String, i32)> {
    let output = Command::new(program)
        .args(std::iter::repeat_n("x", operands))
        .output()
        .unwrap();
    end(&output, 1, "ken native trap: division by zero")
}

/// How a program ends with 0, 1, 2, 3 and 4 operands: with 50 and this number, or, for
/// `None`, with a division by zero.
type Ends = [Option<i32>; 5];

fn all(answers: [i32; 5]) -> Ends {
    answers.map(Some)
}

/// The program builds, and both lanes end so, and write `line` once for each operand.
#[track_caller]
fn ends_writing(functions: &str, line: &str, ends: Ends) {
    let Build { folder, output } = build(functions);
    assert!(output.status.success(), "{functions}\n{output:?}");
    for (operands, answer) in ends.into_iter().enumerate() {
        let expected = answer.map(|answer| (line.repeat(operands), 50 + answer));
        assert_eq!(
            [
                native(&folder.path().join("artifact/ken-starter"), operands),
                interpreted(&folder.path().join("program.ken"), operands),
            ],
            [expected.clone(), expected],
            "{functions}\n{operands} operands: native, then interpreter"
        );
    }
}

#[track_caller]
fn ends(functions: &str, ends: Ends) {
    ends_writing(functions, "", ends);
}

/// `ken run` ends so for a number of operands, and native code refuses to call a function as
/// an answer.
#[track_caller]
fn refuses(name: &str, functions: &str, ends: &[(usize, Option<i32>)]) {
    let Build { folder, output } = build(functions);
    for (operands, answer) in ends {
        let end = interpreted(&folder.path().join("program.ken"), *operands);
        let expected = answer.map(|answer| (String::new(), 50 + answer));
        assert_eq!(end, expected, "{name}, {operands} operands");
    }
    is_refused(name, &output);
}

/// Which of these causes lowering meets first depends on where the answer goes.
#[track_caller]
fn is_refused(name: &str, output: &Output) {
    const CAUSES: [&str; 5] = [
        "callee is not a closure",
        "Call: closure expects ",
        "a closure cannot cross the boundary",
        "is not a static lexical closure",
        "an Ω subterm cannot be lowered as a runtime expression",
    ];
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        !output.status.success() && CAUSES.iter().any(|cause| error.contains(cause)),
        "{name}: {output:?}"
    );
}

/// AC-1. An order that a list of signs makes out of other orders, on numbers and on lists:
/// `values_leq` of `examples/sort` is of this form.
#[test]
fn an_order_made_of_orders() {
    ends(
        "fn then_by (a : Type) (f : a → a → Bool) (g : a → a → Bool) (x : a) (y : a) : Bool =
  match f x y { True ↦ g x y; False ↦ False }
fn by_key (a : Type) (b : Type) (key : a → b) (f : b → b → Bool) (x : a) (y : a) : Bool = f (key x) (key y)
fn turned (reversed : Bool) (x : Int) (y : Int) : Bool = match reversed { True ↦ leq_int y x; False ↦ leq_int x y }
fn first (xs : List Int) : Int = match xs { Nil ↦ 0; Cons x _ ↦ x }
fn later (xs : List Int) : List Int = match xs { Nil ↦ Nil Int; Cons _ rest ↦ rest }
fn signs (n : Nat) : List Bool = match n { Zero ↦ Nil Bool; Suc m ↦ Cons Bool (leq_int 3 (num n)) (signs m) }
fn upwards (n : Nat) (from : Int) : List Int = match n { Zero ↦ Nil Int; Suc m ↦ Cons Int from (upwards m (add_int from 1)) }
fn leq (signs : List Bool) : Int → Int → Bool = match signs {
  Nil ↦ λx y. True; Cons sign more ↦ then_by Int (turned sign) (leq more) }
fn values_leq (signs : List Bool) : List Int → List Int → Bool = match signs {
  Nil ↦ λx y. True;
  Cons sign more ↦ then_by (List Int) (by_key (List Int) Int first (turned sign))
    (by_key (List Int) (List Int) later (values_leq more)) }
fn one_if (b : Bool) : Int = match b { True ↦ 1; False ↦ 0 }
fn below (f : Int → Int → Bool) (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int (one_if (f (num m) 2)) (below f m) }
fn run (n : Nat) : Int = add_int (mul_int 10 (below (leq (signs n)) (Suc (Suc (Suc (Suc Zero))))))
  (add_int (mul_int 2 (one_if (values_leq (signs n) (upwards n 4) (upwards n 5))))
    (one_if (values_leq (signs n) (upwards n 5) (upwards n 4))))",
        all([43, 32, 32, 10, 10]),
    );
}

/// AC-1. Each arm answers a function of its own, one and two matches deep.
#[test]
fn a_function_of_a_number() {
    ends(
        "fn s (n : Nat) : Nat → Nat = match n { Zero ↦ λk. Suc k; Suc m ↦ λk. s m (Suc k) }
fn two (x : Nat) (y : Nat) : Nat → Nat = match x {
  Zero ↦ match y { Zero ↦ λk. Suc k; Suc j ↦ λk. k };
  Suc i ↦ match y { Zero ↦ λk. k; Suc j ↦ λk. two i j (Suc k) } }
fn run (n : Nat) : Int = add_int (num (s n Zero)) (num (two n n (Suc Zero)))",
        all([3, 5, 7, 9, 11]),
    );
}

/// AC-1. The argument behind the match is a proof, alone and after a number. What the
/// answer divides by is known only once it has both.
#[test]
fn a_function_of_a_proof() {
    ends(
        "fn s (n : Nat) : Holds True → Nat = match n { Zero ↦ λp. Suc Zero; Suc m ↦ λp. Suc (s m p) }
fn late (n : Nat) : Int → Holds True → Int = match n {
  Zero ↦ λk. λp. bad k; Suc m ↦ λk. λp. add_int 1 (late m (add_int k 1) p) }
fn ask (f : Holds True → Int) (n : Nat) : Int = match n {
  Zero ↦ 7; Suc m ↦ match m { Zero ↦ f (yes True); Suc _ ↦ ask f m } }
fn run (n : Nat) : Int = add_int (num (s n (yes True))) (ask (late n 1) n)",
        [Some(8), Some(-7), None, Some(17), Some(14)],
    );
}

/// The answer is a function that performs. Nothing is written before it has its argument.
#[test]
fn an_action_as_the_answer() {
    ends_writing(
        "proc s (n : Nat) : Int →[Console] HostIO ReadOnly Int visits [Console] = match n {
  Zero ↦ λk. host_pure ReadOnly Int k;
  Suc m ↦ λk. host_bind ReadOnly Unit Int (say \"x\") (λ_. s m (add_int k 2)) }
proc act (words : List Bytes) : HostIO ReadOnly Int visits [Console] = s (count words) 1",
        "x\n",
        all([1, 3, 5, 7, 9]),
    );
}

/// The answer is handed on, bound and called twice, and waits for one of two arguments; its
/// type is a name; and it is a function on a type that is a parameter.
#[test]
fn an_answer_is_used_like_any_function() {
    ends(
        "def Op = Int → Int → Int
fn sums (n : Nat) : Int → Int = match n { Zero ↦ λk. k; Suc m ↦ both (λx. add_int x 1) (sums m) }
fn again (n : Nat) : Int → Int = match n { Zero ↦ λk. k; Suc m ↦ let g = again m in λk. g (add_int (g k) 1) }
fn two (n : Nat) : Op = match n { Zero ↦ λa. λb. sub_int a b; Suc m ↦ λa. two m (add_int a 1) }
fn pick (a : Type) (n : Nat) (x : a) : a → a = match n { Zero ↦ λy. y; Suc m ↦ λy. pick a m y x }
fn run (n : Nat) : Int = add_int (walk (sums n) n)
  (add_int (let h = again n in sub_int (h 1) (h 0)) (add_int (walk (two n 2) n) (pick Int n 4 9)))",
        all([10, 9, 24, 38, 74]),
    );
}

/// Two functions that call each other, one over a tree that calls itself with what its other
/// call answers, and one whose answer is the function that was passed in.
#[test]
fn answers_through_other_calls() {
    ends(
        "data T = Lf Int | Nd T T
fn even (n : Nat) : Int → Int = match n { Zero ↦ λk. k; Suc m ↦ λk. odd m (add_int k 1) 2 }
fn odd (n : Nat) (j : Int) : Int → Int = match n { Zero ↦ λk. mul_int j k; Suc m ↦ let g = even m in λk. add_int (g j) k }
fn tree (n : Nat) : T = match n { Zero ↦ Lf 3; Suc m ↦ Nd (tree m) (Lf (num m)) }
fn over (t : T) : Int → Int → Int = match t {
  Lf i ↦ λa. λb. add_int i (sub_int a b); Nd l r ↦ λa. λb. over l (over r b a) b }
fn given (f : Int → Int) (n : Nat) : Int → Int = match n { Zero ↦ f; Suc m ↦ given f m }
fn run (n : Nat) : Int = add_int (add_int (even n 3) (walk (odd n 2) n))
  (add_int (over (tree n) 4 1) (given bad n (num n)))",
        [Some(6), Some(4), Some(14), None, Some(69)],
    );
}

/// The last argument faults, and no run reads it. It is computed before the call all the
/// same.
#[test]
fn an_argument_that_is_not_read_keeps_its_fault() {
    ends(
        "fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. a; Suc m ↦ λa. λb. s m a b }
fn run (n : Nat) : Int = s n 1 (bad (num n))",
        [Some(1), Some(1), Some(1), None, Some(1)],
    );
}

/// AC-2. `bad` divides in front of the answer, which nobody calls. With the last argument as
/// a parameter the division would not be done. It stands between two arguments; behind the
/// arguments of the source; in the other one of two functions; in a function that is passed
/// in; and in front of a proof.
#[test]
fn a_fault_in_front_of_the_answer_is_not_lost() {
    for (name, functions) in [
        (
            "between",
            "fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. sub_int a b;
  Suc m ↦ λa. let d : Int = bad a in λb. add_int d (s m (add_int a 4) b) }
fn run (n : Nat) : Int = pass (s n (num n)) n",
        ),
        (
            "in front",
            "fn s (n : Nat) (j : Int) : Int → Int = match n { Zero ↦ λk. k;
  Suc m ↦ let d : Int = bad j in λk. add_int d (s m (add_int j 4) k) }
fn run (n : Nat) : Int = pass (s n (num n)) n",
        ),
        (
            "in the other",
            "fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. add_int a b; Suc m ↦ other m }
fn other (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. sub_int a b;
  Suc m ↦ λa. let d : Int = bad a in λb. add_int d (s m (add_int a 4) b) }
fn run (n : Nat) : Int = pass (s n (num n)) n",
        ),
        (
            "passed in",
            "fn part (x : Int) : Int → Int = let d : Int = bad x in λk. add_int d k
fn s (f : Int → Int → Int) (n : Nat) : Int → Int → Int = match n { Zero ↦ f; Suc m ↦ s f m }
fn run (n : Nat) : Int = pass (s part n (num n)) n",
        ),
        (
            "in front of a proof",
            "fn s (n : Nat) : Int → Holds True → Int = match n { Zero ↦ λk. λp. k;
  Suc m ↦ λk. let d : Int = bad k in λp. add_int d (s m (add_int k 1) p) }
fn skip (f : Holds True → Int) (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ skip f m }
fn run (n : Nat) : Int = skip (s n (num n)) n",
        ),
    ] {
        refuses(name, functions, &[(2, Some(1)), (3, None)]);
    }
}

/// AC-2. The fault stands in front of an action, and in a function of a compiled library.
#[test]
fn a_fault_in_front_of_an_action_or_in_a_library_is_not_lost() {
    refuses(
        "an action",
        "proc s (n : Nat) (j : Int) : Int →[Console] HostIO ReadOnly Int visits [Console] = match n {
  Zero ↦ λk. host_pure ReadOnly Int k;
  Suc m ↦ let d : Int = bad j in λk. host_bind ReadOnly Unit Int (say \"x\") (λ_. s m (add_int j 4) k) }
proc act (words : List Bytes) : HostIO ReadOnly Int visits [Console] =
  s (count words) (num (count words)) 1",
        &[(0, Some(1)), (3, None)],
    );
    let text = "pub fn lbad (y : Int) : Int = div_int 10 (sub_int y 3)\n";
    let library = Library::new("L", text, &["lbad"], &[]);
    let main = program(
        "fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. sub_int a b;
  Suc m ↦ λa. let d : Int = lbad a in λb. add_int d (s m (add_int a 4) b) }
fn run (n : Nat) : Int = pass (s n (num n)) n",
    )
    .replace(
        "\nimport Capability.Console",
        "\nimport L (lbad)\nimport Capability.Console",
    );
    // For `ken run` the library is a module.
    let [folder, source] = [&[][..], &[("L", text)]].map(Folder::new);
    for folder in [&folder, &source] {
        folder.write("main.ken", &main);
    }
    let output = folder
        .ken()
        .arg("--import-library")
        .arg(library.companion_path())
        .arg(&library.hash)
        .args(["main.ken", "out"].map(|name| folder.path(name)))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    is_refused("a library", &output);
    assert_eq!(interpreted(&source.path("main.ken"), 3), None);
}

/// A recursion runs to its end in front of the answer, seen and through a local function.
/// With all arguments as parameters the work would double at each level: 24 levels took
/// two seconds, and 22 half a second.
#[test]
fn work_in_front_of_the_answer_is_not_done_again() {
    for (name, functions, two) in [
        (
            "seen",
            "fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. add_int a b;
  Suc m ↦ λa. let g = s m a in let t : Int = sub_int (g 1) (g 0) in λb. add_int t b }
fn run (n : Nat) : Int = s n 1 1",
            2,
        ),
        (
            "through a local function",
            "fn up (n : Nat) (y : Int) : Int = match n { Zero ↦ y; Suc m ↦ up m (add_int y 1) }
fn twice (n : Nat) (y : Int) : Int = up n (up n y)
fn s (n : Nat) : Int → Int → Int = match n { Zero ↦ λa. λb. add_int a b;
  Suc m ↦ λa. let g : Int → Int = λy. twice m y in
    let t : Int = sub_int (g a) (g 0) in λb. add_int t (s m a b) }
fn run (n : Nat) : Int = s n 1 1",
            4,
        ),
    ] {
        refuses(name, functions, &[(2, Some(two))]);
    }
}
