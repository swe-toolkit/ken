//! LANG-NATIVE-A-REFUSED-FORM-HAS-A-WAY-BACK: a definition can get the form that a repair
//! picks, and native code may have no code for it. That shows only when the object is made.
//! Then the program is tried again with the forms from before the repairs: a choice between
//! functions is opened although one of them still computes, a fold stays a fold with its
//! results bound in front, and at last each function is written where it is used.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_29316z17r6te9.
//!
//! **Promise classes.** That both lanes end alike, that no other form loses or moves a fault,
//! and that a refusal comes within a limit of processor time, are durable invariants. Each
//! status is a normative compatibility vector. The refusals are transition sentinels: one
//! retires when native code can hand on a chosen function.
//!
//! **MEASURED:** how both lanes end for 0 to 3 operands, the code and cause of a refusal, and
//! that no program is left of one. **CLAIMED:** a program is refused only if native code has
//! no code for it in any form that keeps its faults, and then for the first reason. **THE
//! GAP:** the forms are tried for the whole program. One that needs one form in one place and
//! another elsewhere is refused.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// For one build or one run.
const SECONDS: libc::rlim_t = 60;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }
";

/// `$answer` is what the program ends with. `ws` are the operands.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput ws _ _ ↦ host_pure FullAccess ExitCode
    (ExitCode.Failure (int_to_uint8_raw ($answer))) }
";

const FAULT: Option<i32> = None;

/// How a program ends with 0, 1, 2 and 3 operands.
type Ends = [Option<i32>; 4];

fn all(statuses: [i32; 4]) -> Ends {
    statuses.map(Some)
}

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    #[track_caller]
    fn of(text: &str) -> Self {
        let (program, output) = Self::tried(text);
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{}: {error}{text}", output.status);
        program
    }

    fn tried(text: &str) -> (Self, Output) {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, format!("{HEAD}{text}")).unwrap();
        let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
        build
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(native_library::PROFILE));
        let output = limited(build);
        (Self { directory, source }, output)
    }

    fn interpreted(&self, operands: usize) -> Output {
        let mut run = Command::new(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(&self.source).arg("--");
        run.args(std::iter::repeat_n("x", operands));
        limited(run)
    }

    fn native(&self, operands: usize) -> Output {
        let mut run = Command::new(self.directory.path().join("artifact/ken-starter"));
        run.args(std::iter::repeat_n("x", operands));
        limited(run)
    }

    #[track_caller]
    fn ends(&self, name: &str, ends: Ends) {
        for (operands, expected) in ends.into_iter().enumerate() {
            let lanes = [self.interpreted(operands), self.native(operands)];
            let said = lanes
                .each_ref()
                .map(|lane| String::from_utf8_lossy(&lane.stderr));
            let faulted = [
                said[0].contains("zero divisor"),
                said[1].contains("ken native trap"),
            ];
            let codes = lanes.each_ref().map(|lane| lane.status.code());
            let wanted = expected.map_or([Some(101), Some(1)], |status| [Some(status); 2]);
            assert_eq!(codes, wanted, "{name}, {operands} operands: {said:?}");
            assert_eq!(
                faulted,
                [expected.is_none(); 2],
                "{name}, {operands}: {said:?}"
            );
            assert_eq!(
                lanes[0].stdout, lanes[1].stdout,
                "{name}, {operands} operands"
            );
        }
    }
}

fn limited(mut command: Command) -> Output {
    let limit = libc::rlimit {
        rlim_cur: SECONDS,
        rlim_max: SECONDS,
    };
    // SAFETY: `setrlimit` may be called between fork and exec.
    unsafe {
        command.pre_exec(move || match libc::setrlimit(libc::RLIMIT_CPU, &limit) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        });
    }
    command.output().unwrap()
}

/// A program of these `functions` that ends with 20 and `act n` for `n` operands.
fn program(functions: &str) -> String {
    format!(
        "{functions}{}",
        MAIN.replace("$answer", "add_int 20 (act (count ws))")
    )
}

#[track_caller]
fn ends(name: &str, functions: &str, statuses: Ends) {
    Program::of(&program(functions)).ends(name, statuses);
}

