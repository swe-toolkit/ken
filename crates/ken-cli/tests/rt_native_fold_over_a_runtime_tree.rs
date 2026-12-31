//! A fold over a tree whose nodes hold their children in a list or in another
//! container, where the tree is built from the program's input. Each program runs
//! through the interpreter and as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §3.3 (an arm receives a lifted
//! result for each nested argument) and `spec/10-kernel/14-inductive.md` §3.2.
//!
//! Durable invariant for every row that builds. The tests of refused programs,
//! at the end, are transition sentinels instead. MEASURED: both lanes end with
//! the stated exit code, for no argument up to three or five. CLAIMED: the
//! result of a child is the fold of that child, in whichever order the results
//! are read, and the values of a node are still its own after a child ran. THE
//! GAP: each fold is pure; a fold that performs an effect at each node is not
//! built yet.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_pure)

fn len (args : List Bytes) : Nat = match args { Nil ↦ Zero; Cons _ rest ↦ Suc (len rest) }
fn args_of (input : ProcessInput) : List Bytes = match input { MkProcessInput args _ _ ↦ args }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
fn int_of (n : Nat) : Int = match n { Zero ↦ 0; Suc m ↦ add_int (int_of m) 1 }
"#;

const MAIN: &str = r#"
fn answer (n : Nat) : Int = ANSWER

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (len (args_of input)))))
"#;

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

/// The program in a directory inside the checkout, so it finds the catalog.
fn program(fold: &str, answer: &str) -> tempfile::TempDir {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let main = MAIN.replace("ANSWER", answer);
    std::fs::write(
        directory.path().join("program.ken"),
        format!("{HEAD}{fold}\n{main}"),
    )
    .unwrap();
    std::fs::write(directory.path().join("profile.json"), PROFILE).unwrap();
    directory
}

fn native_build(directory: &Path) -> Output {
    ken()
        .arg("native-build")
        .args(["program.ken", "native", "profile.json"].map(|name| directory.join(name)))
        .output()
        .unwrap()
}

/// `exits` for no argument, one, two and so on, in both lanes.
fn assert_exits(fold: &str, answer: &str, exits: &[i32]) {
    assert_builds(program(fold, answer).path(), exits);
}

fn assert_builds(directory: &Path, exits: &[i32]) {
    let built = native_build(directory);
    assert!(built.status.success(), "{built:?}");
    assert_lane_exits("ken run", || interpreter(directory), exits);
    assert_lane_exits(
        "native",
        || Command::new(directory.join("native/ken-starter")),
        exits,
    );
}

fn interpreter(directory: &Path) -> Command {
    let mut command = ken();
    command
        .arg("run")
        .arg(directory.join("program.ken"))
        .arg("--");
    command
}

fn assert_lane_exits(lane: &str, command: impl Fn() -> Command, exits: &[i32]) {
    for (count, &exit) in exits.iter().enumerate() {
        let ended = command().args(vec!["x"; count]).output().unwrap();
        assert_eq!(
            ended.status.code(),
            Some(exit),
            "{lane}, {count} arguments: {ended:?}"
        );
        // A trap also ends with 1, and says so.
        assert!(
            ended.stderr.is_empty(),
            "{lane}, {count} arguments: {ended:?}"
        );
    }
}

macro_rules! rows {
    ($($name:ident: $exits:expr, $fold:literal, $answer:literal;)*) => {$(
        #[test]
        fn $name() {
            assert_exits($fold, $answer, &$exits);
        }
    )*};
}

// A tree whose shape depends on the number of arguments.
rows! {
    as_many_children_as_arguments: [1, 2, 5, 9, 14, 20],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of (go (Node n (row n)))"#;
    nested_as_deep_as_arguments: [1, 2, 6, 12, 20, 30],
        r#"data T = Leaf Nat | Node Nat (List T)
fn small (n : Nat) : T = match n { Zero ↦ Leaf Zero; Suc m ↦ Node n (Cons T (small m) (Cons T (Leaf n) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of (go (small n))"#;
}

// The node's own number is read where its list ends, after its children ran.
rows! {
    the_nodes_number_at_the_end_of_its_list: [1, 4, 12, 30],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of (go (deep n))"#;
    below_a_node_that_is_written_out: [4, 8, 18, 39],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of (go (Node (Suc (Suc (Suc Zero))) (Cons T (deep n) (row n))))"#;
    over_a_list_of_trees_from_input: [5, 6, 10, 21],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn many (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (deep n) (many m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ Zero;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of (go (Node (Suc (Suc (Suc (Suc (Suc Zero))))) (many n)))"#;
    over_the_list_of_another_tree: [1, 5, 7, 13],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ Zero;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ plus (recursive result for x) (recursive result for rest)
    }
  }"#,
        r#"int_of ((match deep n { Leaf k ↦ Zero; Node k kids ↦ go (Node (Suc (Suc (Suc (Suc (Suc Zero))))) kids) }))"#;
}

// The rest of the list runs before the child, and `k` is read in between or after.
rows! {
    rest_then_the_number_then_the_child: [2, 8, 23, 56],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ plus (plus (recursive result for rest) k) (recursive result for x)
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    rest_then_the_child_then_the_number: [2, 8, 23, 56],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ plus (recursive result for rest) (plus k (recursive result for x))
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    the_order_depends_on_the_child: [2, 8, 23, 56],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ match x { Leaf j ↦ plus (plus (recursive result for rest) k) (recursive result for x); Node i more ↦ plus (recursive result for x) (plus k (recursive result for rest)) }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    the_rest_decides_and_the_number_is_added_last: [1, 3, 10, 27],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ match (recursive result for rest) { Zero ↦ (recursive result for x); Suc m ↦ plus (recursive result for x) (plus k m) }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    the_shape_of_the_rest_decides: [1, 5, 16, 41],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ match rest { Nil ↦ (recursive result for x); Cons y more ↦ plus (plus (recursive result for rest) k) (recursive result for x) }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    one_result_of_the_two_by_the_shape_of_the_child: [2, 4, 4, 4],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ match x { Leaf j ↦ plus j (recursive result for rest); Node i more ↦ (recursive result for x) }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    a_number_made_from_the_nodes_own: [3, 12, 33, 78],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ let d : Nat = plus k (Suc Zero) in match kids {
      Nil ↦ Zero;
      Cons x rest ↦ plus (plus (recursive result for rest) d) (recursive result for x)
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    nested_choices_over_both_results: [2, 6, 16, 38],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ match x { Leaf j ↦ plus (recursive result for x) (plus k (recursive result for rest)); Node i more ↦ match (recursive result for rest) { Zero ↦ (recursive result for x); Suc m ↦ match k { Zero ↦ (recursive result for x); Suc h ↦ plus (recursive result for x) (Suc m) } } }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    the_rest_decides_and_the_child_is_added: [2, 4, 7, 11],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ match (recursive result for rest) { Zero ↦ (recursive result for x); Suc m ↦ plus k (recursive result for x) }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
    the_child_decides_and_runs_again: [1, 2, 3, 4],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ match (recursive result for x) { Zero ↦ (recursive result for rest); Suc m ↦ match (recursive result for rest) { Zero ↦ k; Suc h ↦ plus (recursive result for x) (plus m k) } }
    }
  }"#,
        r#"int_of (go (Node (Suc n) (Cons T (deep n) (Nil T))))"#;
}

// Other answers, and values held over a child's run.
rows! {
    an_int_answer: [2, 8, 23, 56],
        r#"data T = Leaf Int | Node Int (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (int_of n) (Cons T (deep m) (Cons T (Leaf (int_of n)) (Cons T (deep m) (Nil T)))) }
fn go (t : T) : Int =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ 0;
      Cons x rest ↦ add_int (recursive result for x) (add_int k (recursive result for rest))
    }
  }"#,
        r#"go (Node (int_of (Suc n)) (Cons T (deep n) (Nil T)))"#;
    an_int_answer_rest_first: [2, 8, 23, 56],
        r#"data T = Leaf Int | Node Int (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (int_of n) (Cons T (deep m) (Cons T (Leaf (int_of n)) (Cons T (deep m) (Nil T)))) }
fn go (t : T) : Int =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ 0;
      Cons x rest ↦ add_int (add_int (recursive result for rest) k) (recursive result for x)
    }
  }"#,
        r#"go (Node (int_of (Suc n)) (Cons T (deep n) (Nil T)))"#;
    a_bytes_answer: [4, 19, 55, 133],
        r#"data T = Leaf Bytes | Node Bytes (List T)
fn tag (n : Nat) : Bytes = match n { Zero ↦ b"z"; Suc m ↦ bytes_concat b"yy" (tag m) }
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf b"a"; Suc m ↦ Node (tag n) (Cons T (deep m) (Cons T (Leaf (tag n)) (Cons T (deep m) (Nil T)))) }
fn go (t : T) : Bytes =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ b"";
      Cons x rest ↦ bytes_concat (recursive result for x) (bytes_concat k (recursive result for rest))
    }
  }"#,
        r#"bytes_length (go (Node (tag (Suc n)) (Cons T (deep n) (Nil T))))"#;
}

// Names and a function from outside the fold, and results used in other ways.
rows! {
    names_from_outside_in_both_arms: [3, 18, 57, 148],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (p : Nat) (t : T) (q : Nat) : Nat =
  match t {
    Leaf k ↦ plus k p;
    Node k kids ↦ match kids {
      Nil ↦ plus k q;
      Cons x rest ↦ plus q (plus (recursive result for x) (recursive result for rest))
    }
  }"#,
        r#"int_of (plus (go (Suc n) (deep n) Zero) (go Zero (deep n) (Suc Zero)))"#;
    a_function_from_outside: [2, 18, 50, 116],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
data Fn = MkFn (Nat → Nat)
fn boxed (n : Nat) : Fn = match n { Zero ↦ MkFn (λv. Suc v); Suc m ↦ MkFn (λv. Suc (Suc v)) }
fn go (g : Nat → Nat) (t : T) : Nat =
  match t {
    Leaf k ↦ g k;
    Node k kids ↦ match kids {
      Nil ↦ g k;
      Cons x rest ↦ g (plus (recursive result for x) (recursive result for rest))
    }
  }"#,
        r#"int_of (match boxed n { MkFn g ↦ go g (deep n) })"#;
    the_childs_result_is_the_answer: [1, 1, 1, 1],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ (recursive result for x)
    }
  }"#,
        r#"int_of (go (Node n (Cons T (deep n) (Nil T))))"#;
    the_childs_result_is_matched: [1, 7, 21, 51],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k kids ↦ match kids {
      Nil ↦ k;
      Cons x rest ↦ match (recursive result for x) { Zero ↦ (recursive result for rest); Suc m ↦ plus (recursive result for rest) (Suc (Suc m)) }
    }
  }"#,
        r#"int_of (go (deep n))"#;
    only_a_child_reaches_the_leaf_arm: [4, 11, 28, 65],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
data Two = Small Nat | Big Nat Nat
fn size (r : Two) : Nat = match r { Small a ↦ a; Big a b ↦ plus a b }
fn go (t : T) : Two =
  match t {
    Leaf k ↦ Big k (Suc k);
    Node k kids ↦ match kids {
      Nil ↦ Small k;
      Cons x rest ↦ Small (plus (size (recursive result for x)) (size (recursive result for rest)))
    }
  }"#,
        r#"int_of (size (go (Node (Suc Zero) (Cons T (deep n) (Nil T)))))"#;
    the_leaf_arm_builds_the_answer: [1, 3, 5, 7],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
data Two = Small Nat | Big Nat Nat
fn size (r : Two) : Nat = match r { Small a ↦ a; Big a b ↦ plus a b }
fn go (t : T) : Two =
  match t {
    Leaf k ↦ Big k (Suc k);
    Node k kids ↦ match kids {
      Nil ↦ Small k;
      Cons x rest ↦ (recursive result for x)
    }
  }"#,
        r#"int_of (size (go (Node (Suc Zero) (Cons T (Leaf n) (Nil T)))))"#;
    a_list_that_the_leaf_arm_builds: [3, 3, 3, 3],
        r#"data T = Leaf Nat | Node Nat (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Cons T (deep m) (Cons T (Leaf n) (Cons T (deep m) (Nil T)))) }
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn total (l : List Nat) : Nat = match l { Nil ↦ Zero; Cons a r ↦ plus a (total r) }
fn go (t : T) : List Nat =
  match t {
    Leaf k ↦ Cons Nat k (Cons Nat (Suc k) (Nil Nat));
    Node k kids ↦ match kids {
      Nil ↦ Nil Nat;
      Cons x rest ↦ (recursive result for x)
    }
  }"#,
        r#"int_of (total (go (Node (Suc Zero) (Cons T (deep n) (Nil T)))))"#;
}

// A match inside the case of another one that runs again; no lifted result.
rows! {
    an_inner_list_beside_a_direct_child: [1, 3, 5, 7],
        r#"data T = Leaf Nat | Node T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node l kids ↦ plus (go l) (match kids { Nil ↦ Zero; Cons x rest ↦ Suc (recursive result for rest) })
  }"#,
        r#"int_of (go (deep n))"#;
    the_same_below_a_node_that_is_written_out: [1, 3, 5, 7],
        r#"data T = Leaf Nat | Node T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node l kids ↦ plus (go l) (match kids { Nil ↦ Zero; Cons x rest ↦ Suc (recursive result for rest) })
  }"#,
        r#"int_of (go (Node (deep n) (Nil T)))"#;
    a_direct_child_and_the_children_of_a_list: [1, 2, 5, 10],
        r#"data T = Leaf Nat | Node T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node l kids ↦ plus (go l) (match kids { Nil ↦ Zero; Cons x rest ↦ plus (recursive result for x) (recursive result for rest) })
  }"#,
        r#"int_of (go (deep n))"#;
}

// The fold stands in an argument of a primitive; no lifted result.
rows! {
    a_fold_under_an_addition: [1, 3, 5, 7],
        r#"data T = Leaf Int | Node (List T)
fn kids (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 7) (kids m) }
fn go (t : T) : Int =
  match t { Leaf k ↦ k; Node l ↦ match l { Nil ↦ 0; Cons _ rest ↦ add_int 2 (recursive result for rest) } }"#,
        r#"add_int (go (Node (kids n))) 1"#;
    a_fold_under_a_comparison: [9, 9, 8, 9],
        r#"data T = Leaf Int | Node (List T)
fn kids (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 7) (kids m) }
fn go (t : T) : Int =
  match t { Leaf k ↦ k; Node l ↦ match l { Nil ↦ 0; Cons _ rest ↦ add_int 2 (recursive result for rest) } }"#,
        r#"match eq_int (go (Node (kids n))) 4 { True ↦ 8; False ↦ 9 }"#;
}

// A case of the container that holds more than one child.
rows! {
    two_children_in_one_case: [1, 4, 10, 22],
        r#"data Bag (a : Type) : Type where { Empty : Bag a; One : a → Bag a; Join : a → a → Bag a }
data T = Leaf | Node (Bag T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf; Suc m ↦ Node (Join T (deep m) (Node (One T (deep m)))) }
fn go (r : T) : Nat = match r { Leaf ↦ Suc Zero; Node b ↦ match b { Empty ↦ Suc Zero; One x ↦ Suc (go x); Join x y ↦ Suc (plus (go x) (go y)) } }"#,
        r#"int_of (go (deep n))"#;
    // With the two results exchanged, two arguments give 7.
    two_children_in_one_case_not_exchangeable: [1, 3, 11, 31],
        r#"data Bag (a : Type) : Type where { Empty : Bag a; One : a → Bag a; Join : a → a → Bag a }
data T = Leaf Int | Node Int (Bag T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc m ↦ Node (int_of n) (Join T (deep m) (Node (int_of m) (One T (deep m)))) }
fn go (t : T) : Int = match t { Leaf k ↦ k; Node k b ↦ match b { Empty ↦ k; One x ↦ add_int (go x) k; Join x y ↦ sub_int (add_int (mul_int 3 (go y)) k) (go x) } }"#,
        r#"go (deep n)"#;
    three_children_in_one_case: [1, 4, 12, 30],
        r#"data Tri (a : Type) : Type where { None3 : Tri a; Three : a → a → a → Tri a }
data T = Leaf Nat | Node Nat (Tri T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Three T (deep m) (Leaf n) (deep m)) }
fn go (t : T) : Nat = match t { Leaf k ↦ k; Node k b ↦ match b { None3 ↦ k; Three x y z ↦ plus (go z) (plus (go x) (plus k (go y))) } }"#,
        r#"int_of (go (deep n))"#;
    a_container_between_two_children: [1, 6, 17, 34],
        r#"data Seq (a : Type) : Type where { End : Seq a; Mid : a → Seq a → a → Seq a }
data T = Leaf Nat | Node Nat (Seq T)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (Mid T (deep m) (Mid T (Leaf n) (End T) (Leaf m)) (Leaf n)) }
fn go (t : T) : Nat = match t { Leaf k ↦ k; Node k b ↦ match b { End ↦ k; Mid x s y ↦ plus (recursive result for y) (plus (recursive result for s) (plus k (recursive result for x))) } }"#,
        r#"int_of (go (deep n))"#;
}

