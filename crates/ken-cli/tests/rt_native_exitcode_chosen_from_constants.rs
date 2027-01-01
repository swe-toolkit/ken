//! RT-NATIVE-EXITCODE-CHOSEN-FROM-CONSTANTS AC-1: an exit code that a match
//! picks from constants is an ordinary value until the root returns it.
//!
//! A join of such arms used to become a process status wherever it stood. The
//! status is lossy, since `Failure 0` and `Failure 1` share one, and a reader
//! that expects the constructor then trapped with "malformed borrowed process
//! input" or "malformed ExitCode::Failure payload".
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4), and the exit code
//! of a program is what `main` returns (`spec/30-surface/33-declarations.md`).
//! MEASURED: stdout, stderr and exit status of the linked program and of the
//! interpreter, with no, one and two arguments. Every expected value is stated
//! here. CLAIMED: only the root's own result is projected to a status.
//! THE GAP: the rows cover the answer of a recursive helper, a field of its
//! answer, an argument, a helper that reads its own answer, and the same
//! inside a bracket. The rows of
//! `rt_native_exitcode_nonterminal_unit_result` cover computed codes and the
//! projection of the root's result.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const ARGUMENTS: [&[&str]; 3] = [&[], &["a"], &["a", "b"]];

/// `pick` walks its list and then picks one of two constants.
const PICK: &str = "\
fn pick (all : List Bytes) (left : List Bytes) : ExitCode =
  match left {
    Nil ↦
      match all {
        Nil ↦ ExitCode.Success;
        Cons _ _ ↦ ExitCode.Failure (3 : UInt8)
      };
    Cons _ rest ↦ pick all rest
  }
";

/// A program whose exit code is `answer`, where `args` are the arguments.
fn answering(declarations: &str, answer: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

{declarations}
fn main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode =
  host_pure
    FullAccess
    ExitCode
    (match input {{ MkProcessInput args _ _ ↦ {answer} }})
"
    )
}

/// What a run leaves behind: stdout, stderr and the exit status.
type Outcome = (String, String, i32);

fn run(command: &mut Command) -> Outcome {
    let done = command.output().expect("the program runs");
    let text = |octets| String::from_utf8(octets).expect("printed text");
    (
        text(done.stdout),
        text(done.stderr),
        done.status.code().expect("exit status"),
    )
}

/// The run with `ARGUMENTS[i]` ends as `expected[i]`, in both lanes.
fn assert_ends(source: &str, expected: [(&str, &str, i32); 3]) {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let catalog: [PathBuf; 1] = [package.join("../../catalog/packages")];
    let artifact = tempfile::tempdir().expect("isolated artifact directory");
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog,
        "native-program",
        artifact.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|error| panic!("the program builds: {error}"));
    // Inside the package, so that the interpreter finds the catalog.
    let directory = tempfile::tempdir_in(package).expect("source directory");
    let path = directory.path().join("program.ken");
    std::fs::write(&path, source).expect("write the program");
    for (arguments, (stdout, stderr, status)) in ARGUMENTS.into_iter().zip(expected) {
        let expected = (stdout.to_string(), stderr.to_string(), status);
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&path).arg("--").args(arguments);
        assert_eq!(run(&mut interpreter), expected, "ken run, {arguments:?}");
        let mut native = Command::new(&built.artifact.executable_path);
        native.args(arguments);
        assert_eq!(run(&mut native), expected, "native, {arguments:?}");
    }
}

#[test]
fn a_helpers_answer_is_read_by_main() {
    let answer = "match pick args args {
      ExitCode.Success ↦ ExitCode.Failure (5 : UInt8);
      ExitCode.Failure _ ↦ ExitCode.Failure (9 : UInt8)
    }";
    assert_ends(
        &answering(PICK, answer),
        [("", "", 5), ("", "", 9), ("", "", 9)],
    );
}

/// The code that went in comes out again.
#[test]
fn the_failure_code_is_read_back() {
    let answer = "match pick args args {
      ExitCode.Success ↦ ExitCode.Failure (5 : UInt8);
      ExitCode.Failure code ↦ ExitCode.Failure code
    }";
    assert_ends(
        &answering(PICK, answer),
        [("", "", 5), ("", "", 3), ("", "", 3)],
    );
}

#[test]
fn a_helper_reads_its_own_answer() {
    let turn = "\
fn turn (left : List Bytes) : ExitCode =
  match left {
    Nil ↦ ExitCode.Failure (46 : UInt8);
    Cons _ rest ↦
      match turn rest {
        ExitCode.Success ↦ ExitCode.Failure (77 : UInt8);
        ExitCode.Failure _ ↦ ExitCode.Success
      }
  }
";
    assert_ends(
        &answering(turn, "turn args"),
        [("", "", 46), ("", "", 0), ("", "", 77)],
    );
}

