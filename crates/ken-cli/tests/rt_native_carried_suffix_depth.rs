//! RT-NATIVE-CARRIED-SUFFIX-DEPTH-REACHED: a native program may nest as many
//! matches on answers as it likes.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: exit
//! status and output of the linked program and of the interpreter, with no
//! argument and with one, for 17 matches inside one another, each on the answer
//! of a recursive function and each with work waiting behind it. CLAIMED: the
//! number of a program's own matches is no reason to refuse it. THE GAP: no
//! known program comes back to a match it is already inside; the two rows named
//! `..._reentry_refuses_only_a_match_that_comes_back` of ken-runtime pin that
//! refusal at the guard itself.
//!
//! 17 is one more than the depth past which a match may no longer come back.
//! The two rows reach the two places that count, one each.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::Command;

const DEPTH: usize = 17;

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// `inner`, behind `DEPTH` matches that all take their `True` arm.
fn nested(inner: &str) -> String {
    let open: String = (0..DEPTH)
        .map(|index| format!("match has letters ({} : Int) {{ True ↦ ", 97 + index))
        .collect();
    let close = "; False ↦ host_pure FullAccess Answer Absent }".repeat(DEPTH);
    format!("{open}{inner}{close}")
}

fn program(imports: &str, declarations: &str, inner: &str) -> String {
    let nested = nested(inner);
    format!(
        "program capabilities FS FullAccess, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Core.Classes.LawfulClasses (charToInt)
{imports}
data Answer = Found Int | Absent

fn has (letters : List Char) (wanted : Int) : Bool =
  match letters {{
    Nil ↦ False;
    Cons letter rest ↦
      match eq_int (charToInt letter) wanted {{
        True ↦ True;
        False ↦ has rest wanted
      }}
  }}
{declarations}
proc step (letters : List Char) (length : Int) : HostIO FullAccess Answer visits [FS] =
  {nested}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦
      match arguments {{
        Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure (3 : UInt8));
        Cons word _ ↦
          host_bind
            FullAccess
            Answer
            ExitCode
            (step (string_to_list_char \"abcdefghijklmnopqrstuvwxyz\") (bytes_length word))
            (λanswer.
              match answer {{
                Found value ↦
                  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw value));
                Absent ↦ host_pure FullAccess ExitCode ExitCode.Success
              }})
      }}
  }}
"
    )
}

/// Exits 3 without an argument, and with the argument's length otherwise. The
/// build runs in `ken` itself, whose stack is the one a user has.
fn assert_builds_and_matches(source: &str) {
    // Inside the package, so that the catalog is found.
    let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).expect("program directory");
    let path = directory.path().join("program.ken");
    let profile = directory.path().join("profile.json");
    let artifact = directory.path().join("native");
    std::fs::write(&path, source).expect("write the program");
    std::fs::write(&profile, PROFILE).expect("write the profile");
    std::fs::create_dir(&artifact).expect("artifact directory");
    let ken = Path::new(env!("CARGO_BIN_EXE_ken"));
    let built = Command::new(ken)
        .arg("native-build")
        .args([&path, &artifact, &profile])
        .env_remove("RUST_MIN_STACK")
        .output()
        .expect("ken runs");
    assert!(
        built.status.success(),
        "native-build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let runs: [(&[&str], i32); 2] = [(&[], 3), (&["seven77"], 7)];
    for (arguments, status) in runs {
        let mut interpreter = Command::new(ken);
        interpreter.arg("run").arg(&path).arg("--").args(arguments);
        let mut native = Command::new(artifact.join("ken-starter"));
        native.args(arguments);
        for (lane, command) in [("ken run", &mut interpreter), ("native", &mut native)] {
            let done = command.output().expect("the program runs");
            assert!(
                done.status.code() == Some(status) && done.stdout.is_empty(),
                "{lane}, {arguments:?}: {done:?}"
            );
        }
    }
}

/// The innermost arm answers at once.
#[test]
fn seventeen_matches_around_an_answer() {
    assert_builds_and_matches(&program("", "", "host_pure FullAccess Answer (Found length)"));
}

/// The innermost arm opens a bracket, and its answer is matched on in turn.
#[test]
fn seventeen_matches_around_a_bracket() {
    let imports = "
import Capability.System.Buffer (BufferHandle)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer)
";
    let held = "
proc held
      (body : BufferHandle → HostIO FullAccess (ResourceBodyResult UInt8 Int))
    : HostIO FullAccess Answer
    visits [FS] =
  host_bind
    FullAccess
    (Result ResourceError (ResourceBracketResult UInt8 Int))
    Answer
    (withBuffer FullAccess UInt8 Int (64 : Int) body)
    (λoutcome.
      match outcome {
        Err _ ↦ host_pure FullAccess Answer Absent;
        Ok bracket ↦
          match bracket {
            ResourceBracketOk value ↦ host_pure FullAccess Answer (Found value);
            ResourceBracketBodyError _ ↦ host_pure FullAccess Answer Absent;
            ResourceBracketReleaseError _ ↦ host_pure FullAccess Answer Absent;
            ResourceBracketBodyAndReleaseError _ _ ↦ host_pure FullAccess Answer Absent
          }
      })
";
    let inner = "held (λ_. host_pure FullAccess (ResourceBodyResult UInt8 Int) \
                 (ResourceBodyOk UInt8 Int length))";
    assert_builds_and_matches(&program(imports, held, inner));
}