// The child lies behind two containers or more, so the inner container's results
// come through the outer one's. MEASURED: both lanes end with the stated code for
// no argument up to three. CLAIMED: the fold runs on each child it asks for, and
// on nothing else: an inner container that is empty, or a child whose result is
// not read, has no effect. THE GAP: the result for the rest of a list may be read
// beside the match on the inner container, as in
// `the_rest_read_beside_the_match_on_the_pair`, not inside it; see
// `the_rest_read_inside_the_match_on_the_pair_does_not_build`.
rows! {
    a_list_of_labelled_children: [11, 12, 14, 17],
        r#"data T = Leaf Int | Node (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Nil (Prod Int T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    a_list_of_optional_children: [11, 12, 13, 14],
        r#"data T = Leaf Int | Node (List (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Option T) (Some T (deep m)) (Nil (Option T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons o more ↦ match o { None ↦ (5 : Int); Some x ↦ add_int (1 : Int) (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    a_list_of_lists_reading_the_first_child: [11, 12, 13, 14],
        r#"data T = Leaf Int | Node (List (List T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (List T) (Cons T (deep m) (Nil T)) (Nil (List T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons l more ↦ match l { Nil ↦ (5 : Int); Cons x rest ↦ add_int (1 : Int) (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    an_option_of_an_option: [11, 12, 13, 14],
        r#"data T = Leaf Int | Node (Option (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some (Option T) (Some T (deep m))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some o ↦ match o { None ↦ (5 : Int); Some x ↦ add_int (1 : Int) (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    an_inner_option_that_is_empty: [11, 15, 15, 15],
        r#"data T = Leaf Int | Node (Option (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some (Option T) (None T)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some o ↦ match o { None ↦ (5 : Int); Some x ↦ add_int (1 : Int) (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    every_child_of_a_list_of_lists: [11, 46, 81, 116],
        r#"data T = Leaf Int | Node (List (List T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (List T) (Cons T (deep m) (Cons T (Leaf (2 : Int)) (Nil T))) (Cons (List T) (Nil T) (Cons (List T) (Cons T (Leaf (3 : Int)) (Nil T)) (Nil (List T))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons l more ↦ add_int (match l { Nil ↦ (10 : Int); Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) }) (recursive result for more) } }"#,
        "add_int 10 (sum (deep n))";
    results_read_out_of_order: [11, 11, 12, 14],
        r#"data T = Leaf Int | Node Int (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (int_of m) (Cons (Prod Int T) (MkProd Int T (2 : Int) (deep m)) (Cons (Prod Int T) (MkProd Int T (3 : Int) (deep m)) (Nil (Prod Int T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node base c ↦ add_int base (match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ sub_int (mul_int label (recursive result for x)) (match more { Nil ↦ (0 : Int); Cons q _ ↦ match q { MkProd _ y ↦ (recursive result for y) } }) } }) }"#,
        "add_int 10 (sum (deep n))";
    a_label_beside_each_child_is_enough: [11, 15, 16, 17],
        r#"data T = Leaf Int | Node (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Cons (Prod Int T) (MkProd Int T (4 : Int) (deep m)) (Nil (Prod Int T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (match p { MkProd label _ ↦ label }) (recursive result for more) } }"#,
        "add_int 10 (sum (deep n))";
    three_containers: [11, 11, 12, 14],
        r#"data T = Leaf Int | Node (Option (List (Prod Int T)))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some (List (Prod Int T)) (Cons (Prod Int T) (MkProd Int T (int_of m) (deep m)) (Cons (Prod Int T) (MkProd Int T (2 : Int) (Leaf (3 : Int))) (Nil (Prod Int T))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some l ↦ match l { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } } }"#,
        "add_int 10 (sum (deep n))";
    two_containers_of_the_program_itself: [11, 11, 13, 17],
        r#"data Bag a = Empty | Put a (Bag a)
data Pair2 a = Two a a
data T = Leaf Int | Node (Bag (Pair2 T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Put (Pair2 T) (Two T (deep m) (Leaf (int_of m))) (Empty (Pair2 T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Empty ↦ (0 : Int); Put p more ↦ match p { Two x y ↦ add_int (recursive result for x) (mul_int (2 : Int) (recursive result for y)) } } }"#,
        "add_int 10 (sum (deep n))";
    a_container_that_is_a_tree: [11, 26, 42, 59],
        r#"data Tr a = E | B (Tr a) a (Tr a)
data T = Leaf Int | Node (Tr (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (B (Prod Int T) (B (Prod Int T) (E (Prod Int T)) (MkProd Int T (3 : Int) (Leaf (2 : Int))) (E (Prod Int T))) (MkProd Int T (int_of n) (deep m)) (E (Prod Int T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { E ↦ (4 : Int); B l p r ↦ add_int (sub_int (mul_int (2 : Int) (recursive result for l)) (recursive result for r)) (match p { MkProd label x ↦ add_int label (recursive result for x) }) } }"#,
        "add_int 10 (sum (deep n))";
    two_such_fields_in_one_node: [11, 19, 44, 120],
        r#"data T = Leaf Int | Node (List (Prod Int T)) (Option (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Nil (Prod Int T))) (Some (Option T) (Some T (Leaf (5 : Int)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c o ↦ add_int (match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (mul_int (3 : Int) (recursive result for x)) } }) (match o { None ↦ (9 : Int); Some i ↦ match i { None ↦ (8 : Int); Some x ↦ recursive result for x } }) }"#,
        "add_int 10 (sum (deep n))";
    a_fold_over_one_tree_inside_a_fold_over_another: [11, 13, 18, 30],
        r#"data T = Leaf Int | Node (List (Prod Int T))
data A = AL Int | AN (List (Prod T A))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Cons (Prod Int T) (MkProd Int T (4 : Int) (Leaf (7 : Int))) (Nil (Prod Int T)))) }
fn sumt (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } }
fn deepa (n : Nat) : A =
  match n { Zero ↦ AL (1 : Int); Suc m ↦ AN (Cons (Prod T A) (MkProd T A (deep m) (deepa m)) (Nil (Prod T A))) }
fn sum (a : A) : Int =
  match a { AL k ↦ k; AN c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd t x ↦ add_int (sumt t) (mul_int (2 : Int) (recursive result for x)) } } }"#,
        "add_int 10 (sum (deepa n))";
    the_rest_read_beside_the_match_on_the_pair: [11, 67, 180],
        r#"data T = Leaf Int | Node (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Cons (Prod Int T) (MkProd Int T (4 : Int) (Leaf (7 : Int))) (Nil (Prod Int T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (match p { MkProd label x ↦ add_int label (mul_int (2 : Int) (recursive result for x)) }) (mul_int (3 : Int) (recursive result for more)) } }"#,
        "add_int 10 (sum (deep n))";
    a_name_for_the_inner_container: [11, 12, 14, 17],
        r#"const Row (a : Type) : Type = Prod Int a
data T = Leaf Int | Node (List (Row T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Row T) (MkProd Int T (int_of n) (deep m)) (Nil (Row T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    a_name_for_the_child_itself: [11, 13, 15, 17],
        r#"const Same (a : Type) : Type = a
data T = Leaf Int | Node (List (Same T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Same T) (deep m) (Nil (Same T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons x more ↦ add_int (2 : Int) (recursive result for x) } }"#,
        "add_int 10 (sum (deep n))";
    a_tree_with_a_parameter: [11, 12, 14, 17],
        r#"data Rose a = Tip a | Fork (List (Prod Int (Rose a)))
fn deep (n : Nat) : Rose Int =
  match n { Zero ↦ Tip Int (1 : Int); Suc m ↦ Fork Int (Cons (Prod Int (Rose Int)) (MkProd Int (Rose Int) (int_of n) (deep m)) (Nil (Prod Int (Rose Int)))) }
fn sum (t : Rose Int) : Int =
  match t { Tip k ↦ k; Fork c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (recursive result for x) } } }"#,
        "add_int 10 (sum (deep n))";
    one_container_around_the_child: [11, 12, 13, 14],
        r#"data T = Leaf Int | Node (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons T (deep m) (Nil T)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons x more ↦ add_int (1 : Int) (recursive result for x) } }"#,
        "add_int 10 (sum (deep n))";
    one_pair_around_the_child: [11, 12, 14, 17],
        r#"data T = Leaf Int | Node (Prod Int T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (MkProd Int T (int_of n) (deep m)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { MkProd label x ↦ add_int label (recursive result for x) } }"#,
        "add_int 10 (sum (deep n))";
    a_child_that_is_not_folded: [11, 12, 12, 12],
        r#"data T = Leaf Int | Node (Option (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some (Option T) (Some T (deep m))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some o ↦ match o { None ↦ (5 : Int); Some x ↦ add_int (1 : Int) (1 : Int) } } }"#,
        "add_int 10 (sum (deep n))";
    a_child_in_a_pair_type_that_is_not_folded: [11, 11, 12, 13],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × T) (int_of n, deep m) (Nil ((n : Int) × T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.1) (recursive result for more) } }"#,
        "add_int 10 (sum (deep n))";
    a_tree_that_is_written_out: [11, 12, 13, 14],
        r#"data T = Leaf Int | Node (Option (Option T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some (Option T) (Some T (deep m))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some o ↦ match o { None ↦ (5 : Int); Some x ↦ add_int (1 : Int) (recursive result for x) } } }"#,
        "add_int 10 (sum (Node (Some (Option T) (Some T (Leaf (int_of n))))))";
}

/// The program's own arguments are matched inside the match on the pair. Only
/// they may be read as the process input; the lists of the tree may not.
#[test]
fn the_arguments_matched_inside_the_match_on_the_pair() {
    let directory = program(
        r#"data T = Leaf Int | Node (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Cons (Prod Int T) (MkProd Int T (4 : Int) (Leaf (7 : Int))) (Nil (Prod Int T)))) }
fn sumw (args : List Bytes) (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ match args { Nil ↦ label; Cons w _ ↦ add_int (add_int label (bytes_length w)) (recursive result for x) } } } }"#,
        "0",
    );
    let path = directory.path().join("program.ken");
    let source = std::fs::read_to_string(&path).unwrap();
    let main = source.find("fn answer").unwrap();
    let main = source[main..]
        .replacen(
            "(n : Nat) : Int = 0",
            "(args : List Bytes) : Int = add_int 10 (sumw args (deep (len args)))",
            1,
        )
        .replacen("(len (args_of input))", "(args_of input)", 1);
    std::fs::write(
        &path,
        format!("{}{main}", &source[..source.find("fn answer").unwrap()]),
    )
    .unwrap();
    assert_builds(directory.path(), &[11, 13, 16, 20]);
}

// Transition sentinel: `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` retires it, and
// each program must then end as `ken run` does. MEASURED: three folds that call
// themselves on a direct child inside the match on the list end with the stated
// codes under `ken run`, do not build, and leave no program behind; the refusal
// has a code and says what is not supported. CLAIMED: none of them runs natively
// with a wrong number, and none crashes the compiler. THE GAP: other shapes may
// still be refused elsewhere.
#[test]
fn a_direct_call_inside_the_match_on_the_list_does_not_build() {
    for (fold, exits) in [
        (
            r#"data T = Leaf Nat | Node Nat T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k l kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ match (recursive result for rest) { Zero ↦ go l; Suc m ↦ plus (go l) (plus k m) }
    }
  }"#,
            [1, 2, 5, 12],
        ),
        (
            r#"data T = Leaf Nat | Node Nat T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k l kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ plus (plus (recursive result for rest) k) (go l)
    }
  }"#,
            [1, 4, 12, 30],
        ),
        (
            r#"data T = Leaf Nat | Node Nat T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node n (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node k l kids ↦ match kids {
      Nil ↦ Zero;
      Cons x rest ↦ plus (go l) (plus k (recursive result for rest))
    }
  }"#,
            [1, 4, 12, 30],
        ),
    ] {
        assert_refused(fold, "int_of (go (deep n))", &exits);
    }
}

/// The program is lawful and ends with `exits` under `ken run`, but its build is
/// refused because of a recursive result inside another fold.
fn assert_refused(fold: &str, answer: &str, exits: &[i32]) {
    assert_refused_with(
        fold,
        answer,
        exits,
        "error[E0079]",
        "a recursive result is used inside another match",
    );
}

fn assert_refused_with(fold: &str, answer: &str, exits: &[i32], code: &str, text: &str) {
    let directory = program(fold, answer);
    assert_lane_exits("ken run", || interpreter(directory.path()), exits);
    let built = native_build(directory.path());
    let errors = String::from_utf8_lossy(&built.stderr);
    assert_eq!(built.status.code(), Some(1), "{fold}: {built:?}");
    assert!(
        errors
            .lines()
            .any(|line| line.starts_with(code) && line.contains(text)),
        "{fold}: {built:?}"
    );
    assert!(
        !directory.path().join("native/ken-starter").exists(),
        "{fold}"
    );
}

// Transition sentinel: `LANG-NATIVE-BIND-OVER-A-LISTED-RESULT` retires it.
// Promise and gap as in the test above, for a node with two lists, where the
// match on the second reads the first list's result.
#[test]
fn a_result_read_inside_the_match_on_another_list_does_not_build() {
    assert_refused(
        r#"data T = Leaf Int | Node Int (List T) (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (int_of n) (Cons T (deep m) (Nil T)) (Cons T (Leaf (int_of m)) (Nil T)) }
fn go (t : T) : Int =
  match t {
    Leaf k ↦ k;
    Node k xs ys ↦ match xs {
      Nil ↦ k;
      Cons x rest ↦ add_int (recursive result for x) (match ys {
        Nil ↦ (recursive result for rest);
        Cons y more ↦ add_int (recursive result for y) (recursive result for more)
      })
    }
  }"#,
        "go (deep n)",
        &[1, 2, 5, 10],
    );
}

// Transition sentinel: a fold over a value made from a result has no package
// yet; the one that builds it retires this row. Promise and gap as above.
#[test]
fn a_fold_over_a_value_made_from_a_result_does_not_build() {
    assert_refused(
        r#"data T = Leaf Int | Node Int (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (int_of n) (Cons T (deep m) (Cons T (Leaf (int_of n)) (Nil T))) }
fn again (n : Int) : T = match leq_int n 3 { True ↦ Node n (Cons T (Leaf n) (Nil T)); False ↦ Leaf 9 }
fn size (t : T) : Int =
  match t { Leaf k ↦ k; Node k xs ↦ match xs { Nil ↦ k; Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
fn go (t : T) : Int =
  match t {
    Leaf k ↦ k;
    Node k xs ↦ match xs { Nil ↦ k; Cons x rest ↦ add_int (size (again (recursive result for x))) (recursive result for rest) }
  }"#,
        "go (deep n)",
        &[1, 5, 15, 18],
    );
}

// Transition sentinel: a build that keeps the outer list's result readable in a
// match on the inner container retires it. Promise and gap as above. The form
// that builds reads the rest beside that match:
// `the_rest_read_beside_the_match_on_the_pair`.
#[test]
fn the_rest_read_inside_the_match_on_the_pair_does_not_build() {
    assert_refused(
        r#"data T = Leaf Int | Node (List (Prod Int T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Prod Int T) (MkProd Int T (int_of n) (deep m)) (Cons (Prod Int T) (MkProd Int T (4 : Int) (Leaf (7 : Int))) (Nil (Prod Int T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ match p { MkProd label x ↦ add_int label (add_int (mul_int (2 : Int) (recursive result for x)) (recursive result for more)) } } }"#,
        "add_int 10 (sum (deep n))",
        &[11, 31, 72, 155],
    );
}

// The child stands inside a pair, so its result comes from a part of the field.
// MEASURED: both lanes end with the stated code for no argument up to two or three.
// The codes were worked out from the numbers in the tree; each child, label and side
// has another number or another weight. Most programs fold two trees: one made while
// the program runs, and one whose pairs are known while it is compiled. CLAIMED: the
// result for a pair is the fold of the one child in it, and of no other part. THE GAP:
// the pairs are at most two deep. A tree whose outer node is known is folded there while
// it is compiled; `hidden` keeps one from being known.
rows! {
    a_child_in_a_pair_type: [11, 12, 14, 17],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × T) (int_of n, deep m) (Nil ((n : Int) × T))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.1) (recursive result for p) } }"#,
        "add_int 10 (sum (deep n))";
    a_child_that_is_the_second_part: [11, 46, 140],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × T) ((int_of n), (deep m)) (Cons ((n : Int) × T) ((4 : Int), (Leaf (3 : Int))) (Nil ((n : Int) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.1) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((n : Int) × T) ((5 : Int), (Leaf (int_of n))) (Nil ((n : Int) × T))))))";
    a_child_that_is_the_first_part: [11, 46, 140],
        r#"data T = Leaf Int | Node (List ((x : T) × Int))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((x : T) × Int) ((deep m), (int_of n)) (Cons ((x : T) × Int) ((Leaf (3 : Int)), (4 : Int)) (Nil ((x : T) × Int)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.2) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((x : T) × Int) ((Leaf (int_of n)), (5 : Int)) (Nil ((x : T) × Int))))))";
    a_child_behind_two_pairs: [19, 66, 196],
        r#"data T = Leaf Int | Node (List ((n : Int) × ((k : Int) × T)))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × ((k : Int) × T)) ((int_of n), ((2 : Int), (deep m))) (Cons ((n : Int) × ((k : Int) × T)) ((4 : Int), ((2 : Int), (Leaf (3 : Int)))) (Nil ((n : Int) × ((k : Int) × T))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (add_int (p.1) (mul_int 2 (p.2.1))) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((n : Int) × ((k : Int) × T)) ((5 : Int), ((2 : Int), (Leaf (int_of n)))) (Nil ((n : Int) × ((k : Int) × T)))))))";
    a_child_between_two_labels: [19, 66, 196],
        r#"data T = Leaf Int | Node (List ((n : Int) × ((x : T) × Int)))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × ((x : T) × Int)) ((int_of n), ((deep m), (2 : Int))) (Cons ((n : Int) × ((x : T) × Int)) ((4 : Int), ((Leaf (3 : Int)), (2 : Int))) (Nil ((n : Int) × ((x : T) × Int))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (add_int (p.1) (mul_int 2 (p.2.2))) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((n : Int) × ((x : T) × Int)) ((5 : Int), ((Leaf (int_of n)), (2 : Int))) (Nil ((n : Int) × ((x : T) × Int)))))))";
    a_child_in_a_named_pair: [11, 46, 140],
        r#"const Labelled (a : Type) : Type = Pair Int a
