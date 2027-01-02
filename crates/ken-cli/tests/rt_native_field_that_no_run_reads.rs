//! LANG-NATIVE-RECURSION-ANSWERS-DATA-WITH-A-FUNCTION: a program builds natively although a
//! recursion answers data with a function in it, if no run reads the function.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` section 2: unread work may be left out if
//! it cannot fault; `spec/40-runtime/47-erasure-runtime-ir.md` section 1; Architect
//! `evt_5zcv50hmr9yeh`.
//!
//! **Promise classes.** Durable invariants: that these programs build, and that they end or
//! fault as `ken run` does. The refusal is a transition sentinel: a build that stores such a
//! function, or computes it again, turns it into a row that builds.
//!
//! **MEASURED:** how both lanes end for some numbers of operands, with which the program
//! computes. **CLAIMED:** what is left out is never read, and no fault goes with it.
//! **GAP:** the listed forms. That nothing is stored for the field is not observed. A
//! function in a pair, and one in a field whose type is a parameter, are not left out.

#![cfg(target_os = "linux")]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::PROFILE;
use std::path::Path;
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// What the rows share. `fails 3` divides by zero, and no other number of operands does.
const SHARED: &str = "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)
fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
fn size (xs : List Nat) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (size r) }
theorem same (n : Nat) : Equal Nat n n = Refl
fn fails (n : Nat) : Int = div_int 60 (sub_int (num n) 3)
";

/// A program ends with 50 and what `run` answers for the number of its operands.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [FS] =
  match input { MkProcessInput words _ _ ↦
    host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 50 (run (count words))))) }
";

struct Build {
    folder: tempfile::TempDir,
    output: Output,
}

