//! `examples/echo/echo.ken.md` on a real host, through `ken run` and as a
//! native program.
//!
//! Every expected output, message and exit code is a constant recorded from
//! GNU `echo` 9.7 with `LC_ALL=C` on the same arguments, except where a test
//! says it pins one of the tool's stated divergences. Both lanes run the same
//! rows.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// A run took 12 to 39 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The native build took 134 to 315 s on a busy shared machine, of which about
// 120 s was processor time.
const BUILD: Duration = Duration::from_secs(1800);

/// The native program's stack, set for every run, so that the long STRING does
/// not depend on the caller's limit. It is Linux's default limit, which a user
/// starts from (`agent/playbooks/tools/stated-stacks.md`).
const NATIVE_STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// The arguments, and what they write to standard output.
type Row = (&'static [&'static [u8]], &'static [u8]);

const OPTION_ROWS: [Row; 12] = [
    (&[], b"\n"),
    (&[b"-n", b"a"], b"a"),
    (&[b"-neE", b"a\\t"], b"a\\t"),
    (&[b"-E", b"-e", b"a\\n"], b"a\n\n"),
    (&[b"-nx", b"a"], b"-nx a\n"),
    (&[b"-n", b"-xn", b"a"], b"-xn a"),
    (&[b"--help", b"x"], b"--help x\n"),
    (&[b"--", b"a"], b"-- a\n"),
    (&[b"-", b"a"], b"- a\n"),
    (&[b"a", b"-n"], b"a -n\n"),
    (&[b"", b"-n", b"a"], b" -n a\n"),
    (&[b"a\\tb\\c", b"b"], b"a\\tb\\c b\n"),
];

const ESCAPE_ROWS: [Row; 4] = [
    (&[b"-e", b"a\\tb\\c", b"z"], b"a\tb"),
    (&[b"-e", b"a", b"b\\cc", b"d"], b"a b"),
    (&[b"-e", b"a\\", b"tb"], b"a\\ tb\n"),
    (&[b"-e", b"\\0101\\x41\\e\\q"], b"AA\x1b\\q\n"),
];

const OCTET_ROWS: [Row; 2] = [
    (&[b"\xff\xfe", b"\x80"], b"\xff\xfe \x80\n"),
    (&[b"-e", b"\xff\\t\xfe", b"\x80"], b"\xff\t\xfe \x80\n"),
];

/// GNU prints its help and its version for these.
const TEXT_ROWS: [Row; 2] = [
    (&[b"--help"], b"--help\n"),
    (&[b"--version"], b"--version\n"),
];

/// With `POSIXLY_CORRECT` set, GNU takes `-E` as text and decodes the escape.
const POSIXLY_ROWS: [Row; 1] = [(&[b"-E", b"a\\tb"], b"a\\tb\n")];

const MANY: usize = 1000;

/// `x`, 1,000 times.
const MANY_ROWS: [Row; 1] = [(&[b"x" as &[u8]; MANY], &MANY_OUTPUT)];

const MANY_OUTPUT: [u8; 2 * MANY] = {
    let mut output = [b' '; 2 * MANY];
    let mut i = 0;
    while i < MANY {
        output[2 * i] = b'x';
        i += 1;
    }
    output[2 * MANY - 1] = b'\n';
    output
};

/// One STRING of 20,000 octets, and one after it that `\c` leaves out. A
/// native program that keeps stack for each octet dies of SIGSEGV here.
const LONG_ROWS: [Row; 1] = [(&[b"-e", &LONG_STRING, b"z"], &LONG_OUTPUT)];

const TABS: usize = 4999;

/// `a\tb`, 4,999 times, and then `\cxy`.
const LONG_STRING: [u8; 4 * TABS + 4] = {
    let mut string = [b'a'; 4 * TABS + 4];
    let mut i = 0;
    while i < TABS {
        string[4 * i + 1] = b'\\';
        string[4 * i + 2] = b't';
        string[4 * i + 3] = b'b';
        i += 1;
    }
    string[4 * TABS] = b'\\';
    string[4 * TABS + 1] = b'c';
    string[4 * TABS + 2] = b'x';
    string[4 * TABS + 3] = b'y';
    string
};

