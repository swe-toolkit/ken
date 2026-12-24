//! RT-INTERP-NESTED-FIELD-MATCH-RUNS-RECURSION AC-1: opening a nested field
//! runs the recursion under it only when an arm uses a recursive result.
//!
//! One Ken program holds every row, and both lanes run it. Each tree ends in a
//! number that the recursion divides by, so a zero there stops a program that
//! runs the recursion, asked for or not.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Locally one `ken run` took about 2 s, checking included, and the native
// build 5 s. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(60);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096},"persistent":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096}}"#;

const PROGRAM: &str = r#"program capabilities FS APartial

import Capability.Process.Exit (host_pure)

data Box a = MkBox a

data Rose = Tip Int | Join Int (Box Rose)

data Tree = Leaf Int | Node (List Tree)

data Deep = End Int | Fork (List (Box Deep))

fn open_box (t : Rose) : Int =
  match t {
    Tip n ↦ div_int 14 n;
    Join k b ↦
      match b {
        MkBox p ↦ 7
      }
  }

fn open_list (t : Tree) : Int =
  match t {
    Leaf n ↦ div_int 14 n;
    Node xs ↦
      match xs {
        Nil ↦ 1;
        Cons p r ↦ 7
      }
  }

fn open_both (t : Deep) : Int =
  match t {
    End n ↦ div_int 14 n;
    Fork xs ↦
      match xs {
        Nil ↦ 1;
        Cons b r ↦
          match b {
            MkBox p ↦ 7
          }
      }
  }

fn use_box (t : Rose) : Int =
  match t {
    Tip n ↦ div_int 14 n;
    Join k b ↦
      match b {
        MkBox p ↦ use_box p
      }
  }

fn rose (depth : Nat) (n : Int) : Rose =
  match depth {
    Zero ↦ Tip n;
    Suc m ↦ Join 1 (MkBox Rose (rose m n))
  }

fn tree (depth : Nat) (n : Int) : Tree =
  match depth {
    Zero ↦ Leaf n;
    Suc m ↦ Node (Cons Tree (tree m n) (Nil Tree))
  }

-- The answer of the row that `row` numbers, on a tree that ends in `n`. The
-- first two trees are built at run time and the others in place.
fn answer (row : Int) (n : Int) : Int =
  match eq_int row 1 {
    True ↦ open_box (rose (Suc (Suc Zero)) n);
    False ↦ match eq_int row 2 {
      True ↦ open_list (tree (Suc (Suc Zero)) n);
      False ↦ match eq_int row 3 {
        True ↦ open_box (Join 1 (MkBox Rose (Tip n)));
        False ↦ match eq_int row 4 {
          True ↦ open_list (Node (Cons Tree (Leaf n) (Nil Tree)));
          False ↦ match eq_int row 5 {
            True ↦ open_both (Fork (Cons (Box Deep) (MkBox Deep (End n)) (Nil (Box Deep))));
            False ↦ use_box (Join 1 (MkBox Rose (Tip n)))
          }
        }
      }
    }
  }

-- The first argument's length is the row, and the second's is one more than
-- the number at the end of the tree.
proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
        Cons row rest ↦
          match rest {
            Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 3);
            Cons number _ ↦
              match eq_int (answer (bytes_length row) (sub_int (bytes_length number) 1)) 7 {
                True ↦ host_pure APartial ExitCode ExitCode.Success;
                False ↦ host_pure APartial ExitCode (ExitCode.Failure 5)
              }
          }
      }
  }
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// The function answered 7.
    Seven,
    /// The interpreter names a zero divisor, or the native program traps.
    Fault,
}

/// Every row that `answer` numbers, and its end when the tree ends in a zero.
const ROWS: [(&str, End); 6] = [
    ("Box, built at run time", End::Seven),
    ("List, built at run time", End::Seven),
    ("Box", End::Seven),
    ("List", End::Seven),
    ("List of Box", End::Seven),
    ("Box, result used", End::Fault),
];

/// Runs `command` to its end and returns its exit code and standard error.
fn finish(command: &mut Command, errors: &Path) -> (Option<i32>, String) {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(errors).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{command:?} took more than {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (code, std::fs::read_to_string(errors).unwrap())
}

/// Runs the program that `lane` starts on every row, with a zero and with a 2
/// to divide by. `fault` tells the lane's fault from any other end.
fn check(directory: &Path, lane: impl Fn() -> Command, fault: impl Fn(Option<i32>, &str) -> bool) {
    let mut wrong = Vec::new();
    for ((name, with_zero), number) in ROWS.into_iter().zip(1..) {
        // The argument's length is one more than the divisor.
        for (argument, expected) in [("a", with_zero), ("aaa", End::Seven)] {
            let mut command = lane();
            command.args(["r".repeat(number).as_str(), argument]);
            let (code, errors) = finish(&mut command, &directory.join("stderr"));
            let end = if code == Some(0) {
                Some(End::Seven)
            } else if fault(code, &errors) {
                Some(End::Fault)
            } else {
                None
            };
            if end != Some(expected) {
                wrong.push(format!(
                    "{name}, {argument}: {end:?}, exit {code:?}, {errors}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "wrong rows: {wrong:#?}");
}

/// The program in a directory inside the checkout, so it finds the catalog.
fn program() -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("rows.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    (directory, source)
}

/// Durable invariant (spec 42 section 3.3). MEASURED: under `ken run`, the end
/// of each row, where a zero divisor lies under a field that the arm opens.
/// CLAIMED: only an arm that uses the recursive result computes it. GAP: an arm
/// that uses the result of one child computes those of all of them.
#[test]
fn ken_run_computes_a_nested_result_only_when_an_arm_uses_it() {
    let (directory, source) = program();
    let lane = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&source).arg("--");
        command
    };
    check(directory.path(), lane, |code, errors| {
        code == Some(101) && errors.contains("_int has zero divisor")
    });
}

/// Durable invariant (spec 42 section 3.3). As the row above, on the native
/// program.
#[test]
fn a_native_program_computes_a_nested_result_only_when_an_arm_uses_it() {
    let (directory, source) = program();
    let profile = directory.path().join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let artifact = directory.path().join("native");
    let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
    build
        .arg("native-build")
        .args([&source, &artifact, &profile]);
    let (code, errors) = finish(&mut build, &directory.path().join("stderr"));
    assert_eq!(code, Some(0), "{errors}");
    let lane = || Command::new(artifact.join("ken-starter"));
    check(directory.path(), lane, |code, errors| {
        code == Some(1) && errors.starts_with("ken native trap: ")
    });
}