fn build(program: &str) -> Build {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = folder.path().join("program.ken");
    std::fs::write(&source, program).unwrap();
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

/// The program builds, and both lanes end so with 0, 1, 2 and so on operands: with 50 and
/// these numbers, or `None` for a division by zero.
#[track_caller]
fn ends(name: &str, functions: &str, answers: &[Option<i32>]) {
    program_ends(name, &format!("{SHARED}{functions}{MAIN}"), answers);
}

#[track_caller]
fn program_ends(name: &str, program: &str, answers: &[Option<i32>]) {
    let Build { folder, output } = build(program);
    assert!(output.status.success(), "{name}: {output:?}");
    for (operands, answer) in answers.iter().enumerate() {
        let expected = answer.map(|answer| (String::new(), 50 + answer));
        assert_eq!(
            [
                native(&folder.path().join("artifact/ken-starter"), operands),
                interpreted(&folder.path().join("program.ken"), operands),
            ],
            [expected.clone(), expected],
            "{name}, {operands} operands: native, then interpreter"
        );
    }
}

/// `built n n` is a list of `n` numbers with a function beside it: `first`, and in each turn
/// `next`, which may use the function `g` of the turn before.
fn built(first: &str, next: &str) -> String {
    format!(
        "data Run (n : Nat) : Type where {{ MkRun : List Nat → (Nat → Int) → Run n }}
fn len (n : Nat) (r : Run n) : Nat = match r {{ MkRun xs _ ↦ size xs }}
fn built (k : Nat) (n : Nat) : Run n = match k {{
  Zero ↦ MkRun n (Nil Nat) ({first});
  Suc j ↦ match built j n {{ MkRun xs g ↦ MkRun n (Cons Nat k xs) ({next}) }} }}
"
    )
}

const LENGTH: &str = "fn run (n : Nat) : Int = num (len n (built n n))";

/// AC-1. The function answers data, or a number.
#[test]
fn a_recursion_that_answers_data_with_a_function() {
    ends(
        "into data",
        "data Pf (p : Nat) : Type where { MkPf : Equal Nat p p → Pf p }
data Run (n : Nat) : Type where { MkRun : List Nat → ((p : Nat) → Pf p) → Run n }
fn len (n : Nat) (r : Run n) : Nat = match r { MkRun xs _ ↦ size xs }
fn built (k : Nat) (n : Nat) : Run n = match k {
  Zero ↦ MkRun n (Nil Nat) (λp. MkPf p (same p));
  Suc j ↦ match built j n { MkRun xs g ↦ MkRun n (Cons Nat k xs) (λp. g p) } }
fn run (n : Nat) : Int = num (len n (built n n))",
        &[Some(0), Some(1), Some(2), Some(3)],
    );
    ends(
        "into a number",
        &(built("num", "λp. add_int 1 (g p)") + LENGTH),
        &[Some(0), Some(1), Some(2), Some(3)],
    );
}

/// What a program does with the function without reading it: it goes on into other data, is
/// chosen by a match, or is handed through a loop.
#[test]
fn a_function_that_is_only_handed_on_is_not_read() {
    for (name, functions, answers) in [
        (
            "into other data",
            built("num", "λp. g p")
                + "data Two : Type where { MkTwo : Nat → (Nat → Int) → Two }
fn two (k : Nat) (n : Nat) : Two = match k {
  Zero ↦ match built n n { MkRun xs g ↦ MkTwo (size xs) g };
  Suc j ↦ match two j n { MkTwo a g ↦ MkTwo (Suc a) (λp. g p) } }
fn run (n : Nat) : Int = match two n n { MkTwo a _ ↦ num a }",
            [0, 2, 4],
        ),
        (
            "chosen",
            built("num", "match j { Zero ↦ g; Suc _ ↦ λp. add_int 1 (g p) }") + LENGTH,
            [0, 1, 2],
        ),
        // `again` is compiled only in a form that takes the fields apart.
        (
            "handed through a loop",
            "data Two = MkTwo (Nat → Int) (List Nat) Int (Nat → Int)
fn again (k : Nat) (t : Two) : Two = match k {
  Zero ↦ t;
  Suc j ↦ match t { MkTwo f xs z g ↦
    again j (MkTwo f (Cons Nat k xs) (add_int z (f k)) (λp. g (Suc p))) } }
fn run (n : Nat) : Int = match again n (MkTwo num (Nil Nat) 7 num) {
  MkTwo _ xs z _ ↦ add_int z (num (size xs)) }"
                .to_string(),
            [7, 9, 12],
        ),
    ] {
        ends(name, &functions, &answers.map(Some));
    }
}

/// The data is used twice, a function that nobody calls reads the field, or a proof speaks
/// of it.
#[test]
fn what_else_does_not_read_the_field() {
    for (name, functions, answers) in [
        (
            "used twice",
            built("num", "λp. add_int 1 (g p)")
                + "fn run (n : Nat) : Int =
  let r : Run n = built n n in add_int (num (len n r)) (num (len n r))",
            [0, 2, 4],
        ),
        (
            "read by what nobody calls",
            built("num", "λp. add_int 1 (g p)")
                + "fn get (n : Nat) (r : Run n) : Int = match r { MkRun _ g ↦ g n }\n"
                + LENGTH,
            [0, 1, 2],
        ),
        (
            "in a proof",
            "data Run : Type where { MkRun : (f : Nat → Nat) → Equal Nat (f Zero) Zero → Nat → Run }
fn built (k : Nat) : Run = match k {
  Zero ↦ MkRun (λx. x) (same Zero) Zero;
  Suc j ↦ match built j { MkRun f e a ↦ MkRun (λx. f x) e (Suc a) } }
fn run (n : Nat) : Int = match built n { MkRun _ _ a ↦ num a }"
                .to_string(),
            [0, 1, 2],
        ),
    ] {
        ends(name, &functions, &answers.map(Some));
    }
}

/// The run makes a list of data with two functions, and calls only the first. That one is
/// stored as data (LANG-NATIVE-FUNCTIONS-IN-A-LIST-MADE-AT-RUN-TIME). The other uses one that
/// stands in the same place, so it cannot be stored, and builds only as it is left out. In the
/// second program a number of it is divided in front of the data.
///
/// SOURCE: `spec/40-runtime/42-evaluation.md` §2, `spec/40-runtime/47-erasure-runtime-ir.md`
/// §1. Promise class: durable invariant.
#[test]
fn a_function_beside_one_that_is_stored() {
    let list = |name, divided: &str, answers: [Option<i32>; 4]| {
        let functions = format!(
            "data Out = MkOut Int (Int → Int) (Nat → Int)
fn outs (n : Nat) (d : Int) : List Out = match n {{ Zero ↦ Nil Out;
  Suc m ↦ Cons Out (let q : Int = {divided} in MkOut 1 (λt. add_int t d)
    (λp. match outs m d {{ Nil ↦ q; Cons (MkOut _ _ g) _ ↦ g p }})) (outs m (add_int d 1)) }}
fn every (os : List Out) (s : Int) : Int = match os {{
  Nil ↦ s; Cons (MkOut k f _) r ↦ every r (add_int k (f s)) }}
fn run (n : Nat) : Int = every (outs n 5) 2"
        );
        ends(name, &functions, &answers);
    };
    let answers = [Some(2), Some(8), Some(15), Some(23)];
    list("a number", "add_int d 1", answers);
    let answers = [Some(2), Some(8), None, None];
    list("divided", "div_int 20 (sub_int d 6)", answers);
}

/// Data in a container. The fold over it takes the evidence of the container apart, which has
/// the function once more: a call there is a read of the field.
///
/// SOURCE: `spec/40-runtime/47-erasure-runtime-ir.md` §1, `spec/10-kernel/14-inductive.md`
/// §3.2. Promise class: durable invariant.
#[test]
fn a_function_in_a_container_is_read_by_a_fold() {
    let run = "fn run (n : Nat) : Int = sum (tree n)";
    let called = "data Bag a = Empty (Int → Int) | Put a (Bag a)
data T = Leaf Int | Node (Bag T)
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Empty f ↦ f 4;
  Put p more ↦ add_int (recursive result for p) (recursive result for more) } }
