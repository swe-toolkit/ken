//! `ken run` gives the program the environment that the command was started
//! with (`process_environment` in `Capability.Process.Environment`: an ordered
//! list of raw pairs).
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;

use std::process::Command;

/// Prints every entry of its environment on a line of its own.
const PROGRAM: &str = r#"program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Environment (process_environment)

import Capability.Process.Exit (host_bind, host_console, host_pure)

fn lines (entries : List (Prod Bytes Bytes)) : Bytes =
  match entries {
    Nil ↦ b"";
    Cons entry rest ↦
      match entry {
        MkProd name value ↦
          bytes_concat name
          (bytes_concat b"=" (bytes_concat value (bytes_concat b"\n" (lines rest))))
      }
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  host_bind
    APartial
    (Result IOError Unit)
    ExitCode
    (host_console
      APartial
      (Result IOError Unit)
      (write ConsoleStream.Stdout (lines (process_environment input))))
    (λ_. host_pure APartial ExitCode ExitCode.Success)
"#;

/// Promise class: durable invariant.
///
/// MEASURED: what a program prints as its environment, started by `ken run`
/// with names out of alphabetical order and one name three times.
/// CLAIMED: every entry arrives, in the order given, except those with the
/// name that `ken` reserves for its worker, and nothing is added: that
/// variable, as `ken` sets it, would show here. THE GAP: entries without `=`,
/// which `ken run` leaves out.
#[test]
fn a_program_gets_every_entry_of_the_environment_in_order() {
    // Inside the checkout, so the program resolves the catalog.
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = dir.path().join("environment.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(&source);
    let entries: [&[u8]; 8] = [
        b"Z=1",
        b"KEN_CLI_WORKER_CHILD_FAULT_FD=caller",
        b"A=1",
        b"M=",
        b"A=2",
        b"KEN_CLI_WORKER_CHILD_FAULT_FD=",
        b"B=\xff=b",
        b"A=",
    ];
    exact_environment::set_exact_environment(&mut command, &entries);
    let ran = command.output().unwrap();
    let stderr = ran.stderr.escape_ascii().to_string();
    assert_eq!((ran.status.code(), stderr.as_str()), (Some(0), ""));
    let reserved = b"KEN_CLI_WORKER_CHILD_FAULT_FD=";
    let passed_on: Vec<&[u8]> = entries
        .into_iter()
        .filter(|entry| !entry.starts_with(reserved))
        .collect();
    let expected = [passed_on.join(&b'\n'), b"\n".to_vec()].concat();
    assert_eq!(
        ran.stdout.escape_ascii().to_string(),
        expected.escape_ascii().to_string()
    );
}