/// The native build refuses the program with `cause` and leaves nothing, and `ken run` ends
/// with `statuses`.
#[track_caller]
fn refused(name: &str, functions: &str, cause: [&str; 2], statuses: Ends) {
    let (program, output) = Program::tried(&program(functions));
    let said = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{name}: {said}");
    assert!(
        cause.iter().all(|part| said.contains(part)),
        "{name}: {said}"
    );
    assert!(
        !program.directory.path().join("artifact").exists(),
        "{name}"
    );
    for (operands, expected) in statuses.into_iter().enumerate() {
        let run = program.interpreted(operands);
        let status = Some(expected.unwrap_or(101));
        assert_eq!(run.status.code(), status, "{name}, {operands}: {run:?}");
    }
}

const TREE: &str = "
data T = Leaf Int | Node (List T) (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 5) (row m) }
";

/// A function that the operands choose, and a fold that hands it to the next turn.
fn handed_on(chosen: &str, leaf: &str, read: &str) -> String {
    format!(
        "{TREE}
fn chosen (n : Nat) : Int → Int = match n {{ Zero ↦ λx. add_int x 1; Suc _ ↦ λx. {chosen} }}
fn sum (f : Int → Int) (t : T) : Int = match t {{ Leaf k ↦ {leaf}; Node c d ↦ match c {{ Nil ↦ 1;
  Cons p _ ↦ match d {{ Nil ↦ (recursive result for p);
    Cons q r ↦ f (recursive result for {read}) }} }} }}
"
    )
}

/// As functions the fold and the one in its turn would hand on `f`, which is no data. They
/// stay folds, with their results bound in front: none can fault.
#[test]
fn a_fold_that_hands_on_a_chosen_function_builds() {
    let fold = handed_on("mul_int x 2", "k", "r");
    let act = "
fn act (n : Nat) : Int =
  let k : Int = sum (chosen n) (Node (Cons T (Leaf 2) (Nil T)) (row n)) in
  match leq_int k 50 { True ↦ k; False ↦ 50 }
";
    ends("bound", &format!("{fold}{act}"), all([22, 24, 28, 36]));
    // A division in the same definition, but not in the fold.
    let act = "
fn act (n : Nat) : Int = add_int (div_int 60 (add_int 1 (int_of n)))
  (sum (chosen n) (Node (Cons T (Leaf 2) (Nil T)) (row n)))
";
    ends(
        "beside a division",
        &format!("{fold}{act}"),
        all([82, 54, 48, 51]),
    );
}

/// `outer` passes its own parameter on with one of two arguments, which takes a second round
/// over all definitions. Here that is so in each try, and the fold needs the second one.
#[test]
fn another_form_gets_its_own_rounds_for_what_is_passed_on() {
    let fold = handed_on("mul_int x 2", "k", "r");
    let act = "
fn inner (fuel : Nat) (n : Int) (k : Int → Int) : Int = match fuel {
  Zero ↦ k n; Suc m ↦ inner m (add_int n 1) k }
fn outer (fuel : Nat) (n : Int) (l : Int → Int → Int) : Int = match fuel {
  Zero ↦ inner fuel n (l 5); Suc m ↦ add_int (inner fuel n (l 5)) (outer m n l) }
fn act (n : Nat) : Int = add_int
  (sum (chosen n) (Node (Cons T (Leaf 2) (Nil T)) (row n)))
  (outer n (int_of n) (λa b. add_int a (mul_int b 2)))
";
    ends("both", &format!("{fold}{act}"), all([27, 40, 61, 92]));
}

/// The result for `p` faults, and a run with an operand does not read it. In front of the
/// match that fault would be seen, so the fold keeps its first form and is refused.
#[test]
fn a_fold_whose_results_can_fault_stays_refused() {
    let fold = handed_on("div_int 60 x", "f k", "q");
    let act = "
fn act (n : Nat) : Int = sum (chosen n) (Node (Cons T (Leaf 0) (Nil T)) (row n))
";
    let cause = ["error[N0001]", "a closure cannot cross the boundary"];
    refused(
        "fold",
        &format!("{fold}{act}"),
        cause,
        all([21, 25, 25, 25]),
    );
}

const PLUS: &str = "
fn plus (a : Int) (b : Int) : Int = add_int a b
";