const LONG_OUTPUT: [u8; 3 * TABS] = {
    let mut output = [b'a'; 3 * TABS];
    let mut i = 0;
    while i < TABS {
        output[3 * i + 1] = b'\t';
        output[3 * i + 2] = b'b';
        i += 1;
    }
    output
};

/// The arguments, and the message and exit code on a full device.
const FULL_ROWS: [(&[&[u8]], &str, i32); 2] = [
    (&[b"a"], "echo: write error: No space left on device\n", 1),
    (&[b"-n"], "", 0),
];

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/echo/echo.ken.md")
}

/// How to start the tool, before its arguments.
enum Lane {
    Interpreter,
    Native(PathBuf),
}

impl Lane {
    fn command(&self) -> Command {
        match self {
            Lane::Interpreter => {
                let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
                command.arg("run").arg(source()).arg("--");
                command
            }
            Lane::Native(program) => {
                let mut command = Command::new(program);
                command.env_remove("KEN_HOST_OBSERVATION_PATH");
                // SAFETY: the forked process alone gets the stated stack,
                // through two async-signal-safe calls before exec.
                unsafe {
                    command.pre_exec(|| {
                        let mut limit = libc::rlimit {
                            rlim_cur: 0,
                            rlim_max: 0,
                        };
                        if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        limit.rlim_cur = NATIVE_STACK_BYTES;
                        if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                            return Err(std::io::Error::last_os_error());
                        }
                        Ok(())
                    });
                }
                command
            }
        }
    }

    /// Runs the tool, with stdout going to `/dev/full` if `full` and
    /// `POSIXLY_CORRECT` set if `posixly`, and returns its stdout, stderr and
    /// exit code.
    fn run(&self, args: &[&[u8]], full: bool, posixly: bool) -> (Vec<u8>, String, Option<i32>) {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let (out, err) = (dir.path().join("out"), dir.path().join("err"));
        let stdout = if full {
            File::options().write(true).open("/dev/full").unwrap()
        } else {
            File::create(&out).unwrap()
        };
        let mut command = self.command();
        if posixly {
            command.env("POSIXLY_CORRECT", "1");
        } else {
            command.env_remove("POSIXLY_CORRECT");
        }
        command
            .args(args.iter().map(|arg| OsStr::from_bytes(arg)))
            .current_dir(dir.path())
            .stdout(stdout)
            .stderr(File::create(&err).unwrap());
        let code = finish(command, RUN);
        let written = if full {
            Vec::new()
        } else {
            std::fs::read(&out).unwrap()
        };
        let messages = std::fs::read(&err).unwrap();
        (written, String::from_utf8(messages).unwrap(), code)
    }

    fn assert_rows(&self, rows: &[Row]) {
        self.assert_rows_with(rows, false);
    }

    fn assert_rows_with(&self, rows: &[Row], posixly: bool) {
        for (args, expected) in rows {
            let shown: Vec<_> = args
                .iter()
                .map(|arg| arg.escape_ascii().to_string())
                .collect();
            let (written, messages, code) = self.run(args, false, posixly);
            assert_eq!(
                written.escape_ascii().to_string(),
                expected.escape_ascii().to_string(),
                "stdout of {shown:?}; stderr {messages:?}"
            );
            assert_eq!((messages.as_str(), code), ("", Some(0)), "{shown:?}");
        }
    }

    fn assert_full_rows(&self) {
        for (args, message, code) in FULL_ROWS {
            let (_, messages, exit) = self.run(args, true, false);
            assert_eq!((messages.as_str(), exit), (message, Some(code)));
        }
    }
}

