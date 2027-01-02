//! RT-NATIVE-LOOP-OVER-BLOCKS-OF-DD: a function that is chosen while the program runs, and holds
//! a `match` or a call, can be handed to a fold over a tree. An arm that no run reaches may hold
//! a loop.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` §2; Architect evt_5nvs1v4m80hyw.
//!
//! **Promise classes.** That both lanes end and write alike is a durable invariant. The statuses
//! are normative compatibility vectors.
//!
//! **MEASURED:** how both lanes end for 0 to 3 operands, and what they write. **CLAIMED:** the
//! body of a function literal is lowered in the unit that the planner gave it, wherever a part of
//! it may stand in no other, and a unit that ends in a trap settles only joins of its own.
//! **THE GAP:** no program here has a function without a closing check lower such a body in place.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

#[path = "support/native_library.rs"]
mod native_library;

use native_library::*;
use std::process::{Command, Stdio};

const HEAD: &str = "program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.System.Buffer (BufferHandle)
import Capability.System.IO (writeNextBytes)

fn count (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int 1 (int_of m) }
data T = Leaf Int | Node (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 3) (row m) }
fn sum (f : Int → Int) (t : T) : Int = match t { Leaf k ↦ f k; Node c ↦ match c {
  Nil ↦ 4; Cons p _ ↦ (recursive result for p) } }
fn sum_two (f : Int → Int → Int) (t : T) : Int = match t { Leaf k ↦ f k 1; Node c ↦ match c {
  Nil ↦ 2; Cons p _ ↦ (recursive result for p) } }
fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))
";

/// What a program ends with if it divides by zero.
const FAULT: i32 = -1;

/// Both lanes end with `ends` for 0 to 3 operands, and write `text` once for each operand.
#[track_caller]
fn runs(functions: &str, body: &str, ends: [i32; 4], text: &str) {
    let folder = Folder::with_catalog(&[]);
    let source = format!(
        "{HEAD}{functions}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input {{ MkProcessInput words _ _ ↦ {body} }}
"
    );
    folder.write("main.ken", &source);
    let mut build = folder.ken();
    build.args(["main.ken", "out"].map(|name| folder.path(name)));
    build.arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE));
    let built = build.output().unwrap();
    let error = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{}: {error}{source}", built.status);
    for (count, end) in ends.into_iter().enumerate() {
        let operands = vec!["w"; count];
        let mut source = Command::new(env!("CARGO_BIN_EXE_ken"));
        source.arg("run").arg(folder.path("main.ken")).arg("--");
        let source = source.args(&operands).stdin(Stdio::null()).output();
        for (lane, run, fault) in [
            ("ken run", source.unwrap(), 101),
            ("native", folder.run(&operands), 1),
        ] {
            let error = String::from_utf8_lossy(&run.stderr);
            let expected = if end == FAULT { fault } else { end };
            let status = run.status.code();
            assert_eq!(status, Some(expected), "{lane}, {count}: {error}");
            let output = String::from_utf8_lossy(&run.stdout);
            assert_eq!(output, text.repeat(count), "{lane}, {count}: {error}");
        }
    }
}

/// `n` is the number of operands in `answer`.
#[track_caller]
fn answers(functions: &str, answer: &str, ends: [i32; 4]) {
    let functions = format!("{functions}\nfn act (n : Nat) : Int = {answer}");
    runs(
        &functions,
        "leave (add_int 20 (act (count words)))",
        ends,
        "",
    );
}

/// AC-1. The function's `match` has a join, which only the function's own unit has.
#[test]
fn a_match_in_the_chosen_function() {
    answers(
        "fn chosen (n : Nat) : Int → Int = match n { Zero ↦ λx. x;
  Suc _ ↦ λx. match leq_int x 1 { True ↦ add_int x 2; False ↦ 7 } }",
        "sum (chosen n) (Node (row n))",
        [24, 27, 27, 27],
    );
    answers(
        "",
        "let i : Int = int_of n in sum_two (match leq_int i 0 {
  True ↦ λa. let w : Int = match leq_int a 1 { True ↦ 5; False ↦ 4 } in λb. add_int b w;
  False ↦ λa b. a }) (Node (Cons T (Leaf i) (Nil T)))",
        [26, 21, 22, 23],
    );
}

