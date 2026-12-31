//! CAT-COLLECTIONS-CONTAINS-IN-ITS-PLACE: `contains` of `Data.Collections.Derived` when it
//! runs, in `ken run` and natively, for elements that are octets, numbers and names.
//!
//! **MEASURED:** one program asks whether a list holds an element, at three types, with the
//! list and the element from its arguments. **CLAIMED:** a program that builds natively can
//! use `contains` with the instances of `UInt8`, `Int` and `Bytes`. The equality of `Int` is
//! an operation of the host language and has no body in Ken, so the native compiler takes it
//! as an argument only because `contains` writes the call out. **THE GAP:** other instances.
//! That the answer is right is proved in `Algorithm.Graphs.Dependency`.
//!
//! **Promise class:** durable invariant. The expected answers are computed from the arguments.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The first argument is a name to look for in the others. Its first octet is looked for in
/// the second argument, once as an octet and once as a number.
const PROGRAM: &str = r#"program capabilities FS ReadOnly

import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_program)

import Core.Classes.LawfulClasses
  (DecEq_instance_Bytes, DecEq_instance_Int, DecEq_instance_UInt8)

import Data.Collections.Derived (contains, map)

-- One word for each of the eight cases: an `o`, an `i` and an `n` for the octet, the
-- number and the name that are there, and a `-` for each that is not.
fn said (octet_is : Bool) (number_is : Bool) (name_is : Bool) : String =
  match octet_is {
    True ↦
      match number_is {
        True ↦
          match name_is {
            True ↦ "oin";
            False ↦ "oi-"
          };
        False ↦
          match name_is {
            True ↦ "o-n";
            False ↦ "o--"
          }
      };
    False ↦
      match number_is {
        True ↦
          match name_is {
            True ↦ "-in";
            False ↦ "-i-"
          };
        False ↦
          match name_is {
            True ↦ "--n";
            False ↦ "---"
          }
      }
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦
      host_program
        ReadOnly
        (print_line (said (has_octet arguments) (has_number arguments) (has_name arguments)))
  }

fn has_octet (arguments : List Bytes) : Bool =
  in_text (λfirst. λtext. contains UInt8 DecEq_instance_UInt8 first text) arguments

fn has_number (arguments : List Bytes) : Bool =
  in_text
    (λfirst.
      λtext.
        contains
          Int
          DecEq_instance_Int
          (uint8_to_int first)
          (map UInt8 Int (λoctet. uint8_to_int octet) text))
    arguments

fn has_name (arguments : List Bytes) : Bool =
  match arguments {
    Nil ↦ False;
    Cons wanted others ↦ contains Bytes DecEq_instance_Bytes wanted others
  }

fn in_text (test : UInt8 → List UInt8 → Bool) (arguments : List Bytes) : Bool =
  match arguments {
    Nil ↦ False;
    Cons wanted others ↦
      match bytes_to_list wanted {
        Nil ↦ False;
        Cons first _ ↦
          match others {
            Nil ↦ False;
            Cons text _ ↦ test first (bytes_to_list text)
          }
      }
  }
"#;

/// The expected line for one list of arguments.
fn answer(arguments: &[&str]) -> String {
    let (wanted, others) = arguments.split_first().unwrap();
    let in_text = others[0].as_bytes().contains(&wanted.as_bytes()[0]);
    let is = |there: bool, letter| if there { letter } else { '-' };
    let name = is(others.contains(wanted), 'n');
    format!("{}{}{name}\n", is(in_text, 'o'), is(in_text, 'i'))
}

/// Asks for elements that stand first, in the middle, last and nowhere.
fn answers_right(lane: &str, command: impl Fn() -> Command) {
    let rows: [&[&str]; 6] = [
        &["ab", "axy", "ab", "b"],
        &["b", "abc", "ab", "b"],
        &["cd", "abc", "a", "c", "cd"],
        &["cd", "abc", "a", "c", "d"],
        &["d", "abc", "abc", "d", "e"],
        &["d", "abc", "dd"],
    ];
    for row in rows {
        let output: Output = command().args(row).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{lane}, {row:?}: {output:?}");
        let line = String::from_utf8_lossy(&output.stdout);
        assert_eq!(line, answer(row), "{lane}, {row:?}");
    }
}

/// The program's source in the checkout, so that it resolves the catalog.
fn source() -> (tempfile::TempDir, PathBuf) {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = scratch.path().join("asked.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    (scratch, source)
}

fn native(folder: &Path, source: &Path) -> PathBuf {
    let profile = folder.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([source, &folder.join("native"), &profile])
        .output()
        .unwrap();
    let complaint = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{complaint}");
    PathBuf::from(String::from_utf8(built.stdout).unwrap().trim())
}

#[test]
fn ken_run_finds_octets_numbers_and_names() {
    let (_scratch, source) = source();
    answers_right("ken run", || {
        let mut command = Command::new(KEN);
        command.args(["run".as_ref(), source.as_os_str(), "--".as_ref()]);
        command
    });
}

#[test]
fn a_native_program_finds_octets_numbers_and_names() {
    let (scratch, source) = source();
    let artifact = native(scratch.path(), &source);
    answers_right("native", || Command::new(&artifact));
}