/// The ordinary use: decide the code, print a usage line, end with the code.
#[test]
fn a_usage_line_is_printed_before_the_code_is_used() {
    let source = format!(
        "program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

{PICK}
proc main
      (input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [Console] =
  match input {{
    MkProcessInput args _ _ ↦
      host_bind
        FullAccess
        (Result IOError Unit)
        ExitCode
        (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout b\"start\"))
        (λ_.
          match pick args args {{
            ExitCode.Success ↦ host_pure FullAccess ExitCode ExitCode.Success;
            ExitCode.Failure code ↦
              host_bind
                FullAccess
                (Result IOError Unit)
                ExitCode
                (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stderr b\"usage\"))
                (λ_. host_pure FullAccess ExitCode (ExitCode.Failure code))
          }})
  }}
"
    );
    assert_ends(
        &source,
        [
            ("start", "", 0),
            ("start", "usage", 3),
            ("start", "usage", 3),
        ],
    );
}

#[test]
fn a_code_in_a_field_of_a_helpers_answer_is_read() {
    let boxed = "\
data Boxed = MkBoxed Int ExitCode

fn pick (all : List Bytes) (left : List Bytes) : Boxed =
  match left {
    Nil ↦
      MkBoxed
        1
        (match all {
          Nil ↦ ExitCode.Success;
          Cons _ _ ↦ ExitCode.Failure (3 : UInt8)
        });
    Cons _ rest ↦ pick all rest
  }
";
    let answer = "match pick args args {
      MkBoxed _ code ↦
        match code {
          ExitCode.Success ↦ ExitCode.Failure (5 : UInt8);
          ExitCode.Failure _ ↦ ExitCode.Failure (9 : UInt8)
        }
    }";
    assert_ends(
        &answering(boxed, answer),
        [("", "", 5), ("", "", 9), ("", "", 9)],
    );
}

/// The join stands in the root itself, and its value is still not the root's.
#[test]
fn a_code_picked_by_main_is_read_by_a_function() {
    let see = "\
fn see (left : List Bytes) (code : ExitCode) : ExitCode =
  match left {
    Nil ↦
      match code {
        ExitCode.Success ↦ ExitCode.Failure (5 : UInt8);
        ExitCode.Failure _ ↦ ExitCode.Failure (9 : UInt8)
      };
    Cons _ rest ↦ see rest code
  }
";
    let answer = "see
      args
      (match args {
        Nil ↦ ExitCode.Success;
        Cons _ _ ↦ ExitCode.Failure (3 : UInt8)
      })";
    assert_ends(
        &answering(see, answer),
        [("", "", 5), ("", "", 9), ("", "", 9)],
    );
}

/// The code is picked by a fold inside a bracket. Here the joins are planned for
/// the exit status and joined as carrier words, which no other row reaches.
#[test]
fn a_fold_in_a_bracket_reads_its_own_answer() {
    let source = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketOk,
    ResourceBracketResult,
    withBuffer)

data Tree = Leaf | Node (List Tree)

fn tree (args : List Bytes) : Tree =
  match args {
    Nil ↦ Leaf;
    Cons _ more ↦
      match more {
        Nil ↦ Node (Cons Tree Leaf (Cons Tree Leaf (Nil Tree)));
        Cons _ _ ↦ Node (Cons Tree Leaf (Cons Tree Leaf (Cons Tree Leaf (Nil Tree))))
      }
  }

fn walk (tree : Tree) : ExitCode =
  match tree {
    Leaf ↦ ExitCode.Success;
    Node trees ↦
      match trees {
        Nil ↦ ExitCode.Failure (46 : UInt8);
        Cons _ rest ↦
          match (recursive result for rest) {
            ExitCode.Success ↦ ExitCode.Failure (77 : UInt8);
            ExitCode.Failure _ ↦ ExitCode.Success
          }
      }
  }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult ExitCode ExitCode))
    ExitCode
    (withBuffer
      FullAccess
      ExitCode
      ExitCode
      (16 : Int)
      (λ_.
        host_pure
          FullAccess
          (ResourceBodyResult ExitCode ExitCode)
          (ResourceBodyOk
            ExitCode
            ExitCode
            (walk (match input { MkProcessInput args _ _ ↦ tree args })))))
    (λclosed.
      host_pure
        FullAccess
        ExitCode
        (match closed {
          Ok (ResourceBracketOk code) ↦ code;
          Ok _ ↦ ExitCode.Failure (4 : UInt8);
          Err _ ↦ ExitCode.Failure (3 : UInt8)
        }))
"#;
    assert_ends(source, [("", "", 0), ("", "", 77), ("", "", 0)]);
}