data T = Leaf Int | Node (List (Labelled T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Labelled T) (mk_pair Int T (int_of n) (deep m)) (Cons (Labelled T) (mk_pair Int T (4 : Int) (Leaf (3 : Int))) (Nil (Labelled T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (pair_fst Int T p) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons (Labelled T) (mk_pair Int T (5 : Int) (Leaf (int_of n))) (Nil (Labelled T))))))";
    a_child_beside_a_list_without_children: [11, 46, 140],
        r#"data T = Leaf Int | Node (List ((xs : List Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((xs : List Int) × T) (Cons Int (int_of n) (Cons Int (9 : Int) (Nil Int)), (deep m)) (Cons ((xs : List Int) × T) (Cons Int (4 : Int) (Cons Int (9 : Int) (Nil Int)), (Leaf (3 : Int))) (Nil ((xs : List Int) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (match p.1 { Nil ↦ (7 : Int); Cons h _ ↦ h }) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((xs : List Int) × T) (Cons Int (5 : Int) (Cons Int (9 : Int) (Nil Int)), (Leaf (int_of n))) (Nil ((xs : List Int) × T))))))";
    the_result_read_twice_after_the_rest: [16, 30, 59],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × T) ((int_of n), (deep m)) (Cons ((n : Int) × T) ((4 : Int), (Leaf (3 : Int))) (Nil ((n : Int) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (mul_int 2 (recursive result for more)) (add_int (sub_int (recursive result for p) (p.1)) (add_int (recursive result for p) (match p.2 { Leaf k ↦ k; Node _ ↦ (6 : Int) }))) } }"#,
        "add_int (add_int 20 (sum (deep n))) (sum (Node (Cons ((n : Int) × T) ((5 : Int), (Leaf (int_of n))) (Nil ((n : Int) × T)))))";
    a_child_in_a_pair_in_an_option: [11, 20, 36, 73],
        r#"data T = Leaf Int | Node (Option ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some ((n : Int) × T) (int_of n, deep m)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (9 : Int); Some p ↦ add_int (p.1) (mul_int 3 (recursive result for p)) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Some ((n : Int) × T) ((5 : Int), Leaf (int_of n))))))";
    a_child_in_a_pair_in_a_list_of_lists: [11, 20, 36, 73],
        r#"data T = Leaf Int | Node (List (List ((n : Int) × T)))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (List ((n : Int) × T)) (Cons ((n : Int) × T) (int_of n, deep m) (Nil ((n : Int) × T))) (Nil (List ((n : Int) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons q more ↦ match q { Nil ↦ (9 : Int); Cons p _ ↦ add_int (p.1) (mul_int 3 (recursive result for p)) } } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons (List ((n : Int) × T)) (Cons ((n : Int) × T) ((5 : Int), Leaf (int_of n)) (Nil ((n : Int) × T))) (Nil (List ((n : Int) × T)))))))";
    two_pairs_with_children_in_one_constructor: [14, 33, 53, 74],
        r#"data Bag a = End | Mid a (Bag a) a
data T = Leaf Int | Node Int (Bag ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (int_of n) (Mid ((n : Int) × T) (int_of n, deep m) (End ((n : Int) × T)) ((5 : Int), Leaf (4 : Int))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node j c ↦ match c { End ↦ j; Mid x s y ↦ add_int (add_int (mul_int 3 (recursive result for y)) (y.1)) (add_int (mul_int 2 (recursive result for s)) (sub_int (recursive result for x) (x.1))) } }"#,
        "add_int (sum (deep n)) (sum (Node (3 : Int) (Mid ((n : Int) × T) ((6 : Int), Leaf (int_of n)) (End ((n : Int) × T)) ((7 : Int), Leaf (2 : Int)))))";
    a_list_from_children_in_pairs: [11, 39, 96],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn app (a : List Int) (b : List Int) : List Int = match a { Nil ↦ b; Cons h r ↦ Cons Int h (app r b) }
fn weigh (a : List Int) (w : Int) : Int = match a { Nil ↦ (0 : Int); Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((n : Int) × T) ((int_of n), (deep m)) (Cons ((n : Int) × T) ((4 : Int), (Leaf (3 : Int))) (Nil ((n : Int) × T)))) }
fn sum (t : T) : List Int =
  match t { Leaf k ↦ Cons Int k (Nil Int); Node c ↦ match c { Nil ↦ Nil Int; Cons p more ↦ app (recursive result for p) (Cons Int (p.1) (recursive result for more)) } }"#,
        "add_int (weigh (sum (deep n)) 1) (weigh (sum (Node (Cons ((n : Int) × T) ((5 : Int), (Leaf (int_of n))) (Nil ((n : Int) × T))))) 1)";
    named_members_beside_a_list_of_values: [1, 16, 53, 138],
        r#"data T = Num Int | Row (List T) | Obj (List (Pair (List Int) T))
fn app (a : List Int) (b : List Int) : List Int = match a { Nil ↦ b; Cons h r ↦ Cons Int h (app r b) }
fn weigh (a : List Int) (w : Int) : Int = match a { Nil ↦ (0 : Int); Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }
fn out (t : T) : List Int =
  match t {
    Num k ↦ Cons Int k (Nil Int);
    Row c ↦ Cons Int (2 : Int) (match c { Nil ↦ Nil Int; Cons x more ↦ app (recursive result for x) (recursive result for more) });
    Obj c ↦ Cons Int (3 : Int) (match c { Nil ↦ Nil Int; Cons p more ↦ app (pair_fst (List Int) T p) (app (recursive result for p) (recursive result for more)) })
  }
fn values (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Num (int_of n)) (values m) }
fn hidden (n : Nat) (t : T) : T = match n { Zero ↦ t; Suc m ↦ hidden m t }
fn members (n : Nat) : List (Pair (List Int) T) =
  match n { Zero ↦ Nil (Pair (List Int) T); Suc m ↦ Cons (Pair (List Int) T) (mk_pair (List Int) T (Cons Int (1 : Int) (Cons Int (int_of n) (Nil Int))) (Row (values m))) (members m) }"#,
        "match n { Zero ↦ 1; Suc _ ↦ weigh (out (hidden n (Obj (members n)))) 1 }";
    constant_pairs_chosen_by_the_arguments: [1, 49, 27, 27],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ match m { Zero ↦ Node (Cons ((n : Int) × T) ((2 : Int), Leaf (3 : Int)) (Cons ((n : Int) × T) ((4 : Int), Leaf (5 : Int)) (Nil ((n : Int) × T)))); Suc _ ↦ Node (Cons ((n : Int) × T) ((6 : Int), Leaf (7 : Int)) (Nil ((n : Int) × T))) } }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.1) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "sum (deep n)";
    constant_pairs_folded_in_an_operand: [1, 50, 28, 28],
        r#"data T = Leaf Int | Node (List ((n : Int) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ match m { Zero ↦ Node (Cons ((n : Int) × T) ((2 : Int), Leaf (3 : Int)) (Cons ((n : Int) × T) ((4 : Int), Leaf (5 : Int)) (Nil ((n : Int) × T)))); Suc _ ↦ Node (Cons ((n : Int) × T) ((6 : Int), Leaf (7 : Int)) (Nil ((n : Int) × T))) } }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ add_int (1 : Int) (match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (p.1) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) }) }"#,
        "sum (deep n)";
    a_child_in_the_first_field_of_an_instance: [10, 16, 28, 52],
        r#"class Named a { value : a ; label : Int }
data T = Leaf Int | Node (List (Named T))
instance Named T { value = Leaf 6 ; label = 4 }
fn hidden (n : Nat) (t : T) : T = match n { Zero ↦ t; Suc m ↦ hidden m t }
fn row (n : Nat) : List (Named T) = match n { Zero ↦ Nil (Named T); Suc m ↦ Cons (Named T) Named_instance_T (row m) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }"#,
        "add_int 10 (sum (hidden n (Node (row n))))";
    a_child_after_a_proof: [3, 32, 107],
        r#"data T = Leaf Int | Node (List ((c : Bool) × ((e : Equal Bool c c) × T)))
fn lab (b : Bool) (t : T) : (c : Bool) × ((e : Equal Bool c c) × T) = (b, (Refl, t))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((c : Bool) × ((e : Equal Bool c c) × T)) (lab True (deep m)) (Cons ((c : Bool) × ((e : Equal Bool c c) × T)) (lab True (Leaf (3 : Int))) (Nil ((c : Bool) × ((e : Equal Bool c c) × T))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (1 : Int) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((c : Bool) × ((e : Equal Bool c c) × T)) (lab True (Leaf (int_of n))) (Nil ((c : Bool) × ((e : Equal Bool c c) × T)))))))";
}

/// Children that stand two by two, or more, in the pairs of a container.
///
/// SOURCE: as above; the Architect's ruling `evt_1g757qm0y8gtk`.
///
/// Durable invariant for every row that builds. MEASURED: as above; the codes were worked
/// out from the numbers in the tree, which differ in every child. CLAIMED: each child of a
/// pair has a result of its own, and a part of `recursive result for p` is that of the child
/// in the same part, whatever stands between them. THE GAP: both lanes agree where every
/// result that can fault is read. Where one is not, `ken run` stops and a native program
/// does not, as for a list; no row here states that.
mod two_children_in_a_pair {
    use super::*;

    /// A fold over a list of pairs `ty`, where `pair` holds the smaller tree and `last` ends
    /// the list. The arm for a pair `p` and the rest `more` answers `arm`.
    fn list_of(ty: &str, helpers: &str, pair: &str, last: &str, arm: &str) -> String {
        format!(
            r#"data T = Leaf Int | Node (List ({ty}))
{helpers}
fn deep (n : Nat) : T =
  match n {{ Zero ↦ Leaf 1; Suc m ↦ Node (Cons ({ty}) {pair} (Cons ({ty}) {last} (Nil ({ty})))) }}
fn sum (t : T) : Int =
  match t {{ Leaf k ↦ k; Node c ↦ match c {{ Nil ↦ 0; Cons p more ↦ add_int ({arm}) (recursive result for more) }} }}"#
        )
    }

    macro_rules! pair_rows {
        ($($name:ident: $exits:expr, $ty:literal, $helpers:literal, $pair:literal, $last:literal, $arm:literal;)*) => {$(
            #[test]
            fn $name() {
                assert_exits(&list_of($ty, $helpers, $pair, $last, $arm), "sum (deep n)", &$exits);
            }
        )*};
    }

    pair_rows! {
        both_results_are_read: [1, 16, 31, 46],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)";
        the_first_result_is_read: [1, 4, 7, 10],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "(recursive result for p).1";
        the_second_result_is_read: [1, 3, 5, 7],
            "(x : T) × T",
            "",
            "(Leaf 4, deep m)",
            "(Leaf 3, Leaf 2)",
            "(recursive result for p).2";
        both_results_are_read_twice: [1, 34, 166],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "add_int (add_int (recursive result for p).2 (mul_int 3 (recursive result for p).1)) (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2))";
        a_child_beside_a_list_of_children: [1, 4, 7, 10],
            "(xs : List T) × T",
            "",
            "(Cons T (Leaf 9) (Nil T), deep m)",
            "(Nil T, Leaf 3)",
            "(recursive result for p).2";
        a_list_of_children_beside_a_child: [1, 4, 7, 10],
            "(x : T) × List T",
            "",
            "(deep m, Cons T (Leaf 9) (Nil T))",
            "(Leaf 3, Nil T)",
            "(recursive result for p).1";
        a_list_of_children_between_two: [1, 19, 55, 127],
            "(x : T) × ((ys : List T) × T)",
            "",
            "(Leaf 4, (Cons T (Leaf 9) (Nil T), deep m))",
            "(Leaf 3, (Nil T, Leaf 5))",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2.2)";
        a_number_before_two_children: [1, 23, 46, 70],
            "(k : Int) × ((x : T) × T)",
            "",
            "(int_of m, (deep m, Leaf 4))",
            "(7, (Leaf 3, Leaf 2))",
            "add_int p.1 (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2))";
        a_number_between_two_children: [1, 27, 80, 187],
            "(x : T) × ((k : Int) × T)",
            "",
            "(Leaf 4, (int_of m, deep m))",
            "(Leaf 3, (8, Leaf 5))",
            "add_int p.2.1 (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2))";
        two_children_in_the_first_part: [1, 49, 97, 145],
            "(q : (x : T) × T) × T",
            "",
            "((deep m, Leaf 4), Leaf 6)",
            "((Leaf 3, Leaf 2), Leaf 5)",
            "add_int (recursive result for p).1.1 (add_int (mul_int 2 (recursive result for p).1.2) (mul_int 3 (recursive result for p).2))";
        two_children_in_the_second_part: [1, 46, 136],
            "(x : T) × ((y : T) × T)",
            "",
            "(Leaf 4, (deep m, Leaf 6))",
            "(Leaf 3, (Leaf 2, Leaf 5))",
            "add_int (recursive result for p).1 (add_int (mul_int 2 (recursive result for p).2.1) (mul_int 3 (recursive result for p).2.2))";
        two_pairs_of_children_in_a_pair: [1, 57, 225],
            "(q : (x : T) × T) × ((k : Int) × ((y : T) × T))",
            "",
            "((Leaf 1, Leaf 2), (8, (deep m, Leaf 5)))",
            "((Leaf 1, Leaf 1), (0, (Leaf 2, Leaf 3)))",
            "add_int (add_int (recursive result for p).1.1 (mul_int 2 (recursive result for p).1.2)) (add_int (mul_int 3 (recursive result for p).2.1) (mul_int 5 (recursive result for p).2.2))";
        a_proof_between_two_children: [1, 19, 55, 127],
            "(x : T) × ((e : Equal Bool True True) × T)",
            "fn kids (x : T) (y : T) : (x : T) × ((e : Equal Bool True True) × T) = (x, (Proved, y))",
            "(kids (Leaf 4) (deep m))",
            "(kids (Leaf 3) (Leaf 5))",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)";
        a_proof_behind_two_children: [1, 19, 55, 127],
            "(q : (x : T) × T) × Equal Bool True True",
            "fn kids (x : T) (y : T) : (q : (x : T) × T) × Equal Bool True True = ((x, y), Proved)",
            "(kids (Leaf 4) (deep m))",
            "(kids (Leaf 3) (Leaf 5))",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)";
        two_children_in_a_pair_of_the_catalog: [1, 16, 31, 46],
            "Pair T T",
            "",
            "(mk_pair T T (deep m) (Leaf 4))",
            "(mk_pair T T (Leaf 3) (Leaf 2))",
            "add_int (pair_fst Int Int (recursive result for p)) (mul_int 2 (pair_snd Int Int (recursive result for p)))";
        a_result_decides_which_other_one_is_read: [1, 11, 26, 41],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "match eq_int (recursive result for p).1 1 { True ↦ (recursive result for p).2; False ↦ add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2) }";
        one_result_in_each_arm: [1, 8, 15, 22],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "match p.2 { Leaf j ↦ match eq_int j 4 { True ↦ (recursive result for p).1; False ↦ add_int 5 (recursive result for p).2 }; Node _ ↦ 9 }";
        a_pair_chosen_at_run_time: [1, 27, 42, 57],
            "(x : T) × T",
            "",
            "(match m { Zero ↦ (Leaf 6, Leaf 7); Suc _ ↦ (deep m, Leaf 4) })",
            "(Leaf 3, Leaf 2)",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)";
        a_child_chosen_at_run_time: [1, 21, 36, 51],
            "(x : T) × T",
            "",
            "(match m { Zero ↦ Leaf 6; Suc _ ↦ deep m }, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)";
        the_whole_result_in_a_function_that_does_not_recur: [1, 16, 31, 46],
            "(x : T) × T",
            "fn mix (q : (a : Int) × Int) : Int = add_int q.1 (mul_int 2 q.2)",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "mix (recursive result for p)";
        the_whole_result_under_a_name: [1, 16, 31, 46],
            "(x : T) × T",
            "",
            "(deep m, Leaf 4)",
            "(Leaf 3, Leaf 2)",
            "let q : (a : Int) × Int = (recursive result for p) in add_int q.1 (mul_int 2 q.2)";
    }

    rows! {
        results_that_are_pairs_themselves: [17, 68, 119, 170],
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 4) (Cons ((x : T) × T) (Leaf 3, Leaf 2) (Nil ((x : T) × T)))) }
fn sum (t : T) : (a : Int) × Int =
  match t { Leaf k ↦ (k, add_int k 7); Node c ↦ match c { Nil ↦ (0, 0); Cons p more ↦
    (add_int (recursive result for p).1.1 (recursive result for p).2.2, add_int (add_int (recursive result for p).1.2 (mul_int 2 (recursive result for p).2.1)) (recursive result for more).1) } }"#,
            "add_int (sum (deep n)).1 (mul_int 2 (sum (deep n)).2)";
        results_that_are_lists: [1, 86],
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn app (a : List Int) (b : List Int) : List Int = match a { Nil ↦ b; Cons h r ↦ Cons Int h (app r b) }
fn weigh (a : List Int) (w : Int) : Int = match a { Nil ↦ 0; Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 4) (Cons ((x : T) × T) (Leaf 3, Leaf 2) (Nil ((x : T) × T)))) }
fn sum (t : T) : List Int =
  match t { Leaf k ↦ Cons Int k (Nil Int); Node c ↦ match c { Nil ↦ Nil Int; Cons p more ↦ app (recursive result for p).1 (Cons Int 7 (app (recursive result for p).2 (recursive result for more))) } }"#,
            "weigh (sum (deep n)) 1";
        an_optional_pair_of_children: [1, 9, 17, 25],
            r#"data T = Leaf Int | Node (Option ((x : T) × T))
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc m ↦ Node (Some ((x : T) × T) (deep m, Leaf 4)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ 0; Some p ↦ add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2) } }"#,
            "sum (deep n)";
        a_pair_of_children_in_a_list_of_lists: [1, 9, 17, 25],
            r#"data T = Leaf Int | Node (List (List ((x : T) × T)))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons (List ((x : T) × T)) (Cons ((x : T) × T) (deep m, Leaf 4) (Nil ((x : T) × T))) (Nil (List ((x : T) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0; Cons q _ ↦ match q { Nil ↦ 9; Cons p _ ↦ add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2) } } }"#,
            "sum (deep n)";
        two_pairs_of_children_in_one_constructor: [1, 44, 87, 130],
            r#"data Bag a = End | Mid a (Bag a) a