fn tree (n : Nat) : T = match n { Zero ↦ Leaf 1;
  Suc _ ↦ Node (Empty T (λx. add_int x 1)) }
";
    let answers = [Some(1), Some(5), Some(5)];
    ends("called", &format!("{called}{run}"), &answers);
    let not_read = "data Bag a = Empty Int (Int → Int) | Put a (Bag a)
data T = Leaf Int | Node (Bag T)
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Empty i _ ↦ i;
  Put p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }
fn tree (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc k ↦ Node (match k {
  Zero ↦ Empty T 5 (λx. add_int x 1);
  Suc j ↦ Put T (tree j) (Empty T 7 (λx. mul_int x 5)) }) }
";
    let answers = [Some(1), Some(5), Some(15), Some(19)];
    ends("not read", &format!("{not_read}{run}"), &answers);
}

/// The run chooses a function, and one of the two divides first. The choice is bound in front
/// of the data, and nothing else uses it. Without the field nobody would, and native code can
/// keep no function for its fault alone. In the second program such a binding keeps the field
/// of `Sh`, and another function binds a `Sh` that only the field of `Box` uses.
///
/// SOURCE: `spec/40-runtime/42-evaluation.md` §2, `spec/40-runtime/47-erasure-runtime-ir.md`
/// §1. Promise class: durable invariant.
#[test]
fn a_bound_choice_that_only_the_field_uses() {
    let boxes = "data Box = MkBox (Int → Int) Int
fn pick (n : Nat) (a : Int) : Int → Int = match n {
  Zero ↦ (let v : Int = div_int 100 a in λb. add_int v b); Suc _ ↦ λb. add_int a b }
fn idle (f : Int → Box) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Box = f x in 7); Suc m ↦ idle f x m }
";
    let run = "fn run (n : Nat) : Int = idle (λa. MkBox (pick n a) 1) (num n) n";
    let answers = [None, Some(7), Some(7)];
    ends("one binding", &format!("{boxes}{run}"), &answers);
    let shapes = "data Sh = A (Int → Int) Int | B Int
