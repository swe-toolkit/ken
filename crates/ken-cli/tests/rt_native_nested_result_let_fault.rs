//! RT-NATIVE-NESTED-RESULT-LET-FAULT-DROPPED: a native build keeps the fault of
//! a recursive result that is taken through a field of a nested type, also
//! where the program never reads the result.
//!
//! Each program folds a tree that ends in a number `go` divides by. The first
//! argument's length is one more than that number, so `a` divides by zero and
//! `aaa` by two. Native code cannot yet compute a nested result of a tree built
//! at run time, so a program that keeps one is refused by name.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096},"persistent":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096}}"#;

const TYPES: &str = r#"program capabilities FS APartial

import Capability.Process.Exit (host_pure)

data Box a = MkBox a
data Rose = Tip Int | Join Int (Box Rose)
data Line = Last Int | Next Line
data Pair2 = MkPair2 Int Int

fn seven (q : Int) : Int = 7

fn second (p : Pair2) : Int = match p { MkPair2 a b ↦ b }

fn rose (d : Nat) (z : Int) : Rose =
  match d { Zero ↦ Tip z; Suc m ↦ Join 1 (MkBox Rose (rose m z)) }

fn line (d : Nat) (z : Int) : Line =
  match d { Zero ↦ Last z; Suc m ↦ Next (line m z) }
"#;

const MAIN: &str = r#"
proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 9);
        Cons first _ ↦
          let n : Int = sub_int (bytes_length first) 1 in
          match ANSWER {
            True ↦ host_pure APartial ExitCode ExitCode.Success;
            False ↦ host_pure APartial ExitCode (ExitCode.Failure 5)
          }
      }
  }
"#;

/// A tree of depth two, built at run time.
const BUILT: &str = "eq_int (go (rose (Suc (Suc Zero)) n)) 7";

/// `go` over `Rose`, with `leaf` for a `Tip` and `node` for the field `b`.
fn over_rose(leaf: &str, node: &str) -> String {
    format!("fn go (t : Rose) : Int =\n  match t {{ Tip n ↦ {leaf}; Join k b ↦ {node} }}\n")
}

/// What a native build of a program does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Native {
    /// It builds, and each run ends as `ken run` does.
    Agrees,
    /// It is refused with this text.
    Refused(&'static str),
}

const NAMED: Native = Native::Refused(
    "[checked_computational_ih_slot_unconsumed]: the program reads a recursive result taken \
     through a field of a nested type; native lifted-host seating is not enabled \
     (LiftedHostReentry)",
);

const SEATING: Native =
    Native::Refused("LiftedHostReentry: native lifted-host seating is not enabled");

struct Scratch {
    directory: tempfile::TempDir,
    source: PathBuf,
}

/// The program in a directory inside the checkout, so it finds the catalog.
fn program(go: &str, answer: &str) -> Scratch {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    let main = MAIN.replace("ANSWER", answer);
    std::fs::write(&source, format!("{TYPES}\n{go}{main}")).unwrap();
    Scratch { directory, source }
}

fn ken() -> Command {
    let mut command = Command::new("timeout");
    command.arg("120s").arg(env!("CARGO_BIN_EXE_ken"));
    command
}

fn output(command: &mut Command) -> (Option<i32>, String) {
    let Output { status, stderr, .. } = command.output().unwrap();
    (status.code(), String::from_utf8_lossy(&stderr).into_owned())
}

fn native_run(artifact: &Path, argument: &str) -> (Option<i32>, String) {
    let mut command = Command::new("timeout");
    output(
        command
            .arg("60s")
            .arg(artifact.join("ken-starter"))
            .arg(argument),
    )
}

