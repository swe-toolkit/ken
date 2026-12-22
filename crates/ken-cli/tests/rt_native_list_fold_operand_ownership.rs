//! RT-NATIVE-LIST-FOLD-READAT-OFFSET-OWNERSHIP AC-1, AC-2 and AC-3: a native
//! program may compute a host operation's operand from the list that
//! `bytes_to_list` makes, inside the bracket body that performs the operation.
//!
//! Each test builds one fixture with `ken native-build`, then runs the artifact
//! and `ken run` in separate copies of one directory with the same argument. It
//! compares exit status, stdout, stderr and the file the program writes.
//!
//! **Promise classes.** Agreement between the native and interpreter results is
//! a durable invariant. Each expected result is a normative compatibility
//! vector: the operand is the argument's decimal value, and the operations
//! behave as `spec/30-surface/38-ffi-io.md` states.
//!
//! **MEASURED:** the three programs build, and each argument gives the expected
//! result on both sides. **CLAIMED:** a list built while lowering an operand has
//! an ownership record under the owner that lowers it. **GAP:** no row reaches
//! an operand of a pending-Vis successor, which shares the lowering function and
//! the repair but has no known program that fails without it.
//!
//! **Control.** Without the operand half of source (c) in
//! `inline_synthesized_seat_emission_owners`, each native build stops with
//! "synthesized aggregate use has no planned ownership record", role
//! `Constructor(Fixed(ListNil))`. The two-digit arguments matter: a parse that
//! reads one digit through `bytes_at` builds with or without the repair.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    status: Option<i32>,
    stdout: String,
    stderr: String,
    /// The length of `out.bin`, when the program made one.
    written: Option<u64>,
}

/// Runs `command` in a fresh directory that holds only `input.bin`.
fn run(command: &mut Command) -> Outcome {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("input.bin"), b"abcdefghijklmnop").unwrap();
    let output = command
        .current_dir(directory.path())
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    Outcome {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        written: std::fs::metadata(directory.path().join("out.bin"))
            .ok()
            .map(|metadata| metadata.len()),
    }
}

/// Builds `name` once, then checks every `(argument, stdout, written)` row
/// against the artifact and the interpreter.
fn assert_rows(name: &str, rows: &[(&str, &str, Option<u64>)]) {
    let source = fixture(name);
    let artifact = tempfile::tempdir().unwrap();
    let build = run(Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(artifact.path())
        .arg(fixture("rt_native_result_join_phase/profile.json")));
    assert_eq!(
        build.status,
        Some(0),
        "{name}: native build: {}",
        build.stderr
    );

    for &(argument, stdout, written) in rows {
        let expected = Outcome {
            status: Some(0),
            stdout: stdout.to_owned(),
            stderr: String::new(),
            written,
        };
        let native = run(Command::new(artifact.path().join("ken-starter")).arg(argument));
        assert_eq!(native, expected, "{name} {argument}: native");
        let interpreted = run(Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&source)
            .arg("--")
            .arg(argument));
        assert_eq!(interpreted, expected, "{name} {argument}: interpreter");
    }
}

/// AC-1: `99` is past the end of the 16-octet file.
#[test]
fn a_folded_read_offset_equals_the_interpreter() {
    assert_rows(
        "list_fold_operand_read_at.ken",
        &[
            ("0", "abcd", None),
            ("3", "defg", None),
            ("12", "mnop", None),
            ("99", "eof", None),
        ],
    );
}

/// AC-3, a different operation: `setLength` with no buffer.
#[test]
fn a_folded_file_length_equals_the_interpreter() {
    assert_rows(
        "list_fold_operand_set_length.ken",
        &[
            ("0", "length set", Some(0)),
            ("3", "length set", Some(3)),
            ("12", "length set", Some(12)),
        ],
    );
}

/// AC-3, several seats: the list is lowered at three operand seats under two
/// owners. A buffer of size `1`, the first digit of `12`, would print `a`.
#[test]
fn a_folded_buffer_size_equals_the_interpreter() {
    assert_rows(
        "list_fold_operand_buffer_size.ken",
        &[
            ("0", "buffer error", None),
            ("3", "abc", None),
            ("12", "abcd", None),
        ],
    );
}