data T = Leaf Int | Node (Bag ((x : T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Mid ((x : T) × T) (deep m, Leaf 4) (End ((x : T) × T)) (Leaf 5, Leaf 8)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { End ↦ 0; Mid x s y ↦
    add_int (add_int (recursive result for x).1 (mul_int 2 (recursive result for y).2))
      (add_int (mul_int 3 (recursive result for y).1) (add_int (recursive result for s) (mul_int 3 (recursive result for x).2))) } }"#,
            "sum (deep n)";
        two_children_in_an_instance: [10, 26, 42, 58],
            r#"class Two a { one : a ; label : Int ; two : a }
data T = Leaf Int | Node (List (Two T))
instance Two T { one = Leaf 6 ; label = 4 ; two = Leaf 5 }
fn hidden (n : Nat) (t : T) : T = match n { Zero ↦ t; Suc m ↦ hidden m t }
fn row (n : Nat) : List (Two T) = match n { Zero ↦ Nil (Two T); Suc m ↦ Cons (Two T) Two_instance_T (row m) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0; Cons p more ↦ add_int (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)) (recursive result for more) } }"#,
            "add_int 10 (sum (hidden n (Node (row n))))";
        pairs_chosen_at_run_time_or_none: [6, 5, 14, 13],
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (match m { Zero ↦ Nil ((x : T) × T); Suc j ↦ Cons ((x : T) × T) (deep j, Leaf 4) (Nil ((x : T) × T)) }) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0; Cons p more ↦ add_int (add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)) (recursive result for more) } }"#,
            "add_int 5 (sum (deep n))";
        one_result_below_a_node_that_is_written_out: [2, 5, 8, 11],
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn kids (x : T) (y : T) : (x : T) × T = (x, y)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 4) (Cons ((x : T) × T) (Leaf 3, Leaf 2) (Nil ((x : T) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0; Cons p more ↦ add_int (recursive result for p).1 (recursive result for more) } }"#,
            "add_int 1 (sum (Node (Cons ((x : T) × T) (kids (deep n) (Leaf 5)) (Nil ((x : T) × T)))))";
        a_type_that_names_the_tree_before_the_child: [1, 28, 55, 82],
            r#"data Unused a = MkUnused Int
data T = Leaf Int | Node (List ((n : Unused T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((n : Unused T) × T) (MkUnused T 4, deep m) (Cons ((n : Unused T) × T) (MkUnused T 4, Leaf 3) (Nil ((n : Unused T) × T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 2; Cons p more ↦ add_int (recursive result for p).2 (mul_int 3 (recursive result for more)) } }"#,
            "sum (deep n)";
        a_type_that_names_the_tree_behind_the_child: [1, 28, 55, 82],
            r#"data Unused a = MkUnused Int
data T = Leaf Int | Node (List ((x : T) × Unused T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × Unused T) (deep m, MkUnused T 4) (Cons ((x : T) × Unused T) (Leaf 3, MkUnused T 4) (Nil ((x : T) × Unused T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 2; Cons p more ↦ add_int (recursive result for p).1 (mul_int 3 (recursive result for more)) } }"#,
            "sum (deep n)";
        a_name_for_a_number_that_takes_the_tree: [25, 54, 83, 112],
            r#"const Number (a : Type) : Type = Int
data T = Leaf Int | Node (List ((n : Number T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((n : Number T) × T) (4, deep m) (Cons ((n : Number T) × T) (4, Leaf 3) (Nil ((n : Number T) × T)))) }
fn sum (t : T) : (a : Int) × Int =
  match t { Leaf k ↦ (k, add_int k 7); Node c ↦ match c { Nil ↦ (1, 2); Cons p more ↦
    (add_int (recursive result for p).1 5, add_int (recursive result for p).2 (recursive result for more).1) } }"#,
            "add_int (sum (deep n)).1 (mul_int 3 (sum (deep n)).2)";
    }

    /// The child that is known only while the program runs, beside those that are written out.
    const ONE_LEAF: &str = "fn one_leaf (n : Nat) : T = match n { Zero ↦ Leaf 6; Suc _ ↦ Leaf 7 }";

    macro_rules! written_out_rows {
        ($($name:ident: $exits:expr, $helpers:literal, $arm:literal, $answer:literal;)*) => {$(
            #[test]
            fn $name() {
                let helpers = format!("{ONE_LEAF}\n{}", $helpers);
                let fold = list_of(
                    "(x : T) × T",
                    &helpers,
                    "(deep m, Leaf 4)",
                    "(Leaf 3, Leaf 2)",
                    $arm,
                );
                assert_exits(&fold, $answer, &$exits);
            }
        )*};
    }

    // SOURCE: the Architect's ruling `evt_1pjyqxtvj4xkg`. Durable invariant. MEASURED: both
    // lanes end with the stated codes, which were worked out from the numbers in the tree.
    // CLAIMED: a pair that the program writes out gives its children's results like one that
    // a function makes, also where a child is known only while the program runs. Such a
    // result is bound once, and the type of that binding names the pair. THE GAP: a fold
    // whose answer's type depends on the child is refused, wherever the pair comes from.
    written_out_rows! {
        a_written_out_pair_with_a_leaf_chosen_at_run_time: [16, 17, 17],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (one_leaf n, Leaf 5) (Nil ((x : T) × T))))";
        a_written_out_pair_with_a_tree_first: [11, 26, 41],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (deep n, Leaf 5) (Nil ((x : T) × T))))";
        a_written_out_pair_with_a_tree_second: [7, 37, 67],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (Leaf 5, deep n) (Nil ((x : T) × T))))";
        a_written_out_pair_under_a_name: [11, 26, 41],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "let q : (x : T) × T = (deep n, Leaf 5) in sum (Node (Cons ((x : T) × T) q (Nil ((x : T) × T))))";
        a_written_out_pair_from_a_function: [11, 26, 41],
            "fn two (x : T) (y : T) : (x : T) × T = (x, y)",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (two (deep n) (Leaf 5)) (Nil ((x : T) × T))))";
        a_written_out_pair_with_both_children_chosen_at_run_time: [13, 30, 45],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (deep n, one_leaf n) (Nil ((x : T) × T))))";
        a_written_out_pair_in_a_written_out_pair: [23, 38, 53],
            "",
            "add_int (recursive result for p).1 (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (Node (Cons ((x : T) × T) (deep n, Leaf 7) (Nil ((x : T) × T))), Leaf 4) (Nil ((x : T) × T))))";
        a_result_that_only_a_type_names: [7, 49, 49],
            "data Tagged (n : Int) : Type where { Tag : Int → Tagged n }\nfn untag (n : Int) (t : Tagged n) : Int = match t { Tag k ↦ k }",
            "let r : Int = (recursive result for p).1 in add_int (untag r (Tag r 5)) (mul_int 2 (recursive result for p).2)",
            "sum (Node (Cons ((x : T) × T) (one_leaf n, deep n) (Nil ((x : T) × T))))";
        a_result_that_the_type_of_a_binding_names: [3, 54, 54],
            "data Tagged (n : Int) : Type where { Tag : Int → Tagged n }\nfn untag (n : Int) (t : Tagged n) : Int = match t { Tag k ↦ k }",
            "let r : Int = (recursive result for p).1 in let v : Tagged r = Tag r (recursive result for p).2 in add_int (untag r v) (mul_int 2 (untag r v))",
            "sum (Node (Cons ((x : T) × T) (one_leaf n, deep n) (Nil ((x : T) × T))))";
    }

    #[test]
    fn three_written_out_children_with_two_chosen_at_run_time() {
        let fold = list_of(
            "(x : T) × ((y : T) × T)",
            ONE_LEAF,
            "(Leaf 4, (deep m, Leaf 6))",
            "(Leaf 3, (Leaf 2, Leaf 5))",
            "add_int (recursive result for p).1 (add_int (mul_int 2 (recursive result for p).2.1) (mul_int 3 (recursive result for p).2.2))",
        );
        let answer = "sum (Node (Cons ((x : T) × ((y : T) × T)) (deep n, (Leaf 5, one_leaf n)) (Nil ((x : T) × ((y : T) × T)))))";
        assert_exits(&fold, answer, &[29, 77, 167]);
    }

    rows! {
        results_with_a_proof_of_a_written_out_pair: [23, 47, 71],
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 4) (Nil ((x : T) × T))) }
fn proved (k : Int) : (x : Int) × Equal Int x x = (k, Refl)
fn sum (t : T) : (x : Int) × Equal Int x x =
  match t { Leaf k ↦ proved k; Node c ↦ match c { Nil ↦ proved 9; Cons p _ ↦
    proved (add_int (recursive result for p).1.1 (mul_int 2 (recursive result for p).2.1)) } }"#,
            "add_int (sum (deep n)).1 (mul_int 2 (sum (Node (Cons ((x : T) × T) (deep n, Leaf 5) (Nil ((x : T) × T))))).1)";
    }

    /// Each leaf divides 60 by its number, and only the first child's result is read. The
    /// number of the other child is -1, 0 and 1. A pair that is written out still computes
    /// both, so the zero stops the program in both lanes.
    #[test]
    fn a_fault_in_the_other_child_of_a_written_out_pair_stops_both_lanes() {
        let fold = format!(
            r#"data T = Leaf Int | Node (List ((x : T) × T))
{ONE_LEAF}
fn sum (t : T) : Int =
  match t {{ Leaf k ↦ div_int 60 k; Node c ↦ match c {{ Nil ↦ 0; Cons p _ ↦ (recursive result for p).1 }} }}"#
        );
        let answer = "sum (Node (Cons ((x : T) × T) (one_leaf n, Leaf (sub_int (int_of n) 1)) (Nil ((x : T) × T))))";
        let directory = program(&fold, answer);
        let built = native_build(directory.path());
        assert!(built.status.success(), "{built:?}");
        let native = || Command::new(directory.path().join("native/ken-starter"));
        let lanes: [(&str, &dyn Fn() -> Command); 2] = [
            ("ken run", &|| interpreter(directory.path())),
            ("native", &native),
        ];
        for (lane, command) in lanes {
            for (count, exit) in [(0, 10), (2, 8)] {
                let ended = command().args(vec!["x"; count]).output().unwrap();
                assert_eq!(
                    ended.status.code(),
                    Some(exit),
                    "{lane}, {count}: {ended:?}"
                );
            }
            let stopped = command().arg("x").output().unwrap();
            assert!(!stopped.status.success(), "{lane}: {stopped:?}");
            assert!(!stopped.stderr.is_empty(), "{lane}: {stopped:?}");
        }
    }

    /// Two children, of which one divides 12 by the number in its leaf, and that number is 2,
    /// 1 and 0 for no argument, one and two. Its result is read.
    #[test]
    fn a_fault_in_a_child_that_is_read_stops_both_lanes() {
        for (pair, part) in [("(Leaf by, Leaf 4)", 1), ("(Leaf 4, Leaf by)", 2)] {
            let fold = format!(
                r#"data T = Leaf Int | Node (List ((x : T) × T))
fn tree (n : Nat) (by : Int) : T =
  match n {{ Zero ↦ Node (Cons ((x : T) × T) {pair} (Nil ((x : T) × T))); Suc m ↦ tree m (sub_int by 1) }}
fn sum (t : T) : Int =
  match t {{ Leaf k ↦ div_int 12 k; Node c ↦ match c {{ Nil ↦ 0; Cons p _ ↦ (recursive result for p).{part} }} }}"#
            );
            let directory = program(&fold, "sum (tree n 2)");
            let built = native_build(directory.path());
            assert!(built.status.success(), "{fold}: {built:?}");
            let native = || Command::new(directory.path().join("native/ken-starter"));
            assert_lane_exits("ken run", || interpreter(directory.path()), &[6, 12]);
            assert_lane_exits("native", native, &[6, 12]);
            let stopped = native().args(["x"; 2]).output().unwrap();
            assert!(
                String::from_utf8_lossy(&stopped.stderr).contains("ken native trap"),
                "{fold}: {stopped:?}"
            );
            let stopped = interpreter(directory.path())
                .args(["x"; 2])
                .output()
                .unwrap();
            assert!(!stopped.status.success(), "{fold}: {stopped:?}");
        }
    }

    // Transition sentinel: native code that computes a whole pair of results retires it.
    // MEASURED: the program ends with the stated codes under `ken run` and is refused with a
    // code. CLAIMED: a use of the whole result is refused, and never taken for the result of
    // one child. THE GAP: one function that recurs.
    #[test]
    fn the_whole_result_in_a_function_that_recurs_does_not_build() {
        assert_refused_with(
            &list_of(
                "(x : T) × T",
                "fn mix (n : Nat) (q : (a : Int) × Int) : Int = match n { Zero ↦ add_int q.1 (mul_int 2 q.2); Suc m ↦ mix m q }",
                "(deep m, Leaf 4)",
                "(Leaf 3, Leaf 2)",
                "mix (Suc Zero) (recursive result for p)",
            ),
            "sum (deep n)",
            &[1, 16, 31, 46],
            "error[E0074]",
            "nested_lifted_ih_use",
        );
    }

    // Transition sentinel: native code for a fold over a container that answers functions
    // retires it. MEASURED and CLAIMED: as above, for a result that is applied where it is
    // read. THE GAP: one form; the checker refuses the like of it for one child.
    #[test]
    fn a_fold_that_answers_functions_does_not_build() {
        assert_refused_with(
            r#"data T = Leaf Int | Node (List ((x : T) × T))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (Cons ((x : T) × T) (deep m, Leaf 4) (Cons ((x : T) × T) (Leaf 3, Leaf 2) (Nil ((x : T) × T)))) }
fn sum (t : T) : Int → Int =
  match t { Leaf k ↦ λz. add_int z k; Node c ↦ match c { Nil ↦ λz. z; Cons p more ↦ λz. add_int ((recursive result for p).1 z) (mul_int 2 ((recursive result for p).2 (add_int z 1))) } }"#,
            "sum (deep n) 2",
            &[3, 17, 31, 45],
            "error[N0001]",
            "callee is not a closure",
        );
    }
}

/// A fold over a list of instances of `class`, whose field `value` holds the child.
fn instances_of(class: &str, fields: &str) -> String {
    format!(
        r#"const one : Int = 1
class Named a {{ {class} }}
data T = Leaf Int | Node (List (Named T))
instance Named T {{ {fields} }}
fn hidden (n : Nat) (t : T) : T = match n {{ Zero ↦ t; Suc m ↦ hidden m t }}
fn row (n : Nat) : List (Named T) = match n {{ Zero ↦ Nil (Named T); Suc m ↦ Cons (Named T) Named_instance_T (row m) }}
fn sum (t : T) : Int =
  match t {{ Leaf k ↦ k; Node c ↦ match c {{ Nil ↦ (0 : Int); Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) }} }}"#
    )
}

macro_rules! instance_rows {
    ($($name:ident: $exits:expr, $class:literal, $fields:literal;)*) => {$(
        #[test]
        fn $name() {
            let fold = instances_of($class, $fields);
            assert_exits(&fold, "add_int 10 (sum (hidden n (Node (row n))))", &$exits);
        }
    )*};
}

// Durable invariant. MEASURED: both lanes end with the stated codes, which were worked
// out from the numbers in the tree. CLAIMED: a pair with a proof behind the child is
// stored as the child alone, whoever wrote the pair type, and its result is the
// child's; an instance ends in such a pair, whatever its last field is. THE GAP: only a
// pair in a container can be asked for its result, so no program reads one that is the
// node's own field.
instance_rows! {
    a_child_in_the_only_field_of_an_instance: [10, 16, 28, 52],
        "value : a", "value = Leaf 6";
    a_child_in_the_last_field_of_an_instance: [10, 16, 28, 52],
        "label : Int ; value : a", "label = 4 ; value = Leaf 6";
    a_child_in_a_pair_in_the_last_field_of_an_instance: [10, 15, 25, 45],
        "label : Int ; value : (n : Int) × a", "label = 4 ; value = (8, Leaf 5)";
    a_child_before_the_proof_of_an_instance: [10, 17, 31, 59],
        "label : Int ; value : a ; fact : Equal Int label label",
        "label = 4 ; value = Leaf 7 ; fact = Proved";
    a_child_after_the_proof_of_an_instance: [10, 19, 37, 73],
        "fact : Equal Int one one ; value : a", "fact = Proved ; value = Leaf 9";
    a_child_after_a_label_and_a_proof_in_an_instance: [10, 15, 25, 45],
        "label : Int ; fact : Equal Int one one ; value : a",
        "label = 4 ; fact = Proved ; value = Leaf 5";
}