/// Runs `command` to its end, or panics after `limit`.
fn finish(mut command: Command, limit: Duration) -> Option<i32> {
    command
        .env_remove("RUST_MIN_STACK")
        .stdin(std::process::Stdio::null());
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > limit {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} exceeded {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!("{:?} (watchdog {limit:?})", started.elapsed());
    status.code()
}

fn native_program(dir: &Path) -> Lane {
    // The starter limits are too small for the error text's lookup and for
    // some escapes. The long STRING took 65,024 nodes and 120,064 words, so
    // about half the nodes and words are to spare.
    let region = serde_json::json!({
        "nodes": 131072, "words": 262144, "data_bytes": 1048576,
        "native_int_limbs": 65536,
    });
    let profile = serde_json::json!({
        "runtime": { "invocation_epochs": u64::MAX },
        "call_events": { "event_generations": u64::MAX, "live_pending_slots": 64 },
        "invocation": region,
        "persistent": region,
    });
    let profile_path = dir.join("profile.json");
    std::fs::write(&profile_path, profile.to_string()).unwrap();
    let errors = dir.join("build-errors");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("native-build")
        .arg(source())
        .arg(dir)
        .arg(profile_path)
        .stdout(std::process::Stdio::null())
        .stderr(File::create(&errors).unwrap());
    let code = finish(command, BUILD);
    assert_eq!(
        code,
        Some(0),
        "{}",
        String::from_utf8_lossy(&std::fs::read(&errors).unwrap())
    );
    Lane::Native(dir.join("ken-starter"))
}

/// Promise class: normative compatibility vector. `-nx a` is red if an
/// unknown letter is skipped or refused, and `a -n` if options are read
/// after the first text.
#[test]
fn only_leading_n_e_and_big_e_clusters_are_options() {
    Lane::Interpreter.assert_rows(&OPTION_ROWS);
}

/// Promise class: normative compatibility vector. The first two rows are red
/// if a STRING after `\c`, or the newline, is still written. The third is
/// red if the STRINGs are joined before they are decoded.
#[test]
fn escapes_are_decoded_in_each_string() {
    Lane::Interpreter.assert_rows(&ESCAPE_ROWS);
}

/// Promise class: normative compatibility vector. No STRING here is UTF-8.
#[test]
fn octets_that_are_not_utf8_are_unchanged() {
    Lane::Interpreter.assert_rows(&OCTET_ROWS);
}

/// Promise class: normative compatibility vector; the tool's own output,
/// two stated divergences. The first rows are red if the tool prints a help or
/// a version, and the last if it reads `POSIXLY_CORRECT`.
#[test]
fn help_version_and_posixly_correct_change_nothing() {
    Lane::Interpreter.assert_rows(&TEXT_ROWS);
    Lane::Interpreter.assert_rows_with(&POSIXLY_ROWS, true);
}

/// Promise class: normative compatibility vector. On the native program, with
/// this test's profile, the row is red if every octet is copied again for each
/// STRING: 724 such arguments then run out of memory.
#[test]
fn many_strings_are_written() {
    Lane::Interpreter.assert_rows(&MANY_ROWS);
}

/// Promise class: normative compatibility vector. Red if the octets come out
/// in the wrong order, or if one before `\c` is lost.
#[test]
fn a_long_string_is_decoded() {
    Lane::Interpreter.assert_rows(&LONG_ROWS);
}

/// Promise class: normative compatibility vector. With nothing to write, a
/// full device is no error.
#[test]
fn a_failed_write_is_reported() {
    Lane::Interpreter.assert_full_rows();
}

/// Promise class: normative compatibility vector. Every row of the tests
/// above, on the native program.
#[test]
fn the_native_program_gives_the_same_results() {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let native = native_program(dir.path());
    native.assert_rows(&OPTION_ROWS);
    native.assert_rows(&ESCAPE_ROWS);
    native.assert_rows(&OCTET_ROWS);
    native.assert_rows(&TEXT_ROWS);
    native.assert_rows_with(&POSIXLY_ROWS, true);
    native.assert_rows(&MANY_ROWS);
    native.assert_rows(&LONG_ROWS);
    native.assert_full_rows();
}
