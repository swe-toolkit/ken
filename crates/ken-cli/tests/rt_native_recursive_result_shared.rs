//! RT-NATIVE-RECURSIVE-RESULT-SHARED: a recursive result (`recursive result for x`) that
//! an arm reads more than once is computed once per level in a native program, as it is
//! in the interpreter.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §3.3; Architect evt_5mpvtbc1ft7qp.
//!
//! **Promise classes.** That both lanes agree at a depth where doubled work does not end
//! is a durable invariant. Each status is a normative compatibility vector: what the
//! interpreter answers.
//!
//! **MEASURED:** the exit status of both lanes. A native program may use [`SECONDS`] of
//! processor time and the nodes of `PROFILE`; one that doubles its work at 30 levels needs
//! about a thousand million calls. **CLAIMED:** a result that one run can read more than
//! once is computed once: at the start of the arm, or, if it can fault, where every run
//! reads it. **THE GAP:** four kinds still run once per use: a child of a pair that holds
//! two children, a container that is matched twice, a pair that is answered for a child in
//! a pair, and a result that can fault and is read twice under a call, but not in every
//! run.
#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The slowest of these programs uses a few milliseconds.
const SECONDS: libc::rlim_t = 10;

/// `answer` of the length of the first argument, below 200, is the exit status.
const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ match arguments {
    Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
    Cons text _ ↦ host_pure FullAccess ExitCode
      (ExitCode.Failure (int_to_uint8_raw (mod_int (answer (bytes_length text)) (200 : Int)))) } }
"#;

const HEAD: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc l ↦ Suc (plus l b) }

const five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))

const thirty : Nat = plus five (plus five (plus five (plus five (plus five five))))
"#;

/// A chain of trees with one child each.
const ROSE: &str = r#"
data Rose = Node Int (List Rose)

fn deep (left : Nat) (n : Int) (t : Rose) : Rose =
  match left { Zero ↦ t; Suc less ↦ deep less n (Node n (Cons Rose t (Nil Rose))) }

fn chain (levels : Nat) (n : Int) : Rose = deep levels n (Node n (Nil Rose))
"#;

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Built {
    fn new(program: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, program).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{error}{program}");
        Self { directory, source }
    }

    /// How `ken run` and the native program end. A program that uses up its time ends by
    /// a signal, so without a status.
    fn ends(&self, arguments: &[&str]) -> [Option<i32>; 2] {
        let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreted.arg("run").arg(&self.source).arg("--");
        let mut native = Command::new(self.directory.path().join("artifact/ken-starter"));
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
        [interpreted, native].map(|mut command| {
            let output = command.args(arguments).output().unwrap();
            output.status.code()
        })
    }
}

/// Both lanes answer `expected` for an argument of three letters.
#[track_caller]
fn answers(name: &str, definitions: &str, expected: i32) {
    let built = Built::new(&format!("{HEAD}{definitions}\n{MAIN}"));
    assert_eq!(built.ends(&["abc"]), [Some(expected); 2], "{name}");
}

/// `total`, whose arm for a tree with children is `arm`, of a chain of trees.
fn total_of(levels: &str, arm: &str) -> String {
    format!(
        "{ROSE}
fn total (t : Rose) : Int = match t {{ Node x kids ↦ match kids {{
  Nil ↦ x;
  Cons k rest ↦ {arm} }} }}

fn answer (n : Int) : Int = total (chain {levels} n)"
    )
}

/// AC-1. The profile has 65,536 nodes, and doubled work needs more at 14 levels.
#[test]
fn a_helper_that_reads_a_result_twice_fits_the_profile_at_every_depth() {
    let program = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }

fn size (xs : List Unit) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ rest ↦ add_int (1 : Int) (size rest) }

data Out = MkOut (List Unit) (List Unit)

const none : Out = MkOut (Nil Unit) (Nil Unit)

fn first (o : Out) : List Unit = match o { MkOut a _ ↦ a }

fn second (o : Out) : List Unit = match o { MkOut _ b ↦ b }

fn keep (x : Unit) (o : Out) : Out = MkOut (Cons Unit x (first o)) (second o)

data Rose = Leaf | Node (List Rose)

fn leaves (xs : List Unit) : List Rose =
  match xs { Nil ↦ Nil Rose; Cons _ rest ↦ Cons Rose Leaf (leaves rest) }

fn tree (xs : List Unit) : Rose = match xs { Nil ↦ Leaf; Cons _ _ ↦ Node (leaves xs) }