rows! {
    a_child_before_a_proof: [3, 32, 107],
        r#"data T = Leaf Int | Node (List ((c : Bool) × ((x : T) × Equal Bool c c)))
fn lab (b : Bool) (t : T) : (c : Bool) × ((x : T) × Equal Bool c c) = (b, (t, Refl))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons ((c : Bool) × ((x : T) × Equal Bool c c)) (lab True (deep m)) (Cons ((c : Bool) × ((x : T) × Equal Bool c c)) (lab True (Leaf (3 : Int))) (Nil ((c : Bool) × ((x : T) × Equal Bool c c))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (1 : Int) (add_int (mul_int 3 (recursive result for p)) (mul_int 2 (recursive result for more))) } }"#,
        "add_int (sum (deep n)) (mul_int 2 (sum (Node (Cons ((c : Bool) × ((x : T) × Equal Bool c c)) (lab True (Leaf (int_of n))) (Nil ((c : Bool) × ((x : T) × Equal Bool c c)))))))";
    an_optional_child_before_a_proof: [11, 19, 35, 67],
        r#"data T = Leaf Int | Node (Option ((c : Bool) × ((x : T) × Equal Bool c c)))
fn lab (b : Bool) (t : T) : (c : Bool) × ((x : T) × Equal Bool c c) = (b, (t, Refl))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Some ((c : Bool) × ((x : T) × Equal Bool c c)) (lab True (deep m))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some p ↦ add_int (7 : Int) (mul_int 2 (recursive result for p)) } }"#,
        "add_int 10 (sum (deep n))";
    // Stored as the pair of a number and the child, so its value alone looks like one
    // that has no proof.
    a_pair_with_the_child_before_a_proof: [11, 13, 17, 23],
        r#"const one : Int = 1
const Kid (a : Type) : Type = (q : (k : Int) × a) × Equal Int one one
data T = Leaf Int | Node (List (Kid T))
fn kid (k : Int) (t : T) : Kid T = ((k, t), Proved)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Kid T) (kid (8 : Int) (deep m)) (Cons (Kid T) (kid (9 : Int) (Leaf (int_of n))) (Nil (Kid T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }"#,
        "add_int 10 (sum (deep n))";
    a_pair_written_at_the_type_of_a_class: [11, 14, 17, 20],
        r#"class Named a { label : Int ; value : a }
data T = Leaf Int | Node (List (Named T))
fn mk (n : Int) (t : T) : Named T = (n, (t))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (1 : Int); Suc m ↦ Node (Cons (Named T) (mk (int_of n) (deep m)) (Cons (Named T) (mk 4 (Leaf 3)) (Nil (Named T)))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ (0 : Int); Cons p more ↦ add_int (recursive result for p) (recursive result for more) } }"#,
        "add_int 10 (sum (deep n))";
    a_proof_type_that_is_a_parameter: [11, 13, 15, 17],
        r#"const one : Int = 1
const Fact : Prop = Equal Int one one
data T (p : Prop) : Type where { Leaf : Int → T p; Node : Option ((x : T p) × p) → T p }
fn kid (t : T Fact) : (x : T Fact) × Fact = (t, Proved)
fn deep (n : Nat) : T Fact =
  match n { Zero ↦ Leaf Fact 1; Suc m ↦ Node Fact (Some ((x : T Fact) × Fact) (kid (deep m))) }
fn sum (t : T Fact) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { None ↦ (0 : Int); Some p ↦ add_int 2 (recursive result for p) } }"#,
        "add_int 10 (sum (deep n))";
}

// Transition sentinel: a lifted position inside a pair that the container's own
// constructor holds retires it. MEASURED: each program ends with the stated codes under
// `ken run`, worked out from the numbers in the tree, and is refused with a code.
// CLAIMED: the result is the child's, or the rest of the container's, also where the
// container and not the tree states the proof. THE GAP: a container of two parameters.
#[test]
fn a_container_that_holds_its_child_before_a_proof_does_not_build() {
    let folds = [
        (
            r#"const one : Int = 1
data Box a = MkBox Int ((x : a) × Equal Int one one)
data T = Leaf Int | Node (Box T)
fn kid (t : T) : (x : T) × Equal Int one one = (t, Proved)
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc m ↦ Node (MkBox T (int_of n) (kid (deep m))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { MkBox k p ↦ add_int k (recursive result for p) } }"#,
            [11, 12, 14, 17],
        ),
        (
            r#"const one : Int = 1
data Bag a = End | More a ((k : Int) × ((r : Bag a) × Equal Int one one))
data T = Leaf Int | Node (Bag T)
fn rest (k : Int) (r : Bag T) : (k : Int) × ((r : Bag T) × Equal Int one one) = (k, (r, Proved))
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf 1; Suc m ↦ Node (More T (deep m) (rest 3 (More T (Leaf (int_of n)) (rest 4 (End T))))) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { End ↦ 0; More x p ↦ add_int (recursive result for x) (mul_int 2 (recursive result for p)) } }"#,
            [11, 13, 17, 23],
        ),
        (
            r#"const one : Int = 1
data Seq (a : Type) : Type where { End : Seq a; More : a → (Nat → ((r : Seq a) × Equal Int one one)) → Seq a }
data T = Leaf Int | Node (Seq T)
fn rest (r : Seq T) : (r : Seq T) × Equal Int one one = (r, Proved)
fn tail (n : Nat) (i : Nat) : (r : Seq T) × Equal Int one one =
  rest (More T (Leaf (add_int (mul_int 5 (int_of n)) (int_of i))) (λj. rest (End T)))
fn deep (n : Nat) : T = match n { Zero ↦ Leaf 1; Suc m ↦ Node (More T (deep m) (tail n)) }
fn sum (t : T) : Int =
  match t { Leaf k ↦ k; Node c ↦ match c { End ↦ 0; More x f ↦ add_int (recursive result for x) ((recursive result for f) (Suc (Suc Zero))) } }"#,
            [11, 18, 30, 47],
        ),
    ];
    for (fold, exits) in &folds {
        assert_refused_with(
            fold,
            "add_int 10 (sum (deep n))",
            exits,
            "error[E0074]",
            "nested_lifted_ih_use",
        );
    }
}

/// A fold that stands in a part of a pair or in a field of a record, which a match
/// chooses while the program runs, and two folds in one call. The compiler counts the
/// folds of a function and gives each of them its results by its place in the checked
/// program, wherever the fold stands.
mod in_a_pair_a_record_or_a_call {
    use super::*;

    /// Two trees whose folds end differently, written out where they are used: a function
    /// that is used twice is kept, and then its fold does not stand in the pair.
    pub(super) const TREES: &str = r#"data T = Leaf Nat | Node Nat (List T)
fn row (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf n) (row m) }
fn sum (t : T) : Int =
  match t {
    Leaf k ↦ int_of k;
    Node k kids ↦ match kids {
      Nil ↦ int_of k;
      Cons x rest ↦ add_int (recursive result for x) (recursive result for rest)
    }
  }
data U = Tip | Fork Int (List U)
fn tips (n : Nat) : List U = match n { Zero ↦ Nil U; Suc m ↦ Cons U Tip (tips m) }
fn size (u : U) : Int =
  match u {
    Tip ↦ 1;
    Fork a kids ↦ add_int a (match kids {
      Nil ↦ 0;
      Cons x rest ↦ add_int (recursive result for x) (recursive result for rest)
    })
  }
record Two { one : Int, other : Int }
record Three { first : Int, rest : Two }
fn tens (t : Two) : Int = add_int t.one (mul_int 10 t.other)
"#;

    /// Reads both parts of the pair that `act` gives.
    const BOTH: &str = "add_int (pair_fst Int Int (act n)) (mul_int 10 (pair_snd Int Int (act n)))";

    #[track_caller]
    fn ends(act: &str, answer: &str, exits: [i32; 4]) {
        assert_exits(&format!("{TREES}{act}"), answer, &exits);
    }

    #[test]
    fn in_the_second_part_of_a_pair() {
        let act = r#"fn act (n : Nat) : Pair Int Int =
  match n { Zero ↦ mk_pair Int Int 1 2; Suc _ ↦ mk_pair Int Int 3 (size (Fork 3 (tips n))) }"#;
        ends(act, BOTH, [21, 43, 53, 63]);
    }

    #[test]
    fn in_the_first_part_of_a_pair() {
        let act = r#"fn act (n : Nat) : Pair Int Int =
  match n { Zero ↦ mk_pair Int Int (size (Fork 3 (tips n))) 2; Suc _ ↦ mk_pair Int Int 1 7 }"#;
        ends(
            act,
            &format!("add_int (int_of n) ({BOTH})"),
            [23, 72, 73, 74],
        );
    }

    #[test]
    fn in_both_parts_and_both_arms() {
        let act = r#"fn act (n : Nat) : Pair Int Int =
  match n { Zero ↦ mk_pair Int Int (size (Fork 3 (tips n))) (sum (Node n (row n))); Suc _ ↦ mk_pair Int Int (sum (Node n (row n))) (size (Fork 3 (tips n))) }"#;
        ends(act, BOTH, [3, 42, 55, 69]);
    }

    #[test]
    fn in_a_pair_written_with_its_type() {
        let act = r#"fn act (n : Nat) : (a : Int) × Int =
  match n { Zero ↦ (1, 2); Suc _ ↦ ((sum (Node n (row n))), (size (Fork 3 (tips n)))) }"#;
        ends(
            act,
            r#"add_int ((act n).1) (mul_int 10 ((act n).2))"#,
            [21, 42, 55, 69],
        );
    }

    #[test]
    fn in_a_record() {
        let act = r#"fn act (n : Nat) : Two =
  match n { Zero ↦ ({ one = 1, other = 2 } : Two); Suc _ ↦ ({ one = (sum (Node n (row n))), other = (size (Fork 3 (tips n))) } : Two) }"#;
        ends(act, r#"tens (act n)"#, [21, 42, 55, 69]);
    }

    #[test]
    fn in_a_record_in_a_record() {
        let act = r#"fn act (n : Nat) : Three =
  match n {
    Zero ↦ ({ first = 1, rest = ({ one = 2, other = 3 } : Two) } : Three);
    Suc _ ↦ ({ first = (sum (Node n (row n))), rest = ({ one = (size (Fork 3 (tips n))), other = (int_of n) } : Two) } : Three)
  }"#;
        ends(
            act,
            r#"add_int (act n).first (tens (act n).rest)"#,
            [33, 16, 30, 45],
        );
    }

    /// A match chooses the record that the projection reads.
    #[test]
    fn in_what_a_projection_reads() {
        let act = r#"fn act (n : Nat) : Two =
  match n {
    Zero ↦ ({ one = 1, other = 2 } : Two);
    Suc m ↦ ({ one = (match m { Zero ↦ ({ one = (sum (Node n (row n))), other = (size (Fork 3 (tips n))) } : Two); Suc _ ↦ ({ one = (size (Fork 3 (tips n))), other = (sum (Node n (row n))) } : Two) }).other, other = 6 } : Two)
  }"#;
        ends(act, r#"tens (act n)"#, [21, 64, 65, 69]);
    }

    #[test]
    fn the_same_fold_twice_in_a_pair() {
        let act = r#"fn act (n : Nat) : Pair Int Int =
  match n { Zero ↦ mk_pair Int Int 1 2; Suc m ↦ mk_pair Int Int (sum (Node n (row n))) (sum (Node m (row m))) }"#;
        ends(act, BOTH, [21, 2, 25, 59]);
    }

    /// A function out of a value gets both. Exchanged, they would end otherwise from one
    /// argument on.
    #[test]
    fn two_folds_in_one_call() {
        let act = r#"data Fn = MkFn (Int → Int → Int)
fn boxed (n : Nat) : Fn =
  match n { Zero ↦ MkFn (λa. λb. add_int (mul_int 2 a) b); Suc m ↦ MkFn (λa. λb. add_int (mul_int 3 a) b) }"#;
        ends(
            act,
            r#"match boxed n { MkFn f ↦ f (sum (Node n (row n))) (size (Fork 3 (tips n))) }"#,
            [3, 10, 20, 33],
        );
    }

    #[test]
    fn in_a_let_and_after_it() {
        let act = r#"data Fn = MkFn (Int → Int → Int)
fn boxed (n : Nat) : Fn =
  match n { Zero ↦ MkFn (λa. λb. add_int (mul_int 2 a) b); Suc m ↦ MkFn (λa. λb. add_int (mul_int 3 a) b) }"#;
        ends(
            act,
            r#"match boxed n { MkFn f ↦ let k : Int = f (sum (Node n (row n))) 1 in add_int (add_int k k) (size (Fork 3 (tips n))) }"#,
            [5, 18, 37, 62],
        );
    }

    /// A program that performs steps. `main` is the body of its procedure.
    #[track_caller]
    pub(super) fn says(definitions: &str, main: &str, runs: [(&str, i32); 4]) {
        let pure = "import Capability.Process.Exit (host_pure)";
        let steps = r#"import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, ResourceBracketOk,
    ResourceBracketBodyError, ResourceBracketReleaseError, ResourceBracketBodyAndReleaseError,
    withBuffer)"#;
        let head = HEAD.replace(pure, steps);
        assert_ne!(head, HEAD);
        let directory = program("", "0");
        let text = format!(
            r#"{head}{TREES}proc say (t : String) : HostIO AFull Unit visits [Console] = host_console AFull Unit (print_line t)
fn exit (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw n)
{definitions}

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  {main}
"#
        );
        std::fs::write(directory.path().join("program.ken"), text).unwrap();
        let built = native_build(directory.path());
        assert!(built.status.success(), "{built:?}");
        for (count, (stdout, exit)) in runs.into_iter().enumerate() {
            let native = Command::new(directory.path().join("native/ken-starter"));
            for mut lane in [interpreter(directory.path()), native] {
                let ended = lane.args(vec!["x"; count]).output().unwrap();
                let said = String::from_utf8_lossy(&ended.stdout);
                assert_eq!(
                    (&*said, ended.status.code()),
                    (stdout, Some(exit)),
                    "{count} arguments, {lane:?}: {ended:?}"
                );
                assert!(ended.stderr.is_empty(), "{lane:?}: {ended:?}");
            }
        }
    }

    #[test]
    fn in_a_pair_that_a_step_answers() {
        let definitions = r#"proc act (n : Nat) : HostIO AFull (Pair Int Int) visits [Console] =
  match n {
    Zero ↦ host_pure AFull (Pair Int Int) (mk_pair Int Int (size (Fork 3 (tips n))) 2);
    Suc _ ↦ host_bind AFull Unit (Pair Int Int) (say "some")
      (λ_. host_pure AFull (Pair Int Int) (mk_pair Int Int (sum (Node n (row n))) (size (Fork 3 (tips n)))))
  }"#;
        let main = r#"host_bind AFull (Pair Int Int) ExitCode (act (len (args_of input)))
    (λp. host_pure AFull ExitCode (exit (add_int (pair_fst Int Int p) (mul_int 10 (pair_snd Int Int p)))))"#;
        says(
            definitions,
            main,
            [("", 23), ("some\n", 42), ("some\n", 55), ("some\n", 69)],
        );
    }

    #[test]
    fn in_a_pair_that_a_later_step_reads() {
        let definitions = r#"fn act (n : Nat) : HostIO AFull (Pair Bool Int) =
  match n {
    Zero ↦ host_pure AFull (Pair Bool Int) (mk_pair Bool Int False (size (Fork 3 (tips n))));
    Suc _ ↦ host_pure AFull (Pair Bool Int) (mk_pair Bool Int True (sum (Node n (row n))))
  }"#;
        let main = r#"host_bind AFull (Pair Bool Int) ExitCode (act (len (args_of input)))
    (λp. host_bind AFull Unit ExitCode (say "read")
      (λ_. match pair_fst Bool Int p {
        True ↦ host_bind AFull Unit ExitCode (say "true")
          (λ_. host_pure AFull ExitCode (exit (pair_snd Bool Int p)));
        False ↦ host_pure AFull ExitCode (exit (pair_snd Bool Int p)) }))"#;
        says(
            definitions,
            main,
            [
                ("read\n", 3),
                ("read\ntrue\n", 2),
                ("read\ntrue\n", 5),
                ("read\ntrue\n", 9),
            ],
        );
    }

    /// The call stands in the body of another buffer (Steward, `front`).
    #[test]
    fn in_the_argument_of_a_call_that_opens_a_buffer() {
        let definitions = r#"const Body : Type = ResourceBodyResult Unit Int
const Closed : Type = Result ResourceError (ResourceBracketResult Unit Int)
fn ended (c : Closed) : Int =
  match c {
    Err _ ↦ 91;
    Ok b ↦ match b {
      ResourceBracketOk n ↦ n;
      ResourceBracketBodyError _ ↦ 92;
      ResourceBracketReleaseError _ ↦ 93;
      ResourceBracketBodyAndReleaseError _ _ ↦ 94 }
  }
proc inner (n : Int) : HostIO AFull Int visits [FS, Console] =
  host_bind AFull Closed Int
    (withBuffer AFull Unit Int 8 (λ_. host_pure AFull Body (ResourceBodyOk Unit Int n)))
    (λc. host_pure AFull Int (ended c))
proc outer (n : Nat) : HostIO AFull Closed visits [FS, Console] =
  withBuffer AFull Unit Int 8 (λ_. host_bind AFull Int Body (inner (size (Fork 3 (tips n))))
    (λe. host_pure AFull Body (ResourceBodyOk Unit Int e)))"#;
        let main = r#"host_bind AFull Closed ExitCode (outer (len (args_of input)))
    (λc. host_pure AFull ExitCode (exit (ended c)))"#;
        says(definitions, main, [("", 3), ("", 4), ("", 5), ("", 6)]);
    }
}

