//! RT-CONSOLE-READ-SIZE-LIMIT-SHARED AC-1: `read stream n` has one meaning for
//! every `Int` size, in the interpreter and in a native program.
//!
//! Each test builds one fixture with `ken native-build`, then runs the artifact
//! and `ken run` on the same input and compares both with one expected result.
//!
//! **Promise classes.** `spec/30-surface/38-ffi-io.md` §1.12 fixes the errors,
//! the upper bound of 65536 octets and that no size is too large; those are
//! normative compatibility vectors. It also lets a read answer fewer octets than
//! asked for. The exact counts are therefore not the contract: they are what
//! Linux answers for a regular file, recorded so that the two lanes are compared
//! with a constant. A host that answers a shorter nonempty prefix conforms.
//!
//! **MEASURED:** exit status, stdout and stderr for each size below, on input
//! longer than the limit. **CLAIMED:** both native `Int` readers separate a
//! negative size from one above `u64`, and both lanes apply one limit. **GAP:**
//! the input is a file, so no row reads from a pipe or a terminal, where a read
//! may answer fewer octets.
//!
//! **Controls.** The literal sizes reach the operation as specialized operands
//! and the parsed ones as carried words, so each test covers its own reader.
//! Without the shared limit, 65537 answers 65537 octets in both lanes. With the
//! sign dropped in one reader, 2^64 is `InvalidInput` in that reader's test.

#![cfg(target_os = "linux")]

use std::io::{Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LIMIT: usize = 65_536;

/// What the program prints. `Octets(n)` is the first `n` octets of the input.
#[derive(Clone, Copy)]
enum Answer {
    Octets(usize),
    Error(&'static str),
}
use Answer::{Error, Octets};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Builds `name` once, then checks every `(argument, what, answer)` row against
/// the artifact and the interpreter. `what` only labels a failure.
fn assert_rows(name: &str, rows: &[(&str, &str, Answer)]) {
    let source = fixture(name);
    let directory = tempfile::tempdir().unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(directory.path())
        .arg(fixture("rt_native_result_join_phase/profile.json"))
        .output()
        .unwrap();
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native build: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let input: Vec<u8> = (b'a'..=b'z').cycle().take(LIMIT + 5_000).collect();
    for &(argument, what, answer) in rows {
        let mut native = Command::new(directory.path().join("ken-starter"));
        native.arg(argument);
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&source).arg("--").arg(argument);
        for (lane, command) in [("native", &mut native), ("interpreter", &mut interpreter)] {
            // A file, not a pipe: one read answers every octet the limit allows.
            let mut stdin = tempfile::tempfile().unwrap();
            stdin.write_all(&input).unwrap();
            stdin.rewind().unwrap();
            let output = command.stdin(Stdio::from(stdin)).output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(0), "{lane} {what}: {stderr}");
            assert_eq!(stderr, "", "{lane} {what}");
            let expected = match answer {
                Octets(count) => &input[..count],
                Error(text) => text.as_bytes(),
            };
            assert!(
                output.stdout == expected,
                "{lane} {what}: expected {} octets, printed {}: {:?}",
                expected.len(),
                output.stdout.len(),
                String::from_utf8_lossy(&output.stdout[..output.stdout.len().min(40)])
            );
        }
    }
}

/// The argument selects a literal size by its position in the fixture.
#[test]
fn a_literal_console_read_size_has_one_meaning() {
    assert_rows(
        "console_read_size_literal.ken",
        &[
            ("0", "-1", Error("InvalidInput")),
            ("1", "0", Octets(0)),
            ("2", "1", Octets(1)),
            ("3", "65535", Octets(65_535)),
            ("4", "65536", Octets(LIMIT)),
            ("5", "65537", Octets(LIMIT)),
            ("6", "10^14", Octets(LIMIT)),
            ("7", "2^64 - 1", Octets(LIMIT)),
            ("8", "2^64", Octets(LIMIT)),
            // The size is checked before the host is asked about the stream.
            ("9", "-1 from Stdout", Error("InvalidInput")),
            ("10", "0 from Stdout", Error("Unsupported")),
        ],
    );
}

#[test]
fn a_parsed_console_read_size_has_one_meaning() {
    assert_rows(
        "console_read_size_parsed.ken",
        &[
            ("-1", "-1", Error("InvalidInput")),
            ("0", "0", Octets(0)),
            ("1", "1", Octets(1)),
            ("65535", "65535", Octets(65_535)),
            ("65536", "65536", Octets(LIMIT)),
            ("65537", "65537", Octets(LIMIT)),
            ("100000000000000", "10^14", Octets(LIMIT)),
            ("18446744073709551615", "2^64 - 1", Octets(LIMIT)),
            ("18446744073709551616", "2^64", Octets(LIMIT)),
        ],
    );
}