fn count (r : Rose) : Out = match r {
  Leaf ↦ none;
  Node members ↦ match members {
    Nil ↦ none;
    Cons _ rest ↦ keep MkUnit (recursive result for rest) } }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ match count (tree (units arguments)) { MkOut a b ↦
    host_pure FullAccess ExitCode (ExitCode.Failure
      (int_to_uint8_raw (add_int (20 : Int) (add_int (size a) (mul_int (10 : Int) (size b)))))) } }
"#;
    let built = Built::new(program);
    for depth in [0, 1, 19] {
        let expected = Some(20 + i32::try_from(depth).unwrap());
        assert_eq!(
            built.ends(&vec!["a"; depth]),
            [expected; 2],
            "depth {depth}"
        );
    }
}

/// AC-1a, and what else reads a result twice.
#[test]
fn a_result_that_is_read_twice_is_computed_once_per_level() {
    let step = "let down : Int = recursive result for k in
    let g : Int → Int = λy. match leq_int y (100 : Int) {
      True ↦ mod_int (add_int down (mul_int y (add_int x y))) (1000 : Int);
      False ↦ mod_int (add_int y down) (1000 : Int) } in
    mod_int (add_int (g x) (g (add_int x (1 : Int)))) (1000 : Int)";
    let lets = "let u : Int = recursive result for k in let v : Int = recursive result for k in
    mod_int (add_int u v) (1000 : Int)";
    let decides = "match leq_int (recursive result for k) (500 : Int) {
      True ↦ mod_int (add_int (recursive result for k) x) (1000 : Int);
      False ↦ mod_int (mul_int (recursive result for k) (3 : Int)) (1000 : Int) }";
    for (name, arm, expected) in [
        ("a local function called twice", step, 130),
        ("two lets", lets, 72),
        ("a decision and both its arms", decides, 93),
    ] {
        answers(name, &total_of("thirty", arm), expected);
    }
}

/// AC-1a. `g` is called twice and reads the result in one arm only.
#[test]
fn a_result_that_one_arm_of_a_function_reads_is_computed_once_at_most() {
    for (name, limit, expected) in [("each call takes the arm", 100, 155), ("none does", 0, 21)] {
        let g = format!(
            "fn g (y : Int) (r : Int) : Int = match leq_int y ({limit} : Int) {{
  True ↦ mod_int (add_int r (mul_int y (3 : Int))) (1000 : Int);
  False ↦ mod_int (add_int y (7 : Int)) (1000 : Int) }}\n"
        );
        let arm = "mod_int (add_int (g x (recursive result for k))
      (g (add_int x (1 : Int)) (recursive result for k))) (1000 : Int)";
        answers(name, &format!("{g}{}", total_of("thirty", arm)), expected);
    }
}

/// The answer is a list or a pair, the child stands in a pair, and an arm has the results
/// of two children.
#[test]
fn results_of_other_shapes_are_computed_once_per_level() {
    let pair = format!(
        "{ROSE}
fn both (t : Rose) : (_ : Int) × Int = match t {{ Node x kids ↦ match kids {{
  Nil ↦ (x, x);
  Cons k rest ↦
    (mod_int (add_int (recursive result for k).1 (recursive result for k).2) (1000 : Int),
     mod_int (add_int (recursive result for k).1 (1 : Int)) (1000 : Int)) }} }}

fn answer (n : Int) : Int = add_int (both (chain thirty n)).1 (both (chain thirty n)).2"
    );
    let list = format!(
        "{ROSE}
fn sum (xs : List Int) : Int =
  match xs {{ Nil ↦ (0 : Int); Cons x rest ↦ mod_int (add_int x (sum rest)) (1000 : Int) }}

fn tail (xs : List Int) : List Int = match xs {{ Nil ↦ Nil Int; Cons _ rest ↦ rest }}

fn cells (t : Rose) : List Int = match t {{ Node x kids ↦ match kids {{
  Nil ↦ Cons Int x (Nil Int);
  Cons k rest ↦ Cons Int (add_int (sum (recursive result for k)) (1 : Int))
    (tail (recursive result for k)) }} }}

fn answer (n : Int) : Int = sum (cells (chain thirty n))"
    );
    let child_in_a_pair = "
data Rose = Leaf Int | Node (List ((_ : Int) × Rose))

fn deep (left : Nat) (t : Rose) : Rose = match left {
  Zero ↦ t;
  Suc less ↦ deep less (Node (Cons ((_ : Int) × Rose) (5, t) (Nil ((_ : Int) × Rose)))) }

fn total (t : Rose) : Int = match t { Leaf k ↦ k; Node c ↦ match c {
  Nil ↦ 0;
  Cons p more ↦ mod_int (add_int (mul_int (recursive result for p) 3)
    (add_int (recursive result for p) 1)) 1000 } }

fn answer (n : Int) : Int = total (deep thirty (Leaf n))";
    let child_and_rest = total_of(
        "thirty",
        "mod_int (add_int (mul_int (recursive result for k) (recursive result for rest))
      (add_int (recursive result for rest) (recursive result for k))) (1000 : Int)",
    )
    .replace(
        "(Cons Rose t (Nil Rose))",
        "(Cons Rose t (Cons Rose (Node n (Nil Rose)) (Nil Rose)))",
    );
    for (name, program, expected) in [
        ("a pair", &pair[..], 42),
        ("a list", &list, 33),
        ("a child in a pair", child_in_a_pair, 53),
        ("a child and the rest", &child_and_rest, 103),
    ] {
        answers(name, program, expected);
    }
}