/// The children of a node are chosen where the node is written, by a `match` or an `if`.
mod children_chosen_at_run_time {
    use super::*;

    const TREE: &str = "data T = Leaf Int | Node (List T)\n";

    /// Reads the result of each child, and of the rest.
    const SUM: &str = r#"fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }
"#;

    /// Reads the result of the first child.
    const FIRST: &str = r#"fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p _ ↦ recursive result for p } }
"#;

    /// Reads the result of the first child, and looks whether there is another.
    const LOOK: &str = r#"fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0;
  Cons p more ↦ match more { Nil ↦ recursive result for p; Cons _ _ ↦ add_int (mul_int 10 (recursive result for p)) 4 } } }
"#;

    /// One child or two, for a number `k`.
    const LISTS: &str =
        "match k { Zero ↦ Cons T (Leaf 3) (Nil T); Suc j ↦ Cons T (Leaf 7) (Cons T (Leaf 5) (Nil T)) }";

    /// As [`LISTS`], and the rest of the second list is chosen again: it is empty for two
    /// arguments, and one child more for three.
    const RESTS: &str = "match k { Zero ↦ Cons T (Leaf 3) (Nil T); Suc j ↦ Cons T (Leaf 7) \
        (match j { Zero ↦ Nil T; Suc _ ↦ Cons T (Leaf 5) (Nil T) }) }";

    /// A leaf without an argument, and otherwise `node`, where `k` is one less.
    fn deep(node: &str) -> String {
        format!("fn deep (n : Nat) : T = match n {{ Zero ↦ Leaf 1; Suc k ↦ {node} }}\n")
    }

    #[track_caller]
    fn ends(definitions: [&str; 3], exits: &[i32]) {
        assert_exits(&definitions.concat(), "sum (deep n)", exits);
    }

    #[test]
    fn every_result_is_read() {
        ends([TREE, SUM, &deep(&format!("Node ({LISTS})"))], &[1, 3, 17]);
    }

    #[test]
    fn one_result_is_read() {
        ends([TREE, FIRST, &deep(&format!("Node ({LISTS})"))], &[1, 3, 7]);
    }

    #[test]
    fn the_rest_is_looked_at() {
        ends([TREE, LOOK, &deep(&format!("Node ({LISTS})"))], &[1, 3, 74]);
    }

    #[test]
    fn the_rest_is_chosen_too_and_every_result_is_read() {
        ends(
            [TREE, SUM, &deep(&format!("Node ({RESTS})"))],
            &[1, 3, 7, 17],
        );
    }

    #[test]
    fn the_rest_is_chosen_too_and_one_result_is_read() {
        ends(
            [TREE, FIRST, &deep(&format!("Node ({RESTS})"))],
            &[1, 3, 7, 7],
        );
    }

    #[test]
    fn the_rest_is_chosen_too_and_looked_at() {
        ends(
            [TREE, LOOK, &deep(&format!("Node ({RESTS})"))],
            &[1, 3, 7, 74],
        );
    }

    #[test]
    fn the_list_has_a_name() {
        let node = deep(&format!("let c : List T = {RESTS} in Node c"));
        ends([TREE, LOOK, &node], &[1, 3, 7, 74]);
    }

    #[test]
    fn a_function_gives_the_list() {
        let kids = format!(
            "fn kids (k : Nat) : List T = {RESTS}\n{}",
            deep("Node (kids k)")
        );
        ends([TREE, LOOK, &kids], &[1, 3, 7, 74]);
    }

    #[test]
    fn a_function_makes_the_node() {
        let wrap = format!(
            "fn wrap (c : List T) : T = Node c\n{}",
            deep(&format!("wrap ({LISTS})"))
        );
        ends([TREE, SUM, &wrap], &[1, 3, 17]);
    }

    #[test]
    fn an_option_of_a_child() {
        let fold = r#"data T = Leaf Int | Node (Option T)
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { None ↦ 4; Some p ↦ add_int 1 (recursive result for p) } }
"#;
        ends(
            [
                fold,
                "",
                &deep("Node (match k { Zero ↦ None T; Suc _ ↦ Some T (Leaf 5) })"),
            ],
            &[1, 4, 6],
        );
    }

    #[test]
    fn an_if_chooses() {
        let fold =
            format!("{SUM}fn first (n : Nat) : Bool = match n {{ Zero ↦ True; Suc _ ↦ False }}\n");
        let node = "Node (if first k then Cons T (Leaf 3) (Nil T) else Cons T (Leaf 7) (Cons T (Leaf 5) (Nil T)))";
        ends([TREE, &fold, &deep(node)], &[1, 3, 17]);
    }

    #[test]
    fn another_match_makes_the_choice() {
        let node = "Node (match (match k { Zero ↦ True; Suc _ ↦ False }) { True ↦ Cons T (Leaf 4) (Nil T); False ↦ Cons T (Leaf 3) (Nil T) })";
        ends([TREE, SUM, &deep(node)], &[1, 4, 3]);
    }

    /// The arms hold nodes whose children are chosen in their turn.
    #[test]
    fn a_choice_inside_a_chosen_list() {
        let node = r#"Node (match k {
  Zero ↦ Cons T (Node (match k { Zero ↦ Cons T (Leaf 4) (Nil T); Suc _ ↦ Nil T })) (Nil T);
  Suc j ↦ Cons T (Leaf 7) (Cons T (Node (match j { Zero ↦ Cons T (Leaf 5) (Nil T); Suc _ ↦ Nil T })) (Nil T)) })"#;
        ends([TREE, SUM, &deep(node)], &[1, 4, 17, 7]);
    }

    /// A container of the program, whose fold branches on a field beside the child.
    #[test]
    fn a_container_of_the_program() {
        let fold = r#"data Bag a = Empty | Hold Bool a (Bag a)
data T = Leaf Int | Node (Bag T)
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Empty ↦ 0;
  Hold b p more ↦ match b { True ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)); False ↦ recursive result for more } } }
"#;
        let node = r#"Node (match k { Zero ↦ Hold T True (Leaf 3) (Empty T);
  Suc j ↦ Hold T True (Leaf 7) (Hold T False (Leaf 9) (Hold T True (Leaf 5) (Empty T))) })"#;
        ends([fold, "", &deep(node)], &[1, 3, 17]);
    }

    /// The child stands one container deeper than the choice.
    #[test]
    fn a_list_inside_a_chosen_option() {
        let fold = r#"data T = Leaf Int | Node (Option (List T))
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { None ↦ 50;
  Some xs ↦ match xs { Nil ↦ 0; Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } } }
"#;
        let node = "Node (match k { Zero ↦ None (List T); Suc _ ↦ Some (List T) (Cons T (Leaf 7) (Cons T (Leaf 5) (Nil T))) })";
        ends([fold, "", &deep(node)], &[1, 50, 17]);
    }

    #[test]
    fn an_option_inside_a_chosen_list() {
        let fold = r#"data T = Leaf Int | Node (List (Option T))
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 50;
  Cons o _ ↦ match o { None ↦ 3; Some p ↦ add_int 1 (recursive result for p) } } }
"#;
        let node = "Node (match k { Zero ↦ Nil (Option T); Suc _ ↦ Cons (Option T) (Some T (Leaf 5)) (Nil (Option T)) })";
        ends([fold, "", &deep(node)], &[1, 50, 6]);
    }

    /// No arm holds a child, and each holds a function: the choice goes straight into the
    /// fold, since a function cannot stand in a value that is computed first.
    #[test]
    fn arms_that_hold_a_function_and_no_child() {
        let fold = r#"data Bag a = Empty (Int → Int) | Hold a (Bag a)
data T = Leaf Int | Node (Bag T)
fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Empty f ↦ f 4;
  Hold p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }
"#;
        let node = "Node (match k { Zero ↦ Empty T (λx. add_int x 1); Suc _ ↦ Empty T (λx. mul_int x 5) })";
        ends([fold, "", &deep(node)], &[1, 5, 20]);
    }

    /// Every case of the fold reads a value that stands outside the tree.
    #[test]
    fn the_fold_reads_a_value_from_outside() {
        let fold = r#"fn sum (w : Int) (t : T) : Int = match t { Leaf k ↦ add_int k w; Node c ↦ match c { Nil ↦ w;
  Cons p more ↦ add_int (recursive result for p) (mul_int 2 (recursive result for more)) } }
"#;
        let definitions = [TREE, fold, &deep(&format!("Node ({LISTS})"))].concat();
        assert_exits(&definitions, "sum (int_of n) (deep n)", &[1, 6, 31]);
    }

    #[test]
    fn ten_arms() {
        let mut arms = "Cons T (Leaf 20) (Nil T)".to_string();
        for (depth, value) in (0..9).rev().zip((11..20).rev()) {
            let (number, less) = (
                "k".to_string() + &"j".repeat(depth),
                "k".to_string() + &"j".repeat(depth + 1),
            );
            arms = format!(
                "match {number} {{ Zero ↦ Cons T (Leaf {value}) (Nil T); Suc {less} ↦ {arms} }}"
            );
        }
        let exits = [1, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 20];
        ends([TREE, SUM, &deep(&format!("Node ({arms})"))], &exits);
    }

    /// The node is written out in the call, so its case is chosen while compiling, and the
    /// fold over the list stands directly on the choice.
    #[track_caller]
    fn known(definitions: &[&str], children: &str, exits: &[i32]) {
        let node = format!("fn deep (n : Nat) : T = Node ({children})\n");
        let definitions = [&definitions.concat(), &node[..]].concat();
        assert_exits(&definitions, "sum (deep n)", exits);
    }

    #[test]
    fn of_a_known_node() {
        let children = "match n { Zero ↦ Cons T (Leaf 9) (Nil T); Suc k ↦ Cons T (Leaf 3) \
            (match k { Zero ↦ Nil T; Suc _ ↦ Cons T (Leaf 4) (Nil T) }) }";
        known(&[TREE, SUM], children, &[9, 3, 11]);
    }

    #[test]
    fn of_a_known_node_that_are_only_counted() {
        let count = "fn sum (t : T) : Int = match t { Leaf k ↦ k; Node c ↦ match c { Nil ↦ 0; \
            Cons _ more ↦ add_int 1 (recursive result for more) } }\n";
        let children = "match n { Zero ↦ Cons T (Leaf 9) (Nil T); \
            Suc _ ↦ Cons T (Leaf 3) (Cons T (Leaf 4) (Nil T)) }";
        known(&[TREE, count], children, &[1, 2, 2]);
    }

    #[test]
    fn of_a_known_node_with_a_variable_as_the_rest() {
        let node = r#"fn deep (n : Nat) (r : List T) : T =
  Node (match n { Zero ↦ Cons T (Leaf 9) (Nil T); Suc _ ↦ Cons T (Leaf 3) r })
"#;
        assert_exits(
            &[TREE, SUM, node].concat(),
            "sum (deep n (match n { Zero ↦ Nil T; Suc k ↦ Cons T (Leaf (int_of n)) (Nil T) }))",
            &[9, 5, 7],
        );
    }

    #[test]
    fn of_a_known_node_with_a_call_as_the_rest() {
        let kids = "fn kids (n : Nat) : List T = \
            match n { Zero ↦ Nil T; Suc m ↦ Cons T (Leaf 2) (kids m) }\n";
        let children =
            "match n { Zero ↦ Cons T (Leaf 9) (Nil T); Suc k ↦ Cons T (Leaf 3) (kids k) }";
        known(&[TREE, SUM, kids], children, &[9, 3, 7, 15]);
    }

    /// One arm is no constructor at all, first or last.
    #[test]
    fn of_a_known_node_with_a_call_as_an_arm() {
        let kids = "fn kids (n : Nat) : List T = \
            match n { Zero ↦ Cons T (Leaf 6) (Nil T); Suc m ↦ Cons T (Leaf 2) (kids m) }\n";
        let last = "match n { Zero ↦ Cons T (Leaf 9) (Nil T); Suc k ↦ kids k }";
        known(&[TREE, SUM, kids], last, &[9, 6, 14]);
        let first = "match n { Zero ↦ kids n; Suc _ ↦ Cons T (Leaf 9) (Nil T) }";
        known(&[TREE, SUM, kids], first, &[6, 9, 9]);
    }

    #[test]
    fn of_a_known_node_chosen_by_another_match() {
        let children = "match (match n { Zero ↦ True; Suc _ ↦ False }) \
            { True ↦ Cons T (Leaf 4) (Nil T); False ↦ Cons T (Leaf 3) (Nil T) }";
        known(&[TREE, SUM], children, &[4, 3, 3]);
    }

    #[test]
    fn one_known_node_deeper() {
        let children = "Cons T (Node (match n { Zero ↦ Cons T (Leaf 4) (Nil T); \
            Suc _ ↦ Cons T (Leaf 3) (Cons T (Leaf 5) (Nil T)) })) (Nil T)";
        known(&[TREE, SUM], children, &[4, 13, 13]);
    }

    /// The node is written in the body of a function that calls itself.
    #[test]
    fn of_a_known_node_in_a_recursive_function() {
        let all = format!(
            "{}fn all (n : Nat) : Int = match n {{ Zero ↦ 1; Suc k ↦ add_int (sum (Node (match k {{ \
             Zero ↦ Cons T (Leaf 3) (Nil T); Suc _ ↦ Cons T (deep k) (Nil T) }}))) (all k) }}\n",
            deep(&format!("Node ({LISTS})"))
        );
        assert_exits(&[TREE, SUM, &all].concat(), "all n", &[1, 4, 7, 24]);
    }

    #[test]
    fn of_a_known_node_in_ten_arms() {
        let mut arms = "Cons T (Leaf 20) (Nil T)".to_string();
        for (depth, value) in (0..9).rev().zip((11..20).rev()) {
            let (number, less) = (
                "n".to_string() + &"j".repeat(depth),
                "n".to_string() + &"j".repeat(depth + 1),
            );
            arms = format!(
                "match {number} {{ Zero ↦ Cons T (Leaf {value}) (Nil T); Suc {less} ↦ {arms} }}"
            );
        }
        known(
            &[TREE, SUM],
            &arms,
            &[11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 20],
        );
    }

    /// The division stands in one arm, and is by zero for two arguments, where that arm is
    /// taken, and for no other number.
    #[test]
    fn a_division_stops_only_in_the_arm_that_is_taken() {
        let fold = r#"fn deep (n : Nat) (by : Int) : T = match n { Zero ↦ Leaf 1; Suc k ↦ Node (match k {
  Zero ↦ Cons T (Leaf 3) (Nil T); Suc _ ↦ Cons T (Leaf (div_int 8 by)) (Nil T) }) }"#;
        let directory = program(
            &[TREE, SUM, fold].concat(),
            "sum (deep n (sub_int (mul_int 2 (int_of n)) (match n { Zero ↦ 0; Suc k ↦ match k { Zero ↦ 2; Suc j ↦ match j { Zero ↦ 4; Suc _ ↦ 2 } } })))",
        );
        let built = native_build(directory.path());
        assert!(built.status.success(), "{built:?}");
        let native = || Command::new(directory.path().join("native/ken-starter"));
        for (count, exit) in [(0, 1), (1, 3), (3, 2)] {
            for mut lane in [interpreter(directory.path()), native()] {
                let ended = lane.args(vec!["x"; count]).output().unwrap();
                assert_eq!(
                    ended.status.code(),
                    Some(exit),
                    "{count} arguments: {ended:?}"
                );
                assert!(ended.stderr.is_empty(), "{count} arguments: {ended:?}");
            }
        }
        let stopped = native().args(["x"; 2]).output().unwrap();
        assert!(
            String::from_utf8_lossy(&stopped.stderr).contains("ken native trap"),
            "{stopped:?}"
        );
        assert!(!interpreter(directory.path())
            .args(["x"; 2])
            .output()
            .unwrap()
            .status
            .success());
    }
}

/// A fold whose tree keeps its children in a container, in the body of a buffer that
/// stands in the body of another. Its number is an operand there: it goes to the place
/// that asks for it and has no part in how a buffer ends.
///
/// MEASURED: both lanes end with the stated code for no argument up to three; the number
/// is another one for each count. CLAIMED: how deep the buffers nest does not decide
/// whether such a fold builds. THE GAP: at most three buffers, and no fold that performs
/// steps itself; the front end refuses one over such a tree.
mod in_a_buffer_inside_another {
    use super::in_a_pair_a_record_or_a_call::says;

    const BUFFERS: &str = r#"const Body : Type = ResourceBodyResult Unit Int
const Closed : Type = Result ResourceError (ResourceBracketResult Unit Int)
fn ended (c : Closed) : Int =
  match c {
    Err _ ↦ 91;
    Ok b ↦ match b {
      ResourceBracketOk n ↦ n;
      ResourceBracketBodyError _ ↦ 92;
      ResourceBracketReleaseError _ ↦ 93;
      ResourceBracketBodyAndReleaseError _ _ ↦ 94 }
  }
fn done (n : Int) : HostIO AFull Body = host_pure AFull Body (ResourceBodyOk Unit Int n)
"#;

    /// The first number of each child of a tree, and the sum of a list.
    const COPY: &str = r#"fn copy (t : T) : List Int =
  match t {
    Leaf k ↦ Cons Int (int_of k) (Nil Int);
    Node k kids ↦ match kids {
      Nil ↦ Nil Int;
      Cons x rest ↦ match (recursive result for x) {
        Nil ↦ (recursive result for rest);
        Cons h _ ↦ Cons Int h (recursive result for rest) }
    }
  }
fn total (l : List Int) : Int = match l { Nil ↦ 1; Cons h r ↦ add_int h (total r) }
"#;