fn shape (n : Nat) (a : Int) : Sh = match n {
  Zero ↦ (let v : Int = div_int 100 a in A (λb. add_int v b) 1); Suc _ ↦ B 2 }
fn of (s : Sh) (b : Int) : Int = match s { A f _ ↦ f b; B k ↦ k }
fn idle_shape (f : Int → Sh) (x : Int) (n : Nat) : Int =
  match n { Zero ↦ (let h : Sh = f x in 7); Suc m ↦ idle_shape f x m }
fn run (n : Nat) : Int =
  add_int (idle (λa. let p : Sh = shape n a in MkBox (λb. of p b) 1) (num n) n)
    (idle_shape (λa. A (pick n a) 1) (num n) n)";
    let answers = [None, Some(14), Some(14)];
    ends("two bindings", &format!("{boxes}{shapes}"), &answers);
}

/// A pattern inside the pattern of the data: the function is then bound in the arms of the
/// inner match, after the fields of that.
#[test]
fn a_field_beside_a_nested_pattern_is_not_read() {
    let answer = "fn run (n : Nat) : Int = match built n n {
  MkRun (Cons x r) _ ↦ num x; MkRun xs _ ↦ add_int 5 (num (size xs)) }";
    let answers = [Some(5), Some(1), Some(2)];
    ends("read", &(built("num", "λp. g p") + answer), &answers);
    ends(
        "filled",
        &format!(
            "data Run (n : Nat) : Type where {{ MkRun : List Nat → (Nat → Int) → Run n }}
fn len (n : Nat) (r : Run n) : Nat = match r {{ MkRun xs _ ↦ size xs }}
fn built (k : Nat) (n : Nat) : Run n = match k {{
  Zero ↦ MkRun n (Nil Nat) num;
  Suc j ↦ match built j n {{
    MkRun (Cons x r) g ↦ MkRun n (Cons Nat x (Cons Nat k r)) (λp. g p);
    MkRun xs g ↦ MkRun n (Cons Nat k xs) g }} }}
{LENGTH}"
        ),
        &[Some(0), Some(1), Some(2), Some(3)],
    );
}

/// What native code keeps a record of is left out with the function: the region of a
/// bracket, a call of the function that is compiled, and a result in a list of children.
#[test]
fn what_stands_under_the_function_goes_with_it() {
    ends(
        "a call",
        "data Run (n : Nat) : Type where { MkRun : List Nat → (Nat → Int) → Run n }
fn len (n : Nat) (r : Run n) : Nat = match r { MkRun xs _ ↦ size xs }
fn built (k : Nat) (n : Nat) : Run n = match k {
  Zero ↦ MkRun n (Nil Nat) num;
  Suc j ↦ MkRun n (Cons Nat k (Nil Nat)) (λp. match built j n { MkRun _ g ↦ g p }) }
fn run (n : Nat) : Int = num (len n (built n n))",
        &[Some(0), Some(1), Some(1)],
    );
    ends(
        "a result",
        "data Rose = MkRose Nat (List Rose)
data Box = MkBox Nat (Nat → Nat)
fn grow (k : Nat) : Rose = match k {
  Zero ↦ MkRose Zero (Nil Rose); Suc j ↦ MkRose k (Cons Rose (grow j) (Nil Rose)) }
fn boxed (t : Rose) : Box = match t { MkRose a kids ↦ match kids {
  Nil ↦ MkBox a (λx. x);
  Cons k r ↦ MkBox (Suc a) (λx. match recursive result for k { MkBox b f ↦ f (plus b x) }) } }
fn run (n : Nat) : Int = match boxed (grow n) { MkBox a _ ↦ num a }",
        &[Some(0), Some(2), Some(3)],
    );
}

/// A bracket in the function that is left out, beside one that is run.
#[test]
fn a_bracket_in_the_function_goes_with_it() {
    let program = "program capabilities FS ReadOnly
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, ResourceBracketOk, ResourceBracketBodyError, ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError, withBuffer)
fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (count r) }
fn num (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (num m) }
const Out : Type = Result ResourceError (ResourceBracketResult Int Int)
proc body (v : Int) : HostIO ReadOnly (ResourceBodyResult Int Int) visits [FS] =
  host_pure ReadOnly (ResourceBodyResult Int Int) (ResourceBodyOk Int Int v)
