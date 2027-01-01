//! RT-NATIVE-BYTES-AT-COMPUTED-INDEX: a native program takes one octet out of bytes at a
//! place that it computes, exactly as the interpreter does.
//!
//! Each row runs the artifact and compares it with a result written down here. So does
//! `ken run`, which takes the many rows of `argv.ken` in one run, because it checks the
//! program again each time.
//!
//! **Promise classes.** Agreement between the two lanes is a durable invariant. The
//! expected results are normative compatibility vectors: an index that is negative or not
//! below the length gives `None` (`spec/30-surface/38-ffi-io.md`, `bytes_at`).
//!
//! **MEASURED:** standard output, standard error and exit status of both lanes.
//! **CLAIMED:** `bytes_at` agrees with the interpreter for every form of `Bytes` and any
//! `Int`, and reads nothing outside the bytes. **GAP:** the sources are a literal, an
//! argument, a file's octets and a concatenation, of at most 128 octets. That nothing
//! outside is read is seen only by the answer `None`. The answer is matched where it is
//! made, or in a function that gets it. One that has to be stored as data is refused, as it
//! is at an index known to the compiler.

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

struct Program {
    source: PathBuf,
    directory: tempfile::TempDir,
}

impl Program {
    fn build(name: &str) -> Self {
        let source = fixture("rt_native_bytes_at").join(name);
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("input.bin"), b"abcdefghijklmnop").unwrap();
        let program = Self { source, directory };
        let build = program.run(
            Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("native-build")
                .arg(&program.source)
                .arg(program.directory.path())
                .arg(fixture("rt_native_result_join_phase/profile.json")),
        );
        assert_eq!(
            build.status.code(),
            Some(0),
            "{name}: native build: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        program
    }

    fn run(&self, command: &mut Command) -> Output {
        command
            .current_dir(self.directory.path())
            .output()
            .unwrap_or_else(|error| panic!("{command:?}: {error}"))
    }

