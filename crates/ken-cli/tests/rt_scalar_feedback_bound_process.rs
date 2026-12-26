//! Scalar-admission feedback on the checked bound-process route.
//!
//! Lowering refuses a planned scalar join whose arm is not a scalar, and the
//! compiler plans the program again with that join carried. One attempt must
//! find every such join it can reach: a program whose refused joins double per
//! added piece otherwise costs a whole plan for each of them.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `spaced` over a list of `columns` columns. A column is a match, and the
/// columns after it are written out in both of its arms, so the joins double
/// per column. The copies stand in the source because the compiler makes none:
/// it binds an argument that computes once, however often it is used. A column
/// shows its own letter when the first argument is at least its place long.
fn columns_program(columns: usize) -> String {
    let mut nested = "(Nil Bytes)".to_owned();
    for place in (1..=columns).rev() {
        let letter = char::from(b'a' + u8::try_from(place - 1).unwrap());
        nested = format!(
            "(match leq_int {place} (bytes_length first) {{ \
               False ↦ {nested}; True ↦ Cons Bytes b\"{letter}\" {nested} }})"
        );
    }
    format!(
        r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)

fn spaced (parts : List Bytes) : Bytes =
  match parts {{ Nil ↦ b""; Cons part rest ↦ bytes_concat part (spaced rest) }}

proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [FS, Console] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure AFull ExitCode (ExitCode.Failure 9);
      Cons first _ ↦
        host_bind AFull (Result IOError Unit) ExitCode
          (host_console AFull (Result IOError Unit)
            (write ConsoleStream.Stdout (spaced {nested})))
          (λ_. host_pure AFull ExitCode ExitCode.Success)
    }}
  }}
"#
    )
}

/// The compiler runs on the CLI worker's stated stack of 256 MiB, as it does
/// in `ken native-build`.
fn on_compiler_stack(row: fn()) {
    std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(row)
        .expect("compiler thread")
        .join()
        .expect("the row passes");
}

fn assert_two_attempts(columns: usize) {
    // Under the workspace, so `ken run` finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("columns.ken");
    let program = columns_program(columns);
    std::fs::write(&source, &program).unwrap();
    let artifact = directory.path().join("artifact");
    let (built, observations) = ken_runtime::with_scalar_join_feedback_attempts(|| {
        ken_cli::build_native_program_with_roots(
            &program,
            ken_cli::SourceFormat::Ken,
            &checked_catalog_roots(),
            "scalar-feedback-columns",
            &artifact,
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
    });
    built.expect("the columns program builds");

    // Promise class: durable feedback-loop invariant. MEASURED: attempts and
    // refused origins at two sizes. CLAIMED: one attempt records every refused
    // join it reaches, so the attempts do not follow the number of joins. THE
    // GAP: a join refused only once an enclosing join is carried would still
    // cost an attempt of its own; this program has none.
    assert_eq!(observations.len(), 1, "exactly one bound-process compile");
    let record = &observations[0];
    let refused: BTreeSet<u32> = record.refused_origins.iter().copied().collect();
    assert!(
        refused.len() > columns,
        "the program must refuse more joins than it has columns: {refused:?}"
    );
    assert_eq!(refused.len(), record.refused_origins.len(), "no origin is refused twice");
    assert_eq!(record.forced_origins, refused, "only refused joins are forced to carriers");
    assert_eq!(record.attempts, 2, "one attempt that refuses, then one that succeeds");

    let starter = artifact.join("ken-starter");
    for length in 0..=6 {
        let argument = "z".repeat(length);
        let interpreted = run(
            Command::new(env!("CARGO_BIN_EXE_ken")).arg("run").arg(&source).arg("--").arg(&argument),
        );
        let native = run(Command::new(&starter).arg(&argument));
        let expected: String = ('a'..).take(length.min(columns)).collect();
        assert_eq!(interpreted.stdout, expected.as_bytes(), "length {length}: interpreter");
        assert_eq!(native.stdout, interpreted.stdout, "length {length}: native output");
        assert_eq!(interpreted.status.code(), Some(0), "length {length}: interpreter");
        assert_eq!(native.status.code(), Some(0), "length {length}: native");
    }
}

fn run(command: &mut Command) -> Output {
    command.output().expect("the program starts")
}

#[test]
fn four_columns_take_two_attempts() {
    on_compiler_stack(|| assert_two_attempts(4));
}

#[test]
fn six_columns_take_two_attempts() {
    on_compiler_stack(|| assert_two_attempts(6));
}

fn checked_catalog_roots() -> [PathBuf; 1] {
    [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}
