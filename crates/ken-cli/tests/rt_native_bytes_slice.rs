//! RT-NATIVE-BYTES-SLICE-RUNTIME-SPAN: a native program slices bytes with a
//! start and a length known only at run time, exactly as the interpreter does.
//!
//! Each row runs the artifact and `ken run` with the same arguments and
//! compares both with a result written down here.
//!
//! **Promise classes.** Agreement between the two lanes is a durable invariant.
//! The expected results are normative compatibility vectors: a span that is
//! negative or passes the end gives `None`, and no partial slice is returned
//! (`spec/30-surface/38-ffi-io.md`, `bytes_slice`).
//!
//! **MEASURED:** standard output and exit status of both lanes. **CLAIMED:**
//! `bytes_slice` agrees with the interpreter for every form of `Bytes` and any
//! two `Int`s. **GAP:** the sources are a literal, an argument, a file's octets
//! and a concatenation, of at most 128 octets.
//!
//! **Control.** Before this change every build here stopped, either with
//! "bytes_slice requires Bytes and statically known Int bounds" or because a
//! run-time operand reached a specialized-only surface.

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
        let source = fixture("rt_native_bytes_slice").join(name);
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

    fn native(&self, arguments: &[&[u8]]) -> Output {
        self.run(
            Command::new(self.directory.path().join("ken-starter"))
                .args(arguments.iter().map(|argument| OsStr::from_bytes(argument))),
        )
    }

    fn interpreted(&self, arguments: &[&[u8]]) -> Output {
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
    fn assert_rows(&self, rows: &[(String, Vec<&[u8]>, i32, Vec<u8>)]) {
        // The interpreter elaborates the program again for each row.
        let failures: Vec<String> = std::thread::scope(|scope| {
            rows.chunks(rows.len().div_ceil(4))
                .map(|rows| scope.spawn(move || self.differing(rows)))
                .collect::<Vec<_>>()
                .into_iter()
                .flat_map(|lane| lane.join().unwrap())
                .collect()
        });
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    fn differing(&self, rows: &[(String, Vec<&[u8]>, i32, Vec<u8>)]) -> Vec<String> {
        let mut failures = Vec::new();
        for (row, arguments, status, stdout) in rows {
            for (lane, output) in [
                ("native", self.native(arguments)),
                ("interpreter", self.interpreted(arguments)),
            ] {
                if output.status.code() != Some(*status)
                    || output.stdout != *stdout
                    || !output.stderr.is_empty()
                {
                    failures.push(format!(
                        "{row}: {lane}: want {status} {:?}, got {} {:?} {:?}",
                        String::from_utf8_lossy(stdout),
                        output.status,
                        String::from_utf8_lossy(&output.stdout),
                        String::from_utf8_lossy(&output.stderr),
                    ));
                }
            }
        }
        failures
    }
}

/// The bounds that decide the answer, for a source of `source.len()` octets.
///
/// Four checks guard a slice, and each has a row that only it refuses: a start
/// of 2^64 with no octets wanted, a length of 2^64, a start one past the end
/// with no octets wanted, and a length one past the end. A 2^64 bound is held
/// as a small slot number, so without its check it would read as a bound inside
/// a source this long.
fn boundary_rows(source: &[u8]) -> Vec<(&'static str, String, String, Option<Vec<u8>>)> {
    let size = source.len();
    let slice = |start: usize, length: usize| Some(source[start..start + length].to_vec());
    let huge = "18446744073709551616";
    let row = |name, start: &dyn ToString, length: &dyn ToString, expected| {
        (name, start.to_string(), length.to_string(), expected)
    };
    vec![
        row("inside", &3, &5, slice(3, 5)),
        row("everything", &0, &size, slice(0, size)),
        row("the first octet", &0, &1, slice(0, 1)),
        row("the last octet", &(size - 1), &1, slice(size - 1, 1)),
        row("nothing, at the end", &size, &0, slice(size, 0)),
        row("start one past the end", &(size + 1), &0, None),
        row("length one past the end", &(size - 1), &2, None),
        row("negative start", &-1, &1, None),
        row("negative start, nothing wanted", &-1, &0, None),
        row("negative length", &1, &-1, None),
        row("start 2^64", &huge, &0, None),
        row("length 2^64", &0, &huge, None),
        row("start -2^64", &format!("-{huge}"), &0, None),
    ]
}

fn printed(slice: Option<Vec<u8>>) -> Vec<u8> {
    match slice {
        None => b"none".to_vec(),
        Some(octets) => [b"[", octets.as_slice(), b"]"].concat(),
    }
}

/// AC-1 and AC-2 for a literal, an argument and a concatenation. The bounds are
/// used where they are computed (`a`, `l`) and carried through a recursive
/// function's parameters (`c`, `m`).
#[test]
fn run_time_bounds_equal_the_interpreter() {
    let text: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let twice = [text, text].concat();
    let literal: &[u8] = b"0123456789abcdef";
    let jobs: [(&[u8], &str, &[u8], Option<&[u8]>); 5] = [
        (b"a", "argument", text, Some(text)),
        (b"c", "carried argument", text, Some(text)),
        (b"j", "concatenation", &twice, Some(text)),
        (b"l", "literal", literal, None),
        (b"m", "literal, carried bounds", literal, None),
    ];
    let bounds = jobs.map(|(_, _, source, _)| boundary_rows(source));
    let mut rows = Vec::new();
    for ((job, name, _, text), bounds) in jobs.iter().zip(&bounds) {
        for (row, start, length, expected) in bounds {
            let mut arguments = vec![*job, start.as_bytes(), length.as_bytes()];
            arguments.extend(*text);
            rows.push((
                format!("{name}: {row}"),
                arguments,
                0,
                printed(expected.clone()),
            ));
        }
    }
    let empty: &[u8] = b"";
    let octets: &[u8] = b"\xff\x80a\xc3";
    rows.push((
        "nothing of nothing".into(),
        vec![b"a", b"0", b"0", empty],
        0,
        b"[]".to_vec(),
    ));
    rows.push((
        "octets that are not UTF-8".into(),
        vec![b"c", b"1", b"3", octets],
        0,
        b"[\x80a\xc3]".to_vec(),
    ));
    Program::build("argv.ken").assert_rows(&rows);
}

/// AC-1 for a file's octets, and AC-3: the buffer holds the second reading by
/// the time the slice of the first is printed.
#[test]
fn a_slice_outlives_the_buffer_it_was_read_from() {
    let row = |name: &str, bounds: &'static [u8], expected: &[u8]| {
        (name.to_owned(), vec![bounds], 0, expected.to_vec())
    };
    Program::build("buffer.ken").assert_rows(&[
        row("inside", b"23", b"[cde]ijklmnop"),
        row("everything", b"08", b"[abcdefgh]ijklmnop"),
        row("nothing, at the end", b"80", b"[]ijklmnop"),
        row("one past the end", b"72", b"noneijklmnop"),
    ]);
}

/// AC-1 for the four programs the refusal was found with. Each exits with 2
/// plus the slice's length, or with 1 for `None`. The fifth slices a literal at
/// known bounds, which is still answered while compiling.
#[test]
fn the_reported_programs_equal_the_interpreter() {
    let programs: [(&str, &[(&[u8], i32)]); 5] = [
        ("s_top.ken", &[(b"ab", 3), (b"", 1)]),
        ("s_param.ken", &[(b"ab", 3), (b"", 1)]),
        // A row of ten spaces, cut to one more than the argument's length.
        (
            "s_width.ken",
            &[(b"ab", 5), (b"nine octe", 12), (b"ten octets", 1)],
        ),
        ("s_join.ken", &[(b"ab", 3), (b"abc", 3), (b"", 1)]),
        ("s_known.ken", &[(b"ab", 7)]),
    ];
    for (name, rows) in programs {
        let rows: Vec<_> = rows
            .iter()
            .map(|(argument, status)| {
                (
                    format!("{name} {argument:?}"),
                    vec![*argument],
                    *status,
                    Vec::new(),
                )
            })
            .collect();
        Program::build(name).assert_rows(&rows);
    }
}