/// Here one variable holds the results of several children, and native code has no value
/// for them together. The programs build as before, with one call for each read.
#[test]
fn results_of_several_children_in_one_variable_are_read_as_before() {
    let two = |read: &str| {
        format!(
            "
data Two = Tip Int | Fork (List ((_ : Two) × Two))

fn grow (left : Nat) (n : Int) (t : Two) : Two = match left {{
  Zero ↦ t;
  Suc less ↦ grow less n (Fork (Cons ((_ : Two) × Two) (t, Tip n) (Nil ((_ : Two) × Two)))) }}

fn total (t : Two) : Int = match t {{ Tip k ↦ k; Fork c ↦ match c {{
  Nil ↦ 0;
  Cons p more ↦ mod_int {read} 1000 }} }}

fn answer (n : Int) : Int = total (grow five n (Tip n))"
        )
    };
    let each = two("(add_int (recursive result for p).1 (recursive result for p).2)");
    let first_twice = two("(add_int (recursive result for p).1
      (add_int (recursive result for p).1 (recursive result for p).2))");
    let matched_twice = format!(
        "{ROSE}
fn total (t : Rose) : Int = match t {{ Node x kids ↦ mod_int (add_int
  (match kids {{ Nil ↦ x; Cons k _ ↦ recursive result for k }})
  (match kids {{ Nil ↦ 1; Cons k _ ↦ recursive result for k }})) (1000 : Int) }}

fn answer (n : Int) : Int = total (chain five n)"
    );
    let first = "match rest { Nil ↦ 0; Cons b _ ↦ recursive result for b }";
    let rest_matched_twice = total_of(
        "five",
        &format!("mod_int (add_int (recursive result for k) (add_int ({first}) ({first}))) 1000"),
    );
    for (name, program, expected) in [
        ("two children in a pair", &each, 18),
        ("the first of them twice", &first_twice, 189),
        ("the list of children matched twice", &matched_twice, 128),
        ("the rest of the list matched twice", &rest_matched_twice, 3),
    ] {
        answers(name, program, expected);
    }
}

/// By `42 §3.3` a result is evaluated where it is read, so one that only the other arm
/// reads twice is not computed, and neither is its fault seen. The leaf divides by its
/// number less three.
#[test]
fn a_result_that_only_an_arm_not_taken_reads_twice_is_not_computed() {
    let fold = |arm: &str| {
        format!(
            "{ROSE}
fn total (t : Rose) : Int = match t {{ Node x kids ↦ match kids {{
  Nil ↦ div_int (12 : Int) x;
  Cons k rest ↦ {arm} }} }}

fn answer (n : Int) : Int = total (deep five n (Node (sub_int n (3 : Int)) (Nil Rose)))"
        )
    };
    let twice = "add_int (recursive result for k) (recursive result for k)";
    let not_taken = format!("match leq_int x (100 : Int) {{ True ↦ x; False ↦ {twice} }}");
    // The second program binds the result itself, and the leaf can fault.
    let bound = "let r : Int = recursive result for k in add_int r r";
    // The interpreter ends a fault with 101, and a native program with 1.
    let fault = [Some(101), Some(1)];
    for (name, arm, expected, by_zero) in [
        (
            "in an arm that is not taken",
            &not_taken[..],
            4,
            [Some(3); 2],
        ),
        ("where it is read", twice, 184, fault),
        ("through a let", bound, 184, fault),
    ] {
        let built = Built::new(&format!("{HEAD}{}\n{MAIN}", fold(arm)));
        assert_eq!(built.ends(&["abcd"]), [Some(expected); 2], "{name}");
        assert_eq!(built.ends(&["abc"]), by_zero, "{name}: a division by zero");
    }
}
