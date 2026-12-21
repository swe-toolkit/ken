//! RT-NATIVE-INT-TO-UINT64-RAW-CARRIED-OPERAND AC-1: a native program may pass
//! an `Int` computed from its arguments to `int_to_uint64_raw`.
//!
//! Each test builds one fixture with `ken native-build`, then runs the artifact
//! and `ken run` in the same directory with the same argument and compares exit
//! status, stdout and stderr.
//!
//! **Promise classes.** Agreement between the native and interpreter results is
//! a durable invariant. Each expected result is a normative compatibility
//! vector: `readAt` returns the octets at the offset, and `int_to_uint64_raw`
//! is value identity (`spec/10-kernel/18a-primitive-registry.md` §5.7).
//!
//! **MEASURED:** both programs build, and each argument gives the expected
//! result on both sides. **CLAIMED:** the primitive accepts a carried `Int` and
//! returns it exactly, above 64 bits as well as below. **GAP:** the `readAt`
//! row uses one-digit offsets, and the large row observes two values.
//!
//! **Control.** With `IntToUint64Raw` routed `SpecializedOnly`, both native
//! builds fail with "BoundaryCarrier: a primitive-call operand is a
//! specialized-only surface and a carried boundary word has no compile-time
//! template for it to read". The operand has to come out of a `match`: an
//! offset produced by outer arithmetic builds on either route.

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
}

fn run(command: &mut Command, directory: &Path) -> Outcome {
    let output = command
        .current_dir(directory)
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    Outcome {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Builds `name` once, then checks every `(argument, status, stdout)` row
/// against the artifact and the interpreter.
fn assert_rows(name: &str, rows: &[(&str, i32, &str)]) {
    let source = fixture(name);
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("input.bin"), b"abcdefghijklmnop").unwrap();
    let artifact = directory.path().join("artifact");
    std::fs::create_dir(&artifact).unwrap();
    let build = run(
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(&artifact)
            .arg(fixture("rt_native_result_join_phase/profile.json")),
        directory.path(),
    );
    assert_eq!(
        build.status,
        Some(0),
        "{name}: native build: {}",
        build.stderr
    );

    for &(argument, status, stdout) in rows {
        let expected = Outcome {
            status: Some(status),
            stdout: stdout.to_owned(),
            stderr: String::new(),
        };
        let native = run(
            Command::new(artifact.join("ken-starter")).arg(argument),
            directory.path(),
        );
        assert_eq!(native, expected, "{name} {argument}: native");
        let interpreted = run(
            Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("run")
                .arg(&source)
                .arg("--")
                .arg(argument),
            directory.path(),
        );
        assert_eq!(interpreted, expected, "{name} {argument}: interpreter");
    }
}

#[test]
fn read_at_an_offset_from_an_argument_equals_the_interpreter() {
    assert_rows(
        "int_to_uint64_raw_carried_read_at.ken",
        &[("0", 0, "abcd"), ("3", 0, "defg"), ("9", 0, "jklm")],
    );
}

/// `2^70 + 7` and `2^70 + 8` differ only below bit 64, and `7` is what a
/// 64-bit truncation of the first would leave.
#[test]
fn a_carried_int_beyond_64_bits_stays_exact() {
    assert_rows(
        "int_to_uint64_raw_carried_big_int.ken",
        &[
            ("1180591620717411303431", 41, ""),
            ("1180591620717411303432", 42, ""),
            ("7", 42, ""),
        ],
    );
}