/// `faults` says whether the program divides by the tree's number, so that `a`
/// stops it. `aaa` never does.
fn check(go: &str, answer: &str, faults: bool, expected: Native) {
    let scratch = program(go, answer);
    let path = scratch.directory.path();
    let ends = [("a", faults), ("aaa", false)];
    for (argument, stops) in ends {
        let (code, errors) = output(ken().arg("run").arg(&scratch.source).args(["--", argument]));
        let stopped = code == Some(101) && errors.contains("_int has zero divisor");
        assert_eq!(
            stopped, stops,
            "ken run {argument}: exit {code:?}, {errors}"
        );
        assert!(
            stops || code == Some(0),
            "ken run {argument}: exit {code:?}, {errors}"
        );
    }
    let (profile, artifact) = (path.join("profile.json"), path.join("native"));
    std::fs::write(&profile, PROFILE).unwrap();
    let (code, errors) =
        output(
            ken()
                .arg("native-build")
                .args([&scratch.source, &artifact, &profile]),
        );
    match expected {
        Native::Refused(text) => {
            assert_eq!(code, Some(1), "native-build: {errors}");
            assert!(errors.contains(text), "native-build: {errors}");
            assert!(!artifact.join("ken-starter").exists());
        }
        Native::Agrees => {
            assert_eq!(code, Some(0), "native-build: {errors}");
            for (argument, stops) in ends {
                let (code, errors) = native_run(&artifact, argument);
                let stopped = code == Some(1) && errors.starts_with("ken native trap: ");
                assert_eq!(stopped, stops, "native {argument}: exit {code:?}, {errors}");
                assert!(
                    stops || code == Some(0),
                    "native {argument}: exit {code:?}, {errors}"
                );
            }
        }
    }
}

/// One test for each program: `go`, the question `main` asks, whether running it
/// divides by the tree's number, and what a native build does.
macro_rules! rows {
    ($($(#[$doc:meta])* $name:ident: ($go:expr, $answer:expr, $faults:expr, $native:expr);)*) => {
        $($(#[$doc])* #[test] fn $name() { check(&$go, $answer, $faults, $native); })*
    };
}

const DIVIDES: &str = "div_int 14 n";

// Durable invariant (`42 §2`: "unreadness alone is not a reason to drop a
// computation that can raise a fault"). MEASURED: the end of `ken run`, and of
// the native build or its runs, for `a` and `aaa`. CLAIMED: no program here
// answers natively where `ken run` faults, and one whose fold cannot fault
// still builds. THE GAP: these are single folds over one container; a program
// that is refused shows that its result was kept, not where it would run.
//
// The refusals are a boundary: `LANG-NESTED-LIFTED-IH-NATIVE-USE` retires them
// when native code can compute the result, and each row then agrees.
rows! {
    /// The result is the value of a `let` that nothing reads.
    an_unread_let_is_refused: (
        over_rose(DIVIDES, "match b { MkBox p ↦ let q : Int = go p in 7 }"), BUILT, true, NAMED);
    /// The result is an argument that the called function ignores.
    an_unread_argument_is_refused: (
        over_rose(DIVIDES, "match b { MkBox p ↦ seven (recursive result for p) }"), BUILT, true, NAMED);
    /// The result is a constructor field that the match ignores.
    an_unread_field_is_refused: (
        over_rose(DIVIDES, "match b { MkBox p ↦ second (MkPair2 (recursive result for p) 7) }"),
        BUILT, true, NAMED);
    /// The `let` binds the whole inner match, outside the arm that reads.
    an_unread_match_is_refused: (
        over_rose(DIVIDES, "let q : Int = (match b { MkBox p ↦ go p }) in 7"), BUILT, true, NAMED);
    /// No arm names the result, so neither lane runs the recursion.
    a_result_that_no_arm_names_is_not_run: (
        over_rose(DIVIDES, "match b { MkBox p ↦ 7 }"), BUILT, false, Native::Agrees);
    /// The fold has no arm that can fault, so the unread result can go. `main`
    /// divides instead: in a program without a division nothing is kept.
    an_unread_result_that_cannot_fault_builds: (
        over_rose("add_int n 0", "match b { MkBox p ↦ let q : Int = go p in 7 }"),
        "eq_int (go (rose (Suc (Suc Zero)) n)) (div_int 14 n)", true, Native::Agrees);
    /// The tree is written in place, so the build computes the result.
    a_tree_known_at_build_time_agrees: (
        over_rose(DIVIDES, "match b { MkBox p ↦ go p }"),
        "eq_int (go (Join 1 (MkBox Rose (Tip n)))) 7", true, Native::Agrees);
    /// The recursion is on the field itself, with no container between.
    an_unread_direct_result_agrees: (
        "fn go (t : Line) : Int =\n  match t { Last n ↦ div_int 14 n; Next p ↦ let q : Int = go p in 7 }\n",
        "eq_int (go (line (Suc (Suc Zero)) n)) 7", true, Native::Agrees);
    /// The answer stands under no primitive, so native lowering itself refuses.
    a_result_outside_a_primitive_keeps_its_refusal: (
        "fn go (t : Rose) : Bool =\n  match t { Tip n ↦ True; Join k b ↦ match b { MkBox p ↦ go p } }\n",
        "go (rose (Suc (Suc Zero)) n)", false, SEATING);
}
