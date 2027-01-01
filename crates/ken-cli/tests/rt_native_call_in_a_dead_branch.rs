//! RT-NATIVE-CALL-IN-A-DEAD-BRANCH: a loop that is called only from a branch
//! which can never be taken does not stop the native build.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes; and for one
//! program the set of declarations that the preparation reports beside the set
//! that it lowers. **CLAIMED:** the closure that owns the recursion slots and
//! the bracket regions is the one that is lowered. **GAP:** a dead loop whose
//! own body cannot be normalized or planned is still refused, because the
//! closure is taken from the normalized bodies.
//!
//! **Promise class:** durable invariants. Each output is a normative
//! compatibility vector, read off the program.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::Command;

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const SHARED: &str = r#"program capabilities FS FullAccess

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult, withBuffer)

const Written : Type = Result IOError Unit

const Body : Type = ResourceBodyResult Unit Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

proc say : HostIO FullAccess Written visits [Console] =
  host_console FullAccess Written (write ConsoleStream.Stdout b"x\n")

fn code (value : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw value))

const three : Nat = Suc (Suc (Suc Zero))
"#;

/// Its bind starts with a match that is decided only when the program runs.
const LOOP: &str = r#"
proc loop (fuel : Nat) (seen : Int) : HostIO FullAccess Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure FullAccess Int seen;
    Suc rest ↦
      host_bind
        FullAccess
        Written
        Int
        (match leq_int seen (50 : Int) {
          True ↦ say;
          False ↦ host_pure FullAccess Written (Err IOError Unit IOError.InvalidInput)
        })
        (λanswer.
          match answer {
            Err _ ↦ host_pure FullAccess Int (70 : Int);
            Ok _ ↦ loop rest (add_int seen (1 : Int))
          })
  }
"#;

/// Its bind starts with a plain effect.
const PLAIN_LOOP: &str = r#"
proc loop (fuel : Nat) (seen : Int) : HostIO FullAccess Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure FullAccess Int seen;
    Suc rest ↦ host_bind FullAccess Written Int say (λ_. loop rest (add_int seen (1 : Int)))
  }
"#;

const BRACKET_LOOP: &str = r#"
proc loop (fuel : Nat) (seen : Int) : HostIO FullAccess Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure FullAccess Int seen;
    Suc rest ↦
      host_bind
        FullAccess
        Bracket
        Int
        (withBuffer FullAccess Unit Unit (8 : Int)
          (λ_.
            host_bind FullAccess Written Body say
              (λ_. host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit))))
        (λ_. loop rest (add_int seen (1 : Int)))
  }
"#;

/// Calls `loop` only in a branch that is never taken.
const OUTER_WITH_A_DEAD_CALL: &str = r#"
proc outer (fuel : Nat) (seen : Int) : HostIO FullAccess Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure FullAccess Int seen;
    Suc rest ↦
      host_bind
        FullAccess
        Written
        Int
        say
        (λ_.
          match leq_int (1 : Int) (0 : Int) {
            True ↦ loop rest seen;
            False ↦ outer rest (add_int seen (1 : Int))
          })
  }
"#;

const OUTER: &str = r#"
proc outer (fuel : Nat) (seen : Int) : HostIO FullAccess Int visits [FS, Console] =
  match fuel {
    Zero ↦ host_pure FullAccess Int seen;
    Suc rest ↦
      host_bind FullAccess Int Int (loop rest seen) (λnext. outer rest (add_int next (1 : Int)))
  }
"#;

/// `main` ends with `called`'s answer if `low` is at most 0, and with 5 if not.
fn program(procedures: &[&str], low: u8, called: &str) -> String {
    format!(
        r#"{SHARED}{}
proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match leq_int ({low} : Int) (0 : Int) {{
    True ↦ host_bind FullAccess Int ExitCode ({called} three (0 : Int)) code;
    False ↦ code (5 : Int)
  }}
"#,
        procedures.concat()
    )
}

/// Both lanes print `output`, nothing on stderr, and end with `status`.
fn assert_ends(program: &str, status: i32, output: &str) {
    // Below the checkout, where the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::write(path("program.ken"), program).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let built = Command::new(KEN)
        .arg("native-build")
        .args([path("program.ken"), path("artifact"), path("profile.json")])
        .output()
        .expect("native build");
    assert!(
        built.status.success(),
        "the program does not build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    let mut interpreter = Command::new(KEN);
    interpreter.arg("run").arg(path("program.ken"));
    for (lane, mut command) in [
        ("interpreter", interpreter),
        ("native", Command::new(starter)),
    ] {
        let ended = command
            .current_dir(directory.path())
            .output()
            .expect("it runs");
        assert_eq!(
            (
                ended.status.code(),
                String::from_utf8_lossy(&ended.stdout).as_ref(),
                String::from_utf8_lossy(&ended.stderr).as_ref(),
            ),
            (Some(status), output, ""),
            "{lane}"
        );
    }
}

#[test]
fn a_loop_called_only_in_a_dead_branch() {
    assert_ends(&program(&[LOOP], 1, "loop"), 5, "");
}

#[test]
fn a_dead_loop_that_holds_a_bracket() {
    assert_ends(&program(&[BRACKET_LOOP], 1, "loop"), 5, "");
}

#[test]
fn a_dead_call_in_a_live_loop() {
    assert_ends(
        &program(&[LOOP, OUTER_WITH_A_DEAD_CALL], 0, "outer"),
        3,
        "x\nx\nx\n",
    );
}

#[test]
fn a_dead_call_of_a_loop_that_calls_another() {
    assert_ends(&program(&[LOOP, OUTER], 1, "outer"), 5, "");
}

/// The loop owns no recursion slot, so the program built before the closure was
/// taken from the normalized bodies. The report then named a loop that is not
/// lowered.
#[test]
fn the_reported_closure_is_the_lowered_one() {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let source = CompilerSource::new("src/main.ken", program(&[PLAIN_LOOP], 1, "loop"))
        .with_roots(vec![catalog]);
    let preparation =
        prepare_native_program_sources("ken_program", vec![source]).expect("native preparation");
    let reported = preparation
        .executable_closure()
        .iter()
        .map(ToString::to_string)
        .collect::<BTreeSet<_>>();
    let lowered = preparation
        .runtime_program()
        .declarations
        .iter()
        .map(|declaration| declaration.symbol.clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(reported, lowered);
}
