//! RT-NATIVE-PRINT-THEN-THAW-LIST-OWNER AC-1 and AC-2: a bracket body may do a
//! host step and then build a list, decode octets or call a recursive function.
//!
//! Lowering compiles the continuation (K) of such a step inside another unit's
//! function: after a bracket's release, or where a composed return closes out.
//! That function's owner needs an ownership record for each aggregate the K
//! body builds, and that function needs a call target for each callee.
//!
//! Each test builds one fixture with `ken native-build`, runs the artifact and
//! `ken run` with the same argument, and compares exit status, stdout and
//! stderr.
//!
//! **Promise classes.** Agreement between the native and interpreter results is
//! a durable invariant. Each expected result is a normative compatibility
//! vector: it follows from the program's source.
//!
//! **MEASURED:** the programs build, and each argument gives the expected
//! result on both sides. **CLAIMED:** the owner list and the callee table cover
//! the K bodies lowered in another unit. **GAP:** the K of a deferred response
//! without a unit (core.rs `drive_response_at_source`) is not covered, and no
//! known program reaches it with a list or a call.
//!
//! **Controls.** Without the closeout half of `foreign_k_bodies`, the
//! `print_thaw` rows stop with "synthesized aggregate use has no planned
//! ownership record". Without the callee table, every row but the last stops
//! with "DeclarationRef has no planner-derived declaration call target".
//! Without the bracket half alone, no row fails: the K after a bracket's
//! release is library code that only returns (`release_if_live`), and wherever
//! these programs place it, the closeout half names it too. Without both
//! halves, the other rows but `recursion_after_clock` stop with the first text.
//! The rows in `the_shapes_that_built_before_still_agree` always pass.

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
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
}

fn run(command: &mut Command) -> Outcome {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    Outcome {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Builds `foreign_k_<name>.ken` once, then checks every `(argument, stdout,
/// status)` row against the artifact and the interpreter.
fn assert_rows(name: &str, rows: &[(&[u8], &str, i32)]) {
    let source = fixture(&format!("foreign_k_{name}.ken"));
    let artifact = tempfile::tempdir().unwrap();
    let build = run(Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(artifact.path())
        .arg(fixture("rt_native_result_join_phase/profile.json")));
    assert_eq!(build.status, Some(0), "{name}: native build: {}", build.stderr);

    for &(argument, stdout, status) in rows {
        let argument = OsStr::from_bytes(argument);
        let expected = Outcome {
            status: Some(status),
            stdout: stdout.to_owned(),
            stderr: String::new(),
        };
        let native = run(Command::new(artifact.path().join("ken-starter")).arg(argument));
        assert_eq!(native, expected, "{name} {argument:?}: native");
        let interpreted = run(Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&source)
            .arg("--")
            .arg(argument));
        assert_eq!(interpreted, expected, "{name} {argument:?}: interpreter");
    }
}

/// The octets of `xu` add up to 237, those of `abc` do not.
#[test]
fn a_list_folded_after_a_host_step_equals_the_interpreter() {
    assert_rows("list_after_clock", &[(b"xu", "", 0), (b"abc", "", 5), (b"", "", 5)]);
}

#[test]
fn a_number_folded_before_the_bracket_equals_the_interpreter() {
    assert_rows("number_after_clock", &[(b"xu", "", 0), (b"abc", "", 5)]);
}

#[test]
fn octets_decoded_after_a_host_step_equal_the_interpreter() {
    assert_rows(
        "decode_after_clock",
        &[(b"abc", "", 0), (b"ab", "", 5), (b"\xff", "", 6)],
    );
}

/// This program builds no list, so it needs only the callee.
#[test]
fn a_recursive_call_after_a_host_step_equals_the_interpreter() {
    assert_rows("recursion_after_clock", &[(b"abc", "", 0), (b"ab", "", 5)]);
}

#[test]
fn a_literal_thawed_after_a_print_equals_the_interpreter() {
    assert_rows("print_thaw", &[(b"xu", "p\n", 7)]);
}

#[test]
fn an_argument_thawed_after_a_print_equals_the_interpreter() {
    assert_rows("print_thaw_argument", &[(b"xu", "p\n", 7), (b"", "p\n", 5)]);
}

#[test]
fn a_thaw_whose_answer_is_unused_equals_the_interpreter() {
    assert_rows("print_thaw_no_match", &[(b"xu", "p\n", 7)]);
}

#[test]
fn a_thaw_after_two_prints_equals_the_interpreter() {
    assert_rows("print_print_thaw", &[(b"xu", "p\nq\n", 7)]);
}

#[test]
fn a_list_folded_after_an_inner_bracket_equals_the_interpreter() {
    assert_rows("nested", &[(b"xu", "p\nq\n", 7), (b"abc", "p\nq\n", 5)]);
}

#[test]
fn the_shapes_that_built_before_still_agree() {
    assert_rows("print_thaw_empty", &[(b"xu", "p\n", 5)]);
    assert_rows("thaw_print", &[(b"xu", "p\n", 7)]);
    assert_rows("thaw_thaw", &[(b"xu", "", 7)]);
    assert_rows("print_print", &[(b"xu", "p\nq\n", 7)]);
    assert_rows("thaw_print_thaw", &[(b"xu", "p\n", 7)]);
}