    /// A loop that opens a buffer for each number and folds `t` in every step.
    const LOOP: &str = r#"fn nums (n : Nat) : List Int = match n { Zero ↦ Nil Int; Suc m ↦ Cons Int (int_of n) (nums m) }
proc go_over (xs : List Int) (t : T) : HostIO AFull Int visits [FS, Console] =
  match xs {
    Nil ↦ host_pure AFull Int (sum t);
    Cons h r ↦ host_bind AFull Closed Int (withBuffer AFull Unit Int 8 (λ_. done (add_int h (sum t))))
      (λc. host_bind AFull Int Int (go_over r t) (λe. host_pure AFull Int (add_int (ended c) (mul_int 2 e))))
  }
"#;

    /// A procedure `name` that runs `body` with a buffer and answers what `body` answers.
    fn buffer(name: &str, body: &str) -> String {
        format!(
            r#"proc {name} (n : Nat) : HostIO AFull Int visits [FS, Console] =
  host_bind AFull Closed Int (withBuffer AFull Unit Int 8 (λ_. {body}))
    (λc. host_pure AFull Int (ended c))
"#
        )
    }

    /// The body that performs `first` and goes on with `then`, which names its answer `e`.
    fn step(first: &str, then: &str) -> String {
        format!("host_bind AFull Int Body ({first} n) (λe. {then})")
    }

    /// Runs `outer` with the count of the arguments.
    #[track_caller]
    fn ends(definitions: &[String], exits: [i32; 4]) {
        let main = r#"host_bind AFull Int ExitCode (outer (len (args_of input)))
    (λr. host_pure AFull ExitCode (exit r))"#;
        says(
            &format!("{BUFFERS}{}", definitions.concat()),
            main,
            exits.map(|exit| ("", exit)),
        );
    }

    #[test]
    fn a_fold_in_the_inner_body() {
        ends(
            &[
                buffer("inner", "done (add_int 10 (sum (Node n (row n))))"),
                buffer("outer", &step("inner", "done e")),
            ],
            [10, 12, 15, 19],
        );
    }

    #[test]
    fn a_fold_in_each_of_the_two_bodies() {
        ends(
            &[
                buffer("inner", "done (size (Fork 3 (tips n)))"),
                buffer(
                    "outer",
                    &step(
                        "inner",
                        "done (add_int (mul_int 10 e) (sum (Node n (row n))))",
                    ),
                ),
            ],
            [30, 42, 55, 69],
        );
    }

    #[test]
    fn a_fold_in_each_of_three_bodies() {
        ends(
            &[
                buffer("inner", "done (size (Fork 3 (tips n)))"),
                buffer(
                    "middle",
                    &step(
                        "inner",
                        "done (add_int (mul_int 10 e) (sum (Node n (row n))))",
                    ),
                ),
                buffer(
                    "outer",
                    &step("middle", "done (add_int e (size (Fork 100 (tips n))))"),
                ),
            ],
            [130, 143, 157, 172],
        );
    }

    /// The result for the first child is not used, so this fold has none for a child in a
    /// container.
    #[test]
    fn a_fold_that_uses_the_rest_alone() {
        let last = r#"fn last (t : T) : Int =
  match t {
    Leaf k ↦ int_of k;
    Node k kids ↦ match kids { Nil ↦ add_int 3 (int_of k); Cons x rest ↦ add_int 2 (recursive result for rest) }
  }
"#;
        ends(
            &[
                last.to_string(),
                buffer("inner", "done (last (Node n (row n)))"),
                buffer("outer", &step("inner", "done e")),
            ],
            [3, 6, 9, 12],
        );
    }

