//! A fold over a tree whose nodes hold children in a list, where the tree is
//! built from the program's input. Each program runs through the interpreter and
//! as a linked native binary.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §3.3 (an arm receives a lifted
//! result for each nested argument) and `spec/10-kernel/14-inductive.md` §3.2.
//!
//! Durable invariant for every row here. MEASURED: both lanes end with the
//! stated exit code, for no argument up to three. CLAIMED: a match may run again
//! with another match in its case.
//! THE GAP: no fold here reads the result of a child in its list; native code
//! refuses one that does, by name.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_pure)

fn len (args : List Bytes) : Nat = match args { Nil ↦ Zero; Cons _ rest ↦ Suc (len rest) }
fn args_of (input : ProcessInput) : List Bytes = match input { MkProcessInput args _ _ ↦ args }
fn plus (a : Nat) (b : Nat) : Nat = match a { Zero ↦ b; Suc m ↦ Suc (plus m b) }
"#;

const MAIN: &str = r#"
fn code (n : Nat) : UInt8 =
  match n { Zero ↦ (0 : UInt8); Suc a ↦ match a { Zero ↦ (1 : UInt8); Suc b ↦ match b { Zero ↦ (2 : UInt8); Suc c ↦ match c { Zero ↦ (3 : UInt8); Suc d ↦ match d { Zero ↦ (4 : UInt8); Suc e ↦ match e { Zero ↦ (5 : UInt8); Suc f ↦ match f { Zero ↦ (6 : UInt8); Suc g ↦ match g { Zero ↦ (7 : UInt8); Suc h ↦ (8 : UInt8) } } } } } } } }

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  let n : Nat = len (args_of input) in host_pure AFull ExitCode (ExitCode.Failure (code (ANSWER)))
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

/// `exits` for no argument, one, two and so on.
fn assert_exits(fold: &str, answer: &str, exits: &[i32]) {
    let directory = program(fold, answer);
    let built = native_build(directory.path());
    assert!(built.status.success(), "{built:?}");
    for (count, &exit) in exits.iter().enumerate() {
        let arguments = vec!["x"; count];
        let mut interpreter = ken();
        interpreter
            .arg("run")
            .arg(directory.path().join("program.ken"))
            .arg("--");
        let mut native = Command::new(directory.path().join("native/ken-starter"));
        for (lane, command) in [("ken run", &mut interpreter), ("native", &mut native)] {
            let ended = command.args(&arguments).output().unwrap();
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
}

macro_rules! rows {
    ($($name:ident: $exits:expr, $fold:literal, $answer:literal;)*) => {$(
        #[test]
        fn $name() {
            assert_exits($fold, $answer, &$exits);
        }
    )*};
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
        r#"go (deep n)"#;
    the_same_below_a_node_that_is_written_out: [1, 3, 5, 7],
        r#"data T = Leaf Nat | Node T (List T)
fn deep (n : Nat) : T =
  match n { Zero ↦ Leaf (Suc Zero); Suc m ↦ Node (deep m) (Cons T (Leaf n) (Cons T (Leaf m) (Nil T))) }
fn go (t : T) : Nat =
  match t {
    Leaf k ↦ k;
    Node l kids ↦ plus (go l) (match kids { Nil ↦ Zero; Cons x rest ↦ Suc (recursive result for rest) })
  }"#,
        r#"go (Node (deep n) (Nil T))"#;
}