    fn native(&self, arguments: &[Vec<u8>]) -> Output {
        self.run(
            Command::new(self.directory.path().join("ken-starter"))
                .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))),
        )
    }

    fn interpreted(&self, arguments: &[Vec<u8>]) -> Output {
        self.run(
            Command::new(env!("CARGO_BIN_EXE_ken"))
                .arg("run")
                .arg(&self.source)
                .arg("--")
                .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))),
        )
    }

    /// Check both lanes against `(row, arguments, exit status, standard output)`,
    /// and name every row that differs.
    fn assert_rows(&self, rows: &[Row]) {
        let mut failures = self.native_failures(rows);
        for row in rows {
            failures.extend(row.difference("interpreter", &self.interpreted(&row.arguments)));
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    fn native_failures(&self, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .filter_map(|row| row.difference("native", &self.native(&row.arguments)))
            .collect()
    }
}

struct Row {
    name: String,
    arguments: Vec<Vec<u8>>,
    status: i32,
    stdout: Vec<u8>,
}

impl Row {
    fn difference(&self, lane: &str, output: &Output) -> Option<String> {
        let equal = output.status.code() == Some(self.status)
            && output.stdout == self.stdout
            && output.stderr.is_empty();
        (!equal).then(|| {
            format!(
                "{}: {lane}: want {} \"{}\", got {} \"{}\" {:?}",
                self.name,
                self.status,
                self.stdout.escape_ascii(),
                output.status,
                output.stdout.escape_ascii(),
                String::from_utf8_lossy(&output.stderr),
            )
        })
    }
}

/// The places that decide the answer, for a source of `source.len()` octets.
///
/// Two checks guard a place. An Int beyond 64 bits is held as a small slot number, so
/// without the check of its form it would read as a place inside a source this long. The
/// other check is that the place is below the length, where a negative one reads as unsigned.
fn places(source: &[u8]) -> Vec<(&'static str, String, Option<u8>)> {
    let size = source.len();
    let huge = "18446744073709551616";
    vec![
        ("the first octet", "0".into(), Some(source[0])),
        ("inside", "3".into(), Some(source[3])),
        (
            "the last octet",
            (size - 1).to_string(),
            Some(source[size - 1]),
        ),
        ("one past the last", size.to_string(), None),
        ("two past the last", (size + 1).to_string(), None),
        ("negative", "-1".into(), None),
        (
            "the largest that is held in 64 bits",
            i64::MAX.to_string(),
            None,
        ),
        (
            "the smallest that is held in 64 bits",
            i64::MIN.to_string(),
            None,
        ),
        ("2^63", "9223372036854775808".into(), None),
        ("2^64", huge.into(), None),
        ("-2^64", format!("-{huge}"), None),
    ]
}

/// One row of `argv.ken`, which prints a line.
fn job(name: String, job: u8, index: &str, text: &[u8], octet: Option<u8>) -> Row {
    Row {
        name,
        arguments: vec![vec![job], index.into(), text.to_vec()],
        status: 0,
        stdout: match octet {
            None => b"none\n".to_vec(),
            Some(octet) => vec![b'[', octet, b']', b'\n'],
        },
    }
}

/// AC-1 and AC-2 for a literal, an argument and a concatenation. The index is used where it
/// is computed (`a`, `b`, `l`) and carried through a recursive function's parameters (`c`,
/// `m`).
#[test]
fn a_computed_index_equals_the_interpreter() {
    let text: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let twice = [text, text].concat();
    let literal: &[u8] = b"0123456789abcdef";
    let mut rows = Vec::new();
    for (letter, name, text, source) in [
        (b'a', "argument", text, text),
        (b'b', "index from above 2^64", text, text),
        (b'c', "carried argument", text, text),
        (b'j', "concatenation", text, &twice),
        (b'l', "literal", b"", literal),
        (b'm', "literal, carried index", b"", literal),
    ] {
        for (place, index, octet) in places(source) {
            rows.push(job(format!("{name}: {place}"), letter, &index, text, octet));
        }
    }
    let octets: &[u8] = b"\xff\x80a\xc3";
    for (name, letter, index, text, octet) in [
        ("no octets", b'a', "0", &b""[..], None),
        ("no octets, carried", b'c', "0", b"", None),
        ("an octet of 255", b'c', "0", octets, Some(0xff)),
        ("an octet of 128", b'a', "1", octets, Some(0x80)),
    ] {
        rows.push(job(name.into(), letter, index, text, octet));
    }
    let program = Program::build("argv.ken");
    let mut failures = program.native_failures(&rows);
    let all = Row {
        name: "every row".into(),
        arguments: rows.iter().flat_map(|row| row.arguments.clone()).collect(),
        status: 0,
        stdout: rows.iter().flat_map(|row| row.stdout.clone()).collect(),
    };
    failures.extend(all.difference("interpreter", &program.interpreted(&all.arguments)));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// AC-1 for the octets that a file left in a buffer.
#[test]
fn a_computed_index_into_octets_out_of_a_buffer() {
    let row = |name: &str, index: &[u8], expected: &[u8]| Row {
        name: name.into(),
        arguments: vec![index.to_vec()],
        status: 0,
        stdout: expected.to_vec(),
    };
    Program::build("buffer.ken").assert_rows(&[
        row("the first octet", b"0", b"a"),
        row("the last octet", b"7", b"h"),
        row("one past the last", b"8", b"none"),
    ]);
}

/// AC-1 for the three programs the refusal was found with. Their index is the number of
/// operands, the same less one, and the same above 2^64.
#[test]
fn the_reported_programs_equal_the_interpreter() {
    let programs: [(&str, [i32; 3]); 3] = [
        ("at_const.ken", [9, 65, 66]),
        ("at_cat.ken", [65, 65, 65]),
        ("at_big.ken", [9, 9, 9]),
    ];
    for (name, statuses) in programs {
        let rows: Vec<_> = statuses
            .iter()
            .enumerate()
            .map(|(count, status)| Row {
                name: format!("{name} {count}"),
                arguments: vec![b"x".to_vec(); count],
                status: *status,
                stdout: Vec::new(),
            })
            .collect();
        Program::build(name).assert_rows(&rows);
    }
}