    /// The body of the buffer goes on by what the fold answers. The first child is known,
    /// so the front end binds the rest of the fold as a `let` does.
    #[test]
    fn a_fold_that_a_match_looks_at() {
        ends(
            &[
                COPY.to_string(),
                buffer(
                    "inner",
                    "match copy (Node n (Cons T (Node n (row n)) (row n))) { Nil ↦ done 5; Cons h t ↦ done (add_int h (total t)) }",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [5, 3, 6, 10],
        );
    }

    /// The fold makes the list that a loop of steps goes over.
    #[test]
    fn a_fold_that_is_the_argument_of_a_loop() {
        let each = r#"proc each (xs : List Int) : HostIO AFull Int visits [FS, Console] =
  match xs {
    Nil ↦ host_pure AFull Int 1;
    Cons h t ↦ host_bind AFull Closed Int (withBuffer AFull Unit Int 8 (λ_. done h))
      (λc. host_bind AFull Int Int (each t) (λr. host_pure AFull Int (add_int (ended c) (mul_int 2 r))))
  }
"#;
        ends(
            &[
                COPY.to_string(),
                each.to_string(),
                buffer(
                    "inner",
                    "host_bind AFull Int Body (each (copy (Node n (row n)))) (λe. done e)",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [1, 3, 8, 19],
        );
    }

    /// What the loop answers is bound as the value of a `let` is, and it performs steps.
    #[test]
    fn a_loop_that_folds_in_every_step() {
        ends(
            &[
                LOOP.to_string(),
                buffer(
                    "inner",
                    "host_bind AFull Int Body (go_over (nums n) (Node n (row n))) (λe. done (add_int e 1))",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [1, 8, 40, 147],
        );
    }

    #[test]
    fn a_fold_that_a_match_looks_at_after_a_loop() {
        ends(
            &[
                COPY.to_string(),
                LOOP.to_string(),
                buffer(
                    "inner",
                    "host_bind AFull Int Body (go_over (nums n) (Leaf n)) (λe. match copy (Node n (Cons T (Node n (row n)) (row n))) { Nil ↦ done (add_int e 3); Cons h t ↦ done (add_int e (total t)) })",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [3, 6, 22, 63],
        );
    }

    #[test]
    fn a_fold_that_a_match_looks_at_before_a_loop() {
        ends(
            &[
                COPY.to_string(),
                LOOP.to_string(),
                buffer(
                    "inner",
                    "match copy (Node n (Cons T (Node n (row n)) (row n))) { Nil ↦ done 4; Cons h t ↦ host_bind AFull Int Body (go_over t (Leaf n)) (λe. done (add_int h e)) }",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [4, 5, 20, 59],
        );
    }

    #[test]
    fn a_fold_whose_number_is_used_twice() {
        ends(
            &[
                buffer(
                    "inner",
                    "let k : Int = sum (Node n (row n)) in done (add_int 10 (add_int k k))",
                ),
                buffer("outer", &step("inner", "done e")),
            ],
            [10, 14, 20, 28],
        );
    }

    /// One buffer: the fold answers a Bool, which the body looks at.
    #[test]
    fn a_fold_that_decides_what_the_body_of_one_buffer_does() {
        let low = r#"fn both (a : Bool) (b : Bool) : Bool = match a { True ↦ b; False ↦ False }
fn low (t : T) : Bool =
  match t {
    Leaf k ↦ leq_int (int_of k) 1;
    Node k kids ↦ match kids { Nil ↦ True; Cons x rest ↦ both (recursive result for x) (recursive result for rest) }
  }
"#;
        ends(
            &[
                low.to_string(),
                buffer("outer", "match low (Node n (row n)) { True ↦ done (add_int 5 (int_of n)); False ↦ done (add_int 6 (int_of n)) }"),
            ],
            [5, 6, 8, 9],
        );
    }
}

/// A fold over such a tree stands in an argument of the call that a loop makes of itself.
/// Rows of LANG-NATIVE-FOLD-IN-A-REPEATED-CALL (Architect `evt_5rydh78hrs07x`).
///
/// CLAIMED beside what every row claims: the arguments of a call run before it, so a fold
/// in one is no part of the call, however deep such calls stand in each other's arguments.
/// `two_folds_in_one_round_are_refused` is a transition sentinel. THE GAP: a call whose
/// answer is matched is still active in the arms; no program is known whose fold gets
/// there under it.
mod in_a_call_that_a_loop_makes_of_itself {
    use super::in_a_pair_a_record_or_a_call::{says, TREES};
    use super::*;

    const MANY: &str = r#"fn many (n : Nat) : List T = match n { Zero ↦ Nil T; Suc m ↦ Cons T (Node n (row n)) (many m) }
"#;

    /// `total` starts with every tree and the number 10.
    #[track_caller]
    fn ends(total: &str, exits: [i32; 4]) {
        ends_with(total, "total (many (Suc n)) 10", exits);
    }

    #[track_caller]
    fn ends_with(definitions: &str, answer: &str, exits: [i32; 4]) {
        let answer = format!("mod_int ({answer}) 200");
        assert_exits(&format!("{TREES}{MANY}{definitions}"), &answer, &exits);
    }

    /// The loop `total`, whose next turn is `next`.
    fn total(next: &str) -> String {
        format!(
            "fn total (trees : List T) (s : Int) : Int =
  match trees {{ Nil ↦ s; Cons t more ↦ {next} }}"
        )
    }

    const SUM: &str = "total more (add_int s (sum t))";

    #[test]
    fn a_running_total() {
        ends(&total(SUM), [12, 17, 26, 40]);
    }

    #[test]
    fn the_same_tree_in_each_turn() {
        let again = r#"fn again (left : Nat) (t : T) (s : Int) : Int =
  match left { Zero ↦ s; Suc m ↦ again m t (add_int s (sum t)) }"#;
        ends_with(again, "again (Suc n) (Node n (row n)) 10", [10, 14, 25, 46]);
    }

    #[test]
    fn under_a_choice() {
        ends(
            &total("total more (match leq_int s 12 { True ↦ add_int s (sum t); False ↦ s })"),
            [12, 15, 19, 24],
        );
    }

    #[test]
    fn a_loop_that_calls_another_one() {
        let again = r#"
fn again (trees : List T) (s : Int) : Int =
  match trees { Nil ↦ s; Cons t more ↦ again more (total more (add_int s (sum t))) }"#;
        ends_with(
            &(total(SUM) + again),
            "again (many (Suc n)) 10",
            [12, 19, 35, 65],
        );
    }

    /// The loop hands on a `Two`. `next` makes the next one of `p`.
    #[track_caller]
    fn hands_on(more: &str, next: &str, exits: [i32; 4]) {
        let definitions = format!(
            "{more}
fn go (left : Nat) (t : T) (p : Two) : Int =
  match left {{ Zero ↦ add_int p.one (mul_int 10 p.other); Suc m ↦ go m t ({next}) }}"
        );
        let answer = "go (Suc n) (Node n (row n)) ({ one = 1, other = 2 } : Two)";
        ends_with(&definitions, answer, exits);
    }

    #[test]
    fn in_a_field_of_a_record() {
        hands_on(
            "",
            "{ one = add_int p.other (sum t), other = p.one } : Two",
            [12, 43, 72, 19],
        );
    }

    #[test]
    fn as_the_second_field_of_a_record() {
        hands_on("", "{ one = p.one, other = sum t } : Two", [1, 21, 51, 91]);
    }

    #[test]
    fn in_a_record_that_reads_nothing_of_the_last_turn() {
        hands_on("", "{ one = sum t, other = 3 } : Two", [30, 32, 35, 39]);
    }

    #[test]
    fn in_a_let_before_the_record() {
        let next = "let k : Int = sum t in ({ one = add_int p.other k, other = p.one } : Two)";
        hands_on("", next, [12, 43, 72, 19]);
    }

    #[test]
    fn in_a_function_that_makes_the_record() {
        let step = r#"fn step (t : T) (p : Two) : Two =
  ({ one = add_int p.other (sum t), other = p.one } : Two)"#;
        hands_on(step, "step t p", [12, 43, 72, 19]);
    }

    #[test]
    fn in_a_value_of_a_data_type() {
        let go = r#"data Both = MkBoth Int Int
fn go (left : Nat) (t : T) (p : Both) : Int =
  match left {
    Zero ↦ match p { MkBoth x y ↦ add_int x (mul_int 2 y) };
    Suc m ↦ go m t (MkBoth (add_int (match p { MkBoth _ y ↦ y }) (sum t)) 3)
  }"#;
        ends_with(
            go,
            "go (Suc n) (Node n (row n)) (MkBoth 1 2)",
            [8, 11, 14, 18],
        );
    }

    // The loop's own call stands in an argument of its own call.

    #[test]
    fn a_call_in_an_argument_of_the_call() {
        ends(
            &total("total more (total more (add_int s (sum t)))"),
            [12, 19, 37, 78],
        );
    }

    #[test]
    fn two_calls_side_by_side_in_an_argument() {
        ends(
            &total("total more (add_int (total more s) (total more (sum t)))"),
            [12, 21, 52, 150],
        );
    }

    /// Each function holds a fold, since a call of one without a fold needs no marker.
    #[test]
    fn two_functions_that_call_each_other_so() {
        let both = r#"fn left (trees : List T) (s : Int) : Int =
  match trees { Nil ↦ add_int s 1; Cons t more ↦ right more (left more (add_int s (sum t))) }
fn right (trees : List T) (s : Int) : Int =
  match trees { Nil ↦ add_int s 2; Cons t more ↦ left more (right more (add_int s (sum t))) }"#;
        ends_with(both, "left (many (Suc n)) 10", [15, 25, 49, 102]);
    }

    #[test]
    fn a_call_in_an_argument_whose_answer_is_matched() {
        let option = r#"fn total (trees : List T) (s : Int) : Option Int =
  match trees {
    Nil ↦ Some Int s;
    Cons t more ↦ total more (match total more (add_int s (sum t)) { None ↦ 0; Some a ↦ add_int a 1 })
  }
fn front (x : Option Int) : Int = match x { None ↦ 0; Some a ↦ a }"#;
        ends_with(option, "front (total (many (Suc n)) 10)", [13, 22, 44, 93]);
    }

    /// The marker's other side: the fold stands after the call, in an arm of a match on
    /// what the call answers.
    #[test]
    fn a_fold_in_an_arm_of_a_match_on_the_answer() {
        let option = r#"fn total (trees : List T) : Option Int =
  match trees {
    Nil ↦ None Int;
    Cons t more ↦ match total more { None ↦ Some Int 1; Some a ↦ Some Int (add_int a (sum t)) }
  }
fn front (x : Option Int) : Int = match x { None ↦ 0; Some a ↦ a }"#;
        ends_with(option, "front (total (many (Suc n)))", [1, 6, 15, 29]);
    }

    // Loops that perform steps.

    /// The loop `over`, whose next turn is `next`. It exits with its number.
    #[track_caller]
    fn performs(next: &str, runs: [(&str, i32); 4]) {
        let over = format!(
            "{MANY}proc over (trees : List T) (s : Int) : HostIO AFull ExitCode visits [FS, Console] =
  match trees {{ Nil ↦ host_pure AFull ExitCode (exit s); Cons t more ↦ {next} }}"
        );
        says(&over, "over (many (Suc (len (args_of input)))) 10", runs);
    }

    #[test]
    fn a_procedure_without_a_step() {
        performs(
            "over more (add_int s (sum t))",
            [("", 12), ("", 17), ("", 26), ("", 40)],
        );
    }

    #[test]
    fn after_a_write() {
        performs(
            r#"host_bind AFull Unit ExitCode (say "tree") (λ_. over more (add_int s (sum t)))"#,
            [
                ("tree\n", 12),
                ("tree\ntree\n", 17),
                ("tree\ntree\ntree\n", 26),
                ("tree\ntree\ntree\ntree\n", 40),
            ],
        );
    }

    #[test]
    fn in_a_let_before_a_write() {
        performs(
            r#"let v : Int = sum t in host_bind AFull Unit ExitCode (say "tree") (λ_. over more (add_int s v))"#,
            [
                ("tree\n", 12),
                ("tree\ntree\n", 17),
                ("tree\ntree\ntree\n", 26),
                ("tree\ntree\ntree\ntree\n", 40),
            ],
        );
    }

    #[test]
    fn after_a_buffer() {
        performs(
            r#"host_bind AFull (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode
      (withBuffer AFull Unit Unit 8 (λ_. host_bind AFull Unit (ResourceBodyResult Unit Unit) (say "body")
        (λ_. host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit))))
      (λ_. over more (add_int s (sum t)))"#,
            [
                ("body\n", 12),
                ("body\nbody\n", 17),
                ("body\nbody\nbody\n", 26),
                ("body\nbody\nbody\nbody\n", 40),
            ],
        );
    }

    #[test]
    fn in_a_loop_in_a_buffer_inside_another() {
        let definitions = r#"const Body : Type = ResourceBodyResult Unit Int
const Closed : Type = Result ResourceError (ResourceBracketResult Unit Int)
fn ended (c : Closed) : Int = match c { Err _ ↦ 201; Ok b ↦ match b { ResourceBracketOk n ↦ n; ResourceBracketBodyError _ ↦ 202; ResourceBracketReleaseError _ ↦ 203; ResourceBracketBodyAndReleaseError _ _ ↦ 204 } }
proc over (left : Nat) (t : T) (s : Int) : HostIO AFull Body visits [FS] =
  match left { Zero ↦ host_pure AFull Body (ResourceBodyOk Unit Int s); Suc m ↦ over m t (add_int s (sum t)) }
proc inner (n : Nat) : HostIO AFull Closed visits [FS] = withBuffer AFull Unit Int 8 (λ_. over n (Node n (row n)) 4)
proc outer (n : Nat) : HostIO AFull Closed visits [FS] =
  withBuffer AFull Unit Int 8 (λ_. host_bind AFull Closed Body (inner n) (λc. host_pure AFull Body (ResourceBodyOk Unit Int (ended c))))"#;
        says(
            definitions,
            "host_bind AFull Closed ExitCode (outer (len (args_of input))) (λc. host_pure AFull ExitCode (exit (ended c)))",
            [("", 4), ("", 6), ("", 14), ("", 31)],
        );
    }

    #[test]
    fn a_performed_call_and_then_another_with_its_answer() {
        let each = format!(
            r#"{MANY}proc each (trees : List T) (s : Int) : HostIO AFull Int visits [Console] =
  match trees {{
    Nil ↦ host_pure AFull Int s;
    Cons t more ↦ host_bind AFull Unit Int (say "x") (λ_.
      host_bind AFull Int Int (each more (add_int s (sum t))) (λa. each more (add_int a 1)))
  }}"#
        );
        says(
            &each,
            "host_bind AFull Int ExitCode (each (many (Suc (len (args_of input)))) 1) (λn. host_pure AFull ExitCode (exit (mod_int n 200)))",
            [("x\n", 4), ("x\nx\nx\n", 13), ("x\nx\nx\nx\nx\nx\nx\n", 35), ("x\nx\nx\nx\nx\nx\nx\nx\nx\nx\nx\nx\nx\nx\nx\n", 84)],
        );
    }

    /// Two folds in sequence are two roots of one function, and a call of it cannot say
    /// which one it enters. A repair of that split retires this row.
    #[test]
    fn two_folds_in_one_round_are_refused() {
        let both = total("total more (add_int (add_int s (sum t)) (mul_int 2 (sum t)))");
        assert_refused_with(
            &format!("{TREES}{MANY}{both}"),
            "mod_int (total (many (Suc n)) 10) 200",
            &[16, 31, 58, 100],
            "error[E0079]",
            "oriented_segment_split",
        );
    }

    /// The stack that the long loop gets, stated because it is the claim. The same loop
    /// with something left to do after its call ends in a fault at 4 MiB and at every
    /// size below it, and ends well at 8 MiB. This one ends well at 128 KiB (x86-64,
    /// 2026-12-30).
    const STACK_BYTES: libc::rlim_t = 1024 * 1024;

    /// MEASURED: a loop over 20,000 trees ends with the right total on the stated stack.
    /// CLAIMED: the loop stays a loop, with a fold in the argument of its call too.
    #[test]
    fn a_long_loop_needs_no_deep_stack() {
        use std::os::unix::process::CommandExt;

        let definitions = format!(
            "{TREES}{}
fn add (a : Nat) (b : Nat) : Nat = match a {{ Zero ↦ b; Suc m ↦ add m (Suc b) }}
fn times (n : Nat) (k : Nat) (sum : Nat) : Nat = match n {{ Zero ↦ sum; Suc m ↦ times m k (add k sum) }}
fn ten (n : Nat) : Nat = times (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))) n Zero
fn flat (n : Nat) (trees : List T) : List T =
  match n {{ Zero ↦ trees; Suc m ↦ flat m (Cons T (Node Zero (Cons T (Leaf (Suc Zero)) (Nil T))) trees) }}",
            total(SUM)
        );
        let answer = "match eq_int (total (flat (ten (ten (ten (ten (Suc (Suc Zero)))))) (Nil T)) 10) 20010 { True ↦ 42; False ↦ 9 }";
        let directory = program(&definitions, answer);
        // The trees need more room than the other rows do.
        let larger = PROFILE
            .replace("65536", "1048576")
            .replace("262144", "4194304");
        std::fs::write(directory.path().join("profile.json"), larger).unwrap();
        let built = native_build(directory.path());
        assert!(built.status.success(), "{built:?}");
        let mut native = Command::new(directory.path().join("native/ken-starter"));
        // SAFETY: the forked process alone gets the stated stack, and leaves no core file
        // if it is too small, through async-signal-safe calls before exec.
        unsafe {
            native.pre_exec(|| {
                let limit = |bytes| libc::rlimit {
                    rlim_cur: bytes,
                    rlim_max: bytes,
                };
                if libc::setrlimit(libc::RLIMIT_STACK, &limit(STACK_BYTES)) != 0
                    || libc::setrlimit(libc::RLIMIT_CORE, &limit(0)) != 0
                {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let ended = native.output().unwrap();
        assert_eq!(ended.status.code(), Some(42), "{ended:?}");
    }
}

/// A fold over a node that is written out, whose list of options is chosen while the program
/// runs. A leaf in that list holds a number that the program computes, and the fold branches
/// on it. The compiler gets there only when it joins the choice of the list first.
mod a_computed_number_under_a_chosen_list {
    use super::*;

    const TREE: &str = "data T = Leaf Int | Node (List (Option T))\n";

    /// Answers `some` for a child `p` with the rest `more`. The result of a leaf is not read:
    /// that is a gap of its own, in the last row.
    fn first(some: &str) -> String {
        format!(
            r#"fn first (t : T) : Int = match t {{ Leaf k ↦ (match leq_int k 1 {{ True ↦ 0; False ↦ k }});
  Node c ↦ match c {{ Nil ↦ 1; Cons o more ↦ match o {{ None ↦ add_int (recursive result for more) 1; Some p ↦ {some} }} }} }}
"#
        )
    }

    /// Answers an option, as the program of the report.
    const OPTION: &str = r#"fn first (t : T) : Option Int = match t { Leaf k ↦ (match leq_int k 1 { True ↦ None Int; False ↦ Some Int k });
  Node c ↦ match c { Nil ↦ Some Int 1; Cons o more ↦ match o {
    None ↦ match (recursive result for more) { None ↦ Some Int 1; Some y ↦ Some Int (add_int y 1) }; Some p ↦ Some Int 3 } } }
"#;

    /// Twice the result of the rest, and 1 or 30 more.
    const DOUBLED: &str = r#"fn first (t : T) : Int = match t { Leaf k ↦ (match leq_int k 1 { True ↦ 0; False ↦ k });
  Node c ↦ match c { Nil ↦ 1; Cons o more ↦ match o {
    None ↦ add_int (mul_int 2 (recursive result for more)) 1; Some p ↦ add_int 30 (recursive result for more) } } }
"#;

    /// No child for no argument, and otherwise one leaf that holds `number`.
    fn one_leaf(number: &str) -> String {
        chosen(&format!(
            "Cons (Option T) (Some T (Leaf ({number}))) (Nil (Option T))"
        ))
    }

    fn chosen(list: &str) -> String {
        format!("(Node (match n {{ Zero ↦ Nil (Option T); Suc _ ↦ {list} }}))")
    }

    #[track_caller]
    fn ends(fold: &str, answer: &str, exits: [i32; 4]) {
        assert_exits(&format!("{TREE}{fold}"), answer, &exits);
    }

    #[track_caller]
    fn answers_an_option(helper: &str, number: &str) {
        let answer = format!(
            "match first {} {{ None ↦ 77; Some k ↦ k }}",
            one_leaf(number)
        );
        ends(&format!("{OPTION}{helper}"), &answer, [1, 3, 3, 3]);
    }

    #[test]
    fn the_fold_answers_an_option() {
        answers_an_option("", "add_int (int_of n) 2");
    }

    #[test]
    fn a_function_makes_the_number() {
        answers_an_option(
            "fn plus2 (n : Nat) : Int = add_int (int_of n) 2\n",
            "plus2 n",
        );
    }

    #[test]
    fn the_number_has_a_name_in_the_arm() {
        answers_an_option("", "let z : Int = add_int (int_of n) 2 in z");
    }

    #[test]
    fn the_fold_answers_a_number() {
        let answer = format!("first {}", one_leaf("add_int (int_of n) 2"));
        ends(&first("3"), &answer, [1, 3, 3, 3]);
    }

    #[test]
    fn the_number_has_a_name_before_the_choice() {
        let answer = format!(
            "let v : Int = add_int (int_of n) 2 in first {}",
            one_leaf("v")
        );
        ends(&first("3"), &answer, [1, 3, 3, 3]);
    }

    #[test]
    fn a_boolean_chooses() {
        let answer = "first (Node (match leq_int (int_of n) 1 { True ↦ Nil (Option T); \
            False ↦ Cons (Option T) (Some T (Leaf (add_int (int_of n) 2))) (Nil (Option T)) }))";
        ends(&first("3"), answer, [1, 1, 3, 3]);
    }

    #[test]
    fn a_container_of_the_program() {
        let fold = r#"data Box a = Empty | Full a
data T = Leaf Int | Node (List (Box T))
fn first (t : T) : Int = match t { Leaf k ↦ (match leq_int k 1 { True ↦ 0; False ↦ k });
  Node c ↦ match c { Nil ↦ 1; Cons o more ↦ match o { Empty ↦ add_int (recursive result for more) 1; Full p ↦ 3 } } }"#;
        let answer = "first (Node (match n { Zero ↦ Nil (Box T); \
            Suc _ ↦ Cons (Box T) (Full T (Leaf (add_int (int_of n) 2))) (Nil (Box T)) }))";
        assert_exits(fold, answer, &[1, 3, 3, 3]);
    }

    /// The answer holds the computed number and the result of the rest.
    #[test]
    fn the_number_is_read_from_the_leaf() {
        let fold = first(
            "match p { Leaf j ↦ add_int j (mul_int 10 (recursive result for more)); Node _ ↦ 9 }",
        );
        let answer = format!("first {}", one_leaf("add_int (int_of n) 2"));
        ends(&fold, &answer, [1, 13, 14, 15]);
    }

    #[test]
    fn two_leaves() {
        let list = "Cons (Option T) (Some T (Leaf (add_int (int_of n) 2))) \
            (Cons (Option T) (Some T (Leaf (add_int (int_of n) 3))) (Nil (Option T)))";
        let fold = first("add_int 3 (mul_int 2 (recursive result for more))");
        ends(&fold, &format!("first {}", chosen(list)), [1, 13, 13, 13]);
    }

    #[test]
    fn the_leaf_chooses_twice() {
        let fold = first("3").replace(
            "False ↦ k",
            "False ↦ match leq_int k 3 { True ↦ 1; False ↦ k }",
        );
        let answer = format!("first {}", one_leaf("add_int (int_of n) 2"));
        ends(&fold, &answer, [1, 3, 3, 3]);
    }

    #[test]
    fn the_fold_reads_a_value_from_outside() {
        let fold = first("add_int z 30")
            .replace("fn first (t : T)", "fn first (z : Int) (t : T)")
            .replace("leq_int k 1 { True ↦ 0", "leq_int k z { True ↦ z");
        let answer = format!("first (int_of n) {}", one_leaf("add_int (int_of n) 2"));
        ends(&fold, &answer, [1, 31, 32, 33]);
    }

    /// The answer weighs each entry of the list by its place.
    #[test]
    fn the_fold_answers_a_list() {
        let fold = r#"fn first (t : T) : List Int = match t { Leaf k ↦ (match leq_int k 3 { True ↦ Nil Int; False ↦ Cons Int k (Nil Int) });
  Node c ↦ match c { Nil ↦ Cons Int 4 (Nil Int); Cons o more ↦ match o {
    None ↦ Cons Int 2 (recursive result for more); Some p ↦ Cons Int 9 (recursive result for more) } } }
fn total (x : List Int) (w : Int) : Int = match x { Nil ↦ w; Cons h r ↦ add_int (mul_int w h) (total r (add_int w 1)) }
"#;
        let list = "Cons (Option T) (Some T (Leaf (add_int (int_of n) 2))) (Cons (Option T) (None T) (Nil (Option T)))";
        ends(
            fold,
            &format!("total (first {}) 1", chosen(list)),
            [6, 29, 29, 29],
        );
    }

    /// Each of two folds has a branch that must be joined first (Architect, `chain`).
    #[test]
    fn two_folds_in_turn() {
        let answer = format!(
            "let a : Int = first {} in first (Node (match leq_int a 5 {{ True ↦ Nil (Option T); \
             False ↦ Cons (Option T) (Some T (Leaf (add_int a 1))) (Cons (Option T) (None T) (Nil (Option T))) }}))",
            one_leaf("add_int (int_of n) 2")
        );
        ends(DOUBLED, &answer, [1, 33, 33, 33]);
    }

    /// A function makes the list of one arm (Architect, `run_list`).
    #[test]
    fn one_arm_is_a_call() {
        let fold = format!(
            r#"{DOUBLED}fn opts (n : Nat) : List (Option T) = match n {{ Zero ↦ Nil (Option T);
  Suc m ↦ Cons (Option T) (match leq_int (int_of m) 0 {{ True ↦ None T; False ↦ Some T (Leaf (int_of m)) }}) (opts m) }}
"#
        );
        let answer = "first (Node (match n { Zero ↦ Cons (Option T) (Some T (Leaf (add_int (int_of n) 9))) (Nil (Option T)); Suc _ ↦ opts n }))";
        ends(&fold, answer, [31, 3, 33, 63]);
    }

    /// The answer chooses between two steps, and a second fold gives the exit code. The
    /// compiler first gives up its foresight here (Architect, `act`).
    #[test]
    fn the_answer_chooses_a_step() {
        let directory = program("", "0");
        let head = HEAD.replace(
            "import Capability.Process.Exit (host_pure)",
            "import Capability.Console.Text (write)\n\nimport Capability.Process.Exit (host_bind, host_console, host_pure)",
        );
        assert_ne!(head, HEAD);
        let small = one_leaf("add_int (int_of n) 2");
        let none = chosen("Cons (Option T) (None T) (Nil (Option T))");
        let text = format!(
            r#"{head}{TREE}{DOUBLED}
proc say (t : String) : HostIO AFull (Result IOError Unit) visits [Console] =
  host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode t))

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  let n : Nat = len (args_of input) in
  host_bind AFull (Result IOError Unit) ExitCode
    (match leq_int (first {small}) 5 {{ True ↦ say "small"; False ↦ say "large" }})
    (λ_. host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (first {none}))))
"#
        );
        std::fs::write(directory.path().join("program.ken"), text).unwrap();
        let built = native_build(directory.path());
        assert!(built.status.success(), "{built:?}");
        let runs = [("small", 1), ("large", 3), ("large", 3), ("large", 3)];
        for (count, (stdout, exit)) in runs.into_iter().enumerate() {
            let native = Command::new(directory.path().join("native/ken-starter"));
            for mut lane in [interpreter(directory.path()), native] {
                let ended = lane.args(vec!["x"; count]).output().unwrap();
                assert_eq!(
                    (
                        &*String::from_utf8_lossy(&ended.stdout),
                        ended.status.code()
                    ),
                    (stdout, Some(exit)),
                    "{count} arguments, {lane:?}: {ended:?}"
                );
                assert!(ended.stderr.is_empty(), "{lane:?}: {ended:?}");
            }
        }
    }

    /// Both lanes end with `[1, 3, _, 3]`, and for two arguments both stop at a fault.
    #[track_caller]
    fn stops_at_two(fold: &str, answer: &str) {
        let directory = program(fold, answer);
        let built = native_build(directory.path());
        assert!(built.status.success(), "{fold}: {built:?}");
        let native = || Command::new(directory.path().join("native/ken-starter"));
        let lanes: [(&str, &dyn Fn() -> Command); 2] = [
            ("ken run", &|| interpreter(directory.path())),
            ("native", &native),
        ];
        for (lane, command) in lanes {
            for (count, exit) in [(0, 1), (1, 3), (3, 3)] {
                let ended = command().args(vec!["x"; count]).output().unwrap();
                assert_eq!(
                    ended.status.code(),
                    Some(exit),
                    "{lane}, {count}: {ended:?}"
                );
                assert!(ended.stderr.is_empty(), "{lane}, {count}: {ended:?}");
            }
            let stopped = command().args(["x"; 2]).output().unwrap();
            assert!(!stopped.status.success(), "{lane}: {stopped:?}");
            let text = String::from_utf8_lossy(&stopped.stderr);
            assert!(!text.is_empty(), "{lane}: {stopped:?}");
            assert!(
                lane != "native" || text.contains("ken native trap"),
                "{text}"
            );
        }
    }

    /// The number divides by zero for two arguments. No answer needs it, and it stops the
    /// program all the same, as in a list of plain children.
    #[test]
    fn a_fault_in_the_number_stops_both_lanes() {
        let number = "div_int 6 (sub_int (int_of n) 2)";
        let options = format!("{TREE}{}", first("3"));
        stops_at_two(&options, &format!("first {}", one_leaf(number)));
        let plain = r#"data T = Leaf Int | Node (List T)
fn first (t : T) : Int = match t { Leaf k ↦ (match leq_int k 1 { True ↦ 0; False ↦ k }); Node c ↦ match c { Nil ↦ 1; Cons p more ↦ 3 } }"#;
        let answer = format!(
            "first (Node (match n {{ Zero ↦ Nil T; Suc _ ↦ Cons T (Leaf ({number})) (Nil T) }}))"
        );
        stops_at_two(plain, &answer);
    }

    /// The fault stands in what the fold does with the leaf.
    #[test]
    fn a_fault_in_the_arm_for_the_leaf_stops_both_lanes() {
        let fold = first("3").replace("leq_int k 1", "leq_int (div_int 6 (sub_int k 4)) 1");
        let answer = format!("first {}", one_leaf("add_int (int_of n) 2"));
        stops_at_two(&format!("{TREE}{fold}"), &answer);
    }

    // Transition sentinel: native code that reads the result of a child inside the match on
    // its option retires it. MEASURED: the program ends with the stated codes under `ken run`
    // and is refused with E0079. CLAIMED: this gap is told as itself, and not as a missing
    // cut in a continuation. THE GAP: one form.
    #[test]
    fn a_result_read_inside_the_match_on_an_option_does_not_build() {
        assert_refused(
            &format!("{TREE}{}", first("(recursive result for p)")),
            &format!("first {}", one_leaf("add_int (int_of n) 2")),
            &[1, 3, 4, 5],
        );
    }
}