/// One of the chosen functions computes between its arguments. The choice is opened in front
/// of that, so it computes at each call: nothing in it can fault.
#[test]
fn a_chosen_function_that_computes_between_its_arguments_builds() {
    let twice = "
fn sum (f : Int → Int → Int) (k : Int) (xs : Nat) : Int =
  match xs { Zero ↦ f k 1; Suc r ↦ add_int (f k 2) (sum f k r) }
fn act (n : Nat) : Int =
  let g : Int → Int → Int = match leq_int (int_of n) 1 { True ↦ plus; False ↦ other } in
  add_int (sum g (int_of n) n) (sum g 4 n)
";
    let computes = "fn other (a : Int) : Int → Int = let v : Int = mul_int a 3 in λb. add_int v b";
    let chooses = "fn other (a : Int) : Int → Int = match leq_int a 2 {
  True ↦ λb. add_int b 5; False ↦ λb. mul_int b 2 }";
    for (name, other, statuses) in [
        ("computes", computes, [26, 36, 84, 118]),
        ("chooses", chooses, [26, 36, 50, 48]),
    ] {
        ends(name, &format!("{PLUS}{other}{twice}"), all(statuses));
    }
    let chooses = chooses.replace("leq_int a 2", "leq_int a 1");
    let full = "
fn full (f : Int → Int → Int) (x : Int) (n : Nat) : Int = match n { Zero ↦ f x 1;
  Suc m ↦ full f x m }
fn act (n : Nat) : Int = let i : Int = int_of n in
  let g : Int → Int → Int = (match leq_int i 1 { True ↦ plus; False ↦ other }) in
";
    for (name, used, statuses) in [
        ("handed on once", "full (λa. g a) i n", [21, 22, 22, 22]),
        (
            "and called",
            "add_int (full g i n) (g i 2)",
            [23, 25, 26, 26],
        ),
    ] {
        ends(
            name,
            &format!("{PLUS}{chooses}{full}  {used}\n"),
            all(statuses),
        );
    }
}

/// The same with a division between the arguments: opened, the choice would compute it at
/// another place.
#[test]
fn a_chosen_function_that_can_fault_between_its_arguments_stays_refused() {
    let functions = "
fn other (a : Int) : Int → Int = let v : Int = div_int 100 (add_int a 1) in λb. add_int v b
fn full (f : Int → Int → Int) (x : Int) (n : Nat) : Int = match n { Zero ↦ f x 1;
  Suc m ↦ full f x m }
fn act (n : Nat) : Int = let i : Int = int_of n in
  let g : Int → Int → Int = (match leq_int i 1 { True ↦ plus; False ↦ other }) in
  add_int (full (λa. g a) i n) (g i 2)
";
    let cause = ["error[N0001]", "a closure cannot cross the boundary"];
    let name = "division";
    refused(
        name,
        &format!("{PLUS}{functions}"),
        cause,
        all([23, 25, 89, 73]),
    );
}

/// A program that no form helps, with another definition that folds over 12 levels. With a
/// result written at each place where it is read, that one doubles with each level. The
/// refusal comes all the same, within [`SECONDS`], and it is the first one.
#[test]
fn a_form_that_grows_too_large_is_given_up() {
    let fold = handed_on("div_int 60 x", "f k", "q");
    let tree = (0..12).fold("(Tip (add_int a 2))".to_owned(), |below, key| {
        let key = key % 3;
        format!("(Fork (add_int a {key}) (Cons K {below} (Nil K)))")
    });
    let deep = format!(
        "
data K = Tip Int | Fork Int (List K)
fn cost (t : K) : ((_ : Int) × Int) = match t {{
  Tip j ↦ ((div_int 60 j, j) : (_ : Int) × Int);
  Fork k c ↦ match c {{ Nil ↦ ((0, k) : (_ : Int) × Int); Cons p more ↦
    ((mod_int (match leq_int k 1 {{ True ↦ (recursive result for p).1;
      False ↦ match leq_int k 2 {{ True ↦ add_int (recursive result for p).1 1;
        False ↦ match leq_int k 3 {{ True ↦ 7;
          False ↦ (recursive result for p).1 }} }} }}) 97, k) : (_ : Int) × Int) }} }}
fn deep (left : Nat) (a : Int) : Int = match left {{ Suc m ↦ deep m a; Zero ↦ (cost {tree}).1 }}
fn act (n : Nat) : Int = add_int (deep n (int_of n))
  (sum (chosen n) (Node (Cons T (Leaf 0) (Nil T)) (row n)))
"
    );
    let cause = ["error[N0001]", "a closure cannot cross the boundary"];
    refused(
        "grows",
        &format!("{fold}{deep}"),
        cause,
        all([55, 32, 32, 32]),
    );
}