/// AC-1. A call of a declaration has its target in the unit that it stands in.
#[test]
fn a_call_in_the_chosen_function() {
    answers(
        "fn four (a : Int) (k : Nat) : Int = match k {
  Zero ↦ match leq_int a 1 { True ↦ 5; False ↦ 4 }; Suc j ↦ four a j }",
        "let i : Int = int_of n in sum_two (match leq_int i 0 {
  True ↦ λa. let w : Int = four a (Suc Zero) in λb. add_int b w;
  False ↦ λa b. a }) (Node (Cons T (Leaf i) (Nil T)))",
        [26, 21, 22, 23],
    );
}

/// The chosen function calls another chosen one.
#[test]
fn a_chosen_function_in_the_chosen_function() {
    answers(
        "fn other (n : Nat) : Int → Int = match n { Zero ↦ λx. x; Suc m ↦ match m {
  Zero ↦ λx. add_int x 1; Suc _ ↦ λx. sub_int 9 x } }
fn chosen (g : Int → Int) (n : Nat) : Int → Int = match n { Zero ↦ λx. g x;
  Suc _ ↦ λx. match leq_int x 1 { True ↦ g x; False ↦ add_int 7 (g x) } }",
        "sum (chosen (other n) n) (Node (row n))",
        [24, 31, 33, 33],
    );
}

/// The fold matches on what it hands to the function, and a fault stays where it is.
#[test]
fn what_the_function_gets_and_where_it_faults() {
    answers(
        "data P = MkP Int Int
fn pairs (f : P → Int) (t : T) : Int = match t { Leaf k ↦ f (MkP k 5); Node c ↦ match c {
  Nil ↦ 4; Cons p _ ↦ (recursive result for p) } }
fn chosen (n : Nat) : P → Int = match n { Zero ↦ λp. match p { MkP a b ↦ a };
  Suc _ ↦ λp. match p { MkP a b ↦ add_int a b } }",
        "pairs (chosen n) (Node (row n))",
        [24, 28, 28, 28],
    );
    answers(
        "fn quotients (f : Int → Int) (t : T) : Int = match t {
  Leaf k ↦ f (div_int 12 (sub_int k 2)); Node c ↦ match c {
    Nil ↦ 4; Cons p _ ↦ (recursive result for p) } }
fn chosen (n : Nat) : Int → Int = match n { Zero ↦ λx. x;
  Suc m ↦ λx. match leq_int x 1 { True ↦ 1; False ↦ div_int x (sub_int 2 (int_of m)) } }",
        "quotients (chosen n) (Node (row n))",
        [24, 26, 32, FAULT],
    );
}

/// Nothing builds `ToFile`, so its arm ends in a trap. The loop of `writeNextBytes` has a unit
/// of its own, which stands in that arm, and the arm's own function has joins before the trap.
#[test]
fn a_loop_in_an_arm_that_no_run_reaches() {
    runs(
        "data Writer = ToStdout | ToFile BufferHandle (Resource ResourceKind.FsHandle)
proc give (to : Writer) (text : Bytes) : HostIO FullAccess Int visits [FS, Console] = match to {
  ToStdout ↦ host_bind FullAccess (Result IOError Unit) Int
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λ_. host_pure FullAccess Int 1);
  ToFile buffer file ↦ host_bind FullAccess (Result ResourceError Unit) Int
    (writeNextBytes FullAccess file buffer text)
    (λwritten. host_pure FullAccess Int (match written { Err _ ↦ 2; Ok _ ↦ 3 })) }
proc each (words : List Bytes) (to : Writer) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  match words { Nil ↦ host_pure FullAccess Int n;
    Cons w rest ↦ host_bind FullAccess Int Int (give to w) (λk. each rest to (add_int n k)) }",
        "host_bind FullAccess Int ExitCode (each words ToStdout 1) leave",
        [1, 2, 3, 4],
        "w",
    );
}
