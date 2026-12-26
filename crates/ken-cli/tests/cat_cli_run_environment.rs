//! `ken run` and a native program give the program the environment that the
//! command was started with (`process_environment` in
//! `Capability.Process.Environment`: an ordered list of raw pairs).
#![cfg(target_os = "linux")]

#[path = "support/exact_environment.rs"]
mod exact_environment;

use std::path::Path;
use std::process::Command;

/// Prints every pair of its environment as `<name><value>`, on a line of its
/// own.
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
          bytes_concat (bytes_concat b"<" (bytes_concat name b"><"))
          (bytes_concat value (bytes_concat b">\n" (lines rest)))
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

/// The entries that a program is started with, and what `PROGRAM` prints.
type Row = (&'static [&'static [u8]], &'static str);

/// An entry is split at its first `=`, and one without `=` gives no pair.
const ENTRY_ROWS: [Row; 8] = [
    (&[b"NOEQ", b"A=1"], "<A><1>\n"),
    (&[b"", b"A=1"], "<A><1>\n"),
    (&[b"=x", b"A=1"], "<><x>\n<A><1>\n"),
    (&[b"=x=y", b"A=1"], "<><x=y>\n<A><1>\n"),
    (&[b"Z=1", b"A=1", b"A=2"], "<Z><1>\n<A><1>\n<A><2>\n"),
    (&[b"A=1", b"B=", b"NOEQ"], "<A><1>\n<B><>\n"),
    (&[b"NOEQ"], ""),
    (&[], ""),
];

/// Runs `command` with exactly `entries` as its environment and compares what
/// `PROGRAM` prints.
fn check(mut command: Command, entries: &[&[u8]], expected: &str) {
    exact_environment::set_exact_environment(&mut command, entries);
    let ran = command.output().unwrap();
    let shown: Vec<_> = entries
        .iter()
        .map(|entry| entry.escape_ascii().to_string())
        .collect();
    assert_eq!(
        (
            ran.status.code(),
            String::from_utf8_lossy(&ran.stdout).as_ref(),
            String::from_utf8_lossy(&ran.stderr).as_ref(),
        ),
        (Some(0), expected, ""),
        "{shown:?}"
    );
}

/// A folder inside the checkout, so that the program resolves the catalog, with
/// `PROGRAM` in it.
fn program() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = dir.path().join("environment.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    (dir, source)
}

fn interpreted(source: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(source);
    command
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: what a program prints as its environment, started by `ken run`
/// with entries of every shape. CLAIMED: each entry gives the pair that the
/// rule in `Capability.Process.Environment` says, or none.
#[test]
fn an_entry_is_split_at_its_first_equals_sign_in_the_interpreter() {
    let (_dir, source) = program();
    for (entries, expected) in ENTRY_ROWS {
        check(interpreted(&source), entries, expected);
    }
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: the same rows on the native program, and rows with the name that
/// the native runtime reserves for its trace. CLAIMED: both lanes give the same
/// pairs, a program starts whatever its environment holds, and the reserved
/// entry works but is not among the pairs, also beside an entry without `=`.
#[test]
fn an_entry_is_split_at_its_first_equals_sign_in_a_native_program() {
    let (dir, _source) = program();
    let output = ken_cli::build_native_program_with_roots(
        PROGRAM,
        ken_cli::SourceFormat::Ken,
        &[Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
        "environment-entries",
        dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap();
    let native = || Command::new(&output.artifact.executable_path);
    for (entries, expected) in ENTRY_ROWS {
        check(native(), entries, expected);
    }
    let trace = dir.path().join("trace");
    let reserved = format!("KEN_HOST_OBSERVATION_PATH={}", trace.display());
    let entries: [&[u8]; 3] = [b"NOEQ", reserved.as_bytes(), b"A=1"];
    check(native(), &entries, "<A><1>\n");
    assert!(
        trace.exists(),
        "the reserved entry did not reach the runtime"
    );
    let without_a_path: [&[u8]; 2] = [b"KEN_HOST_OBSERVATION_PATH", b"A=1"];
    check(native(), &without_a_path, "<A><1>\n");
}

/// Promise class: durable invariant.
///
/// MEASURED: what a program prints as its environment, started by `ken run`
/// with names out of alphabetical order and one name three times.
/// CLAIMED: every pair arrives, octet for octet and in the order given, except
/// those with the name that `ken` reserves for its worker, and nothing is
/// added: that variable, as `ken` sets it, would show here. An entry without
/// `=` gives no pair and does not disturb the others.
#[test]
fn a_program_gets_every_entry_of_the_environment_in_order() {
    let (_dir, source) = program();
    let mut command = interpreted(&source);
    let entries: [&[u8]; 9] = [
        b"Z=1",
        b"KEN_CLI_WORKER_CHILD_FAULT_FD=caller",
        b"A=1",
        b"M=",
        b"NOEQ",
        b"A=2",
        b"KEN_CLI_WORKER_CHILD_FAULT_FD=",
        b"B=\xff=b",
        b"A=",
    ];
    exact_environment::set_exact_environment(&mut command, &entries);
    let ran = command.output().unwrap();
    let stderr = ran.stderr.escape_ascii().to_string();
    assert_eq!((ran.status.code(), stderr.as_str()), (Some(0), ""));
    assert_eq!(
        ran.stdout.escape_ascii().to_string(),
        b"<Z><1>\n<A><1>\n<M><>\n<A><2>\n<B><\xff=b>\n<A><>\n"
            .escape_ascii()
            .to_string()
    );
}