proc buffer (v : Int) : HostIO ReadOnly Out visits [FS] = withBuffer ReadOnly Int Int 8 (λ_. body v)
fn got (o : Out) : Int = match o { Err _ ↦ 3; Ok b ↦ match b {
  ResourceBracketOk v ↦ v; ResourceBracketBodyError e ↦ e; ResourceBracketReleaseError _ ↦ 5;
  ResourceBracketBodyAndReleaseError _ _ ↦ 6 } }
data Act = MkAct Nat (Int → HostIO ReadOnly Out)
fn total (l : List Act) : Int = match l { Nil ↦ 0; Cons a r ↦ match a { MkAct n _ ↦ add_int (num n) (total r) } }
fn later (k : Nat) (l : List Act) : Int = match k { Zero ↦ total l; Suc j ↦ later j l }
proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [FS] =
  match input { MkProcessInput words _ _ ↦
    host_bind ReadOnly Out ExitCode (buffer (num (count words))) (λo.
      host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw (add_int 50 (add_int (got o)
        (later (count words) (Cons Act (MkAct (count words) (λv. withBuffer ReadOnly Int Int 8 (λ_. body v))) (Nil Act)))))))) }
";
    program_ends("a bracket", program, &[Some(0), Some(2), Some(4)]);
}

/// AC-3. Work in front of the function faults for 3 operands as in `ken run`, and work in
/// the function never does.
#[test]
fn work_in_front_of_the_function_keeps_its_fault() {
    let answers = [Some(0), Some(1), Some(2), None, Some(4)];
    let first = "let q : Int = fails n in λp. add_int q (num p)";
    ends("first", &(built(first, "λp. g p") + LENGTH), &answers);
    let recursion = "fn made (k : Nat) (n : Nat) : Nat → Int = match k {
  Zero ↦ let q : Int = fails n in λp. add_int q (num p);
  Suc j ↦ made j n }
";
    let functions = recursion.to_string() + &built("made n n", "λp. g p") + LENGTH;
    ends("in a recursion", &functions, &answers);
    let next = "match j { Zero ↦ g; Suc _ ↦ let q : Int = fails (Suc j) in λp. add_int q (g p) }";
    let answers = [Some(0), Some(1), Some(2), None, None];
    ends("in an arm", &(built("num", next) + LENGTH), &answers);
    let answers = [Some(0), Some(1), Some(2), Some(3)];
    let inside = built("λp. fails n", "λp. g p") + LENGTH;
    ends("in the function", &inside, &answers);
}

/// One reader is enough, also if it is in other data that gets the function.
/// Native code refuses the call of a stored function with the words that it has for one that
/// is missing. That the rule keeps the field is in `a_field_that_a_body_reads_stays`.
#[test]
fn a_field_that_a_run_reads_stays_refused() {
    let second = "data Two : Type where { MkTwo : Nat → (Nat → Int) → Two }
fn two (k : Nat) (n : Nat) : Two = match k {
  Zero ↦ match built n n { MkRun xs g ↦ MkTwo (size xs) g };
  Suc j ↦ match two j n { MkTwo a g ↦ MkTwo (Suc a) (λp. g p) } }
fn run (n : Nat) : Int = match two n n { MkTwo a g ↦ g a }";
    let first = "fn run (n : Nat) : Int = match built n n { MkRun _ g ↦ g n }";
    for (name, run, answer) in [("directly", first, 1), ("in other data", second, 2)] {
        let functions = built("num", "λp. g p") + run;
        let Build { folder, output } = build(&format!("{SHARED}{functions}{MAIN}"));
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && error.contains("Call: callee is not a closure"),
            "{name}: {output:?}"
        );
        let end = interpreted(&folder.path().join("program.ken"), 1);
        assert_eq!(end, Some((String::new(), 50 + answer)), "{name}");
    }
}
