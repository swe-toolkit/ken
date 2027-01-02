//! APP-COREUTILS-FACTOR: `examples/factor/factor.ken` on a real host,
//! through `ken run`.
//!
//! The expected lines come from two independent sources: `factors`, a Rust
//! trial division that does not use the Ken package, and the lines GNU
//! coreutils 9.7 `factor` printed under `LC_ALL=C` for the frame's operands.
//! Each named row asserts both.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

// A run took 7 to 10 s locally, one run at a time, checking included; the
// longest is 1001. About twelve times the longest absorbs a shared CI runner
// running these tests side by side.
const RUN: Duration = Duration::from_secs(120);

// The frame's bound on waiting for the first line. A small operand's line took
// about 10 s locally, nearly all of it checking the program. The operand after
// it, `SLOW`, does not finish in 120 s, so a run that factors it before the
// first write cannot meet this bound.
const FIRST_LINE: Duration = Duration::from_secs(60);

// An operand that `factors` takes longer than `FIRST_LINE` to finish: the
// README's GAP section records that 1009 does not finish within 120 s. The
// timing rows detect a run that factors it before writing the line ahead of it
// only while that holds. When `factors` gets fast enough to finish this
// operand within `FIRST_LINE`, recut it to a larger one that does not, or the
// rows still pass but no longer catch that regression.
const SLOW: &str = "1009";

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const USAGE: &[u8] = b"usage: factor NUMBER...\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factor/factor.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs factor in a fresh directory with `args` as its arguments.
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run(args: &[&str], full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("ken run exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "factor {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("factor exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// The prime factors of `n` in ascending order, with repetitions, by trial
/// division; none for 0 and 1.
fn factors(mut n: u64) -> Vec<u64> {
    let mut found = Vec::new();
    let mut d = 2;
    while n >= 2 {
        if n % d == 0 {
            found.push(d);
            n /= d;
        } else {
            d += 1;
        }
    }
    found
}

fn line(n: u64) -> String {
    let mut text = format!("{n}:");
    for p in factors(n) {
        text.push_str(&format!(" {p}"));
    }
    text.push('\n');
    text
}

fn invalid(text: &str) -> String {
    format!("factor: '{text}' is not a valid positive integer\n")
}

fn assert_factors(args: &[&str], expected: &str) {
    let ran = run(args, false);
    assert_eq!(
        ran.code,
        0,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout), expected, "{args:?}");
    assert!(ran.stderr.is_empty(), "{args:?}");
}

/// AC-1. Promise class: normative compatibility vector. The lines are what
/// GNU `factor` printed for the frame's operands, and the Rust oracle is
/// asserted to agree with each before the tool is compared. MEASURED: stdout
/// bytes and exit code for each operand alone. CLAIMED: the output is GNU's,
/// byte for byte, so the factors are ascending, each follows one space, and
/// the line names the parsed value (`007` prints `7: 7`). THE GAP: operands
/// are small; 65536 and primes above about 600 take longer than a row may,
/// as the README records.
#[test]
fn each_operand_prints_gnu_line() {
    let named: [(&str, u64, &str); 8] = [
        ("0", 0, "0:\n"),
        ("1", 1, "1:\n"),
        ("2", 2, "2: 2\n"),
        ("12", 12, "12: 2 2 3\n"),
        ("360", 360, "360: 2 2 2 3 3 5\n"),
        ("97", 97, "97: 97\n"),
        ("1001", 1001, "1001: 7 11 13\n"),
        ("007", 7, "7: 7\n"),
    ];
    for (text, value, gnu) in named {
        assert_eq!(line(value), gnu, "oracle against GNU for {text}");
        assert_factors(&[text], gnu);
    }
}

/// AC-1, several operands. Promise class: normative compatibility vector.
/// GNU prints one line per operand, in order.
#[test]
fn several_operands_print_one_line_each() {
    let gnu = "12: 2 2 3\n360: 2 2 2 3 3 5\n7: 7\n";
    assert_eq!(line(12) + &line(360) + &line(7), gnu);
    assert_factors(&["12", "360", "7"], gnu);
}

/// AC-2. Promise class: normative compatibility vector; the message is GNU
/// 9.7's, and the exit code is head's scheme, which here agrees with GNU. An
/// operand that is not decimal digits is named on stderr, the later operands
/// are still factored, and the exit is 1. A leading `+` or space is refused
/// here, where GNU reads `+12` and ` 12` as 12; a lone `-` is an operand, as
/// in GNU.
#[test]
fn invalid_operands_are_named_and_the_rest_factored() {
    let ran = run(&["12", "x", "7"], false);
    assert_eq!(ran.code, 1);
    assert_eq!(String::from_utf8_lossy(&ran.stdout), "12: 2 2 3\n7: 7\n");
    assert_eq!(String::from_utf8_lossy(&ran.stderr), invalid("x"));

    let refused = ["x", "1.5", "", "+12", " 12", "-"];
    let ran = run(&refused, false);
    assert_eq!(ran.code, 1);
    assert!(ran.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        refused.iter().map(|text| invalid(text)).collect::<String>()
    );
}

/// LANG-NATIVE-RECURSION-ANSWERS-DATA-WITH-A-FUNCTION, AC-2. Promise class: durable
/// invariant. MEASURED: both streams and the exit code of the native program, and of
/// `ken run` where that is quick enough. CLAIMED: the program that `ken native-build` makes
/// is the same tool. THE GAP: small operands. Numbers are unary, so a large one ends at the
/// limit of the profile.
#[test]
fn the_native_program_equals_the_interpreter() {
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = folder.path().join("artifact");
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&tool(), &artifact])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(built.status.success(), "native build: {built:?}");
    let native = |args: &[&str]| {
        let mut command = Command::new(artifact.join("ken-starter"));
        let ran = command.args(args).stdin(Stdio::null()).output().unwrap();
        (ran.status.code(), ran.stdout, ran.stderr)
    };
    // The interpreter does not end with the last of these for minutes.
    for n in [0, 1, 2, 12, 97, 360, 1001, 2048, 1009] {
        let expected = (Some(0), line(n).into_bytes(), Vec::new());
        assert_eq!(native(&[&n.to_string()]), expected, "{n}");
    }
    for args in [&["12", "x", "007"][..], &[]] {
        let ran = run(args, false);
        assert_eq!(
            native(args),
            (Some(ran.code), ran.stdout, ran.stderr),
            "{args:?}"
        );
    }
}

/// AC-2. Promise class: durable invariant. No operands, and any argument of
/// two or more octets that starts with a dash, wherever it appears, is a usage
/// error with exit 2 and no stdout. GNU reads standard input without operands,
/// prints exponents for `-h`, and exits 1 for an unknown option.
#[test]
fn options_and_no_operands_are_usage() {
    for args in [
        &[][..],
        &["-5"],
        &["-h", "360"],
        &["--help"],
        &["12", "--", "7"],
    ] {
        let ran = run(args, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, USAGE, "{args:?}");
    }
}

/// AC-2. Promise class: normative compatibility vector; head's scheme. A
/// failed stdout write exits 3.
#[test]
fn a_failed_write_exits_3() {
    let ran = run(&["12"], true);
    assert_eq!(ran.code, 3, "{:?}", String::from_utf8_lossy(&ran.stderr));
}

#[derive(Clone, Copy, Debug)]
enum Stream {
    Stdout,
    Stderr,
}

/// Spawns factor with `args`, reads `stream` up to its first newline, then
/// kills the child, whether or not it is still running. Returns the line.
/// Panics if no line arrives within `FIRST_LINE`.
fn first_line(args: &[&str], stream: Stream) -> String {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let other = File::create(dir.path().join("other")).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null());
    match stream {
        Stream::Stdout => command.stdout(Stdio::piped()).stderr(other),
        Stream::Stderr => command.stdout(other).stderr(Stdio::piped()),
    };
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn ken run");
    let pipe: Box<dyn Read + Send> = match stream {
        Stream::Stdout => Box::new(child.stdout.take().unwrap()),
        Stream::Stderr => Box::new(child.stderr.take().unwrap()),
    };
    let (send, receive) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        let mut line = Vec::new();
        let read = BufReader::new(pipe).read_until(b'\n', &mut line);
        let _ = send.send(read.map(|_| line));
    });
    let got = receive.recv_timeout(FIRST_LINE);
    eprintln!(
        "factor {args:?} first {stream:?} line: {:?} (bound {FIRST_LINE:?})",
        started.elapsed()
    );
    // `kill` fails only when the child has already exited, which is fine here;
    // reaping it must succeed either way.
    let _ = child.kill();
    child.wait().expect("reap ken run");
    reader.join().expect("reader thread");
    let other = std::fs::read(dir.path().join("other")).unwrap();
    match got {
        Ok(Ok(line)) => String::from_utf8_lossy(&line).into_owned(),
        Ok(Err(error)) => panic!("{args:?}: reading {stream:?}: {error}"),
        Err(_) => panic!(
            "{args:?}: no {stream:?} line within {FIRST_LINE:?}; other stream {:?}",
            String::from_utf8_lossy(&other)
        ),
    }
}

/// AC-1, output timing. Promise class: durable invariant, with the line a
/// normative compatibility vector (GNU's). Each operand's line is written
/// before the next operand is factored. MEASURED: the first stdout line of
/// `12 SLOW` arrives within `FIRST_LINE` and equals GNU's line for 12.
/// CLAIMED: the line for 12 does not wait for `SLOW` to be factored. Which
/// extensions keep it green: any change that keeps the order, including a
/// faster `factors`, since nothing is asserted about the child after the line.
/// Which turn it red: building the rest of the run before the write. THE GAP:
/// the bound is wall time, so the row tells the two apart only while `SLOW`
/// takes longer than `FIRST_LINE`; see `SLOW` for when to recut it. It does
/// not show the line is written by any one instant.
#[test]
fn a_line_is_written_before_the_next_operand_is_factored() {
    assert_eq!(line(12), "12: 2 2 3\n");
    let got = first_line(&["12", SLOW], Stream::Stdout);
    assert_eq!(got, "12: 2 2 3\n");
}

/// AC-1, output timing for a message. Promise class: durable invariant, with
/// the message a normative compatibility vector (GNU 9.7's). An invalid
/// operand's message is written before the next operand is factored.
/// MEASURED: the first stderr line of `x SLOW` arrives within `FIRST_LINE` and
/// is GNU's message for `x`. CLAIMED, the extensions, and THE GAP as for the
/// stdout row.
#[test]
fn a_message_is_written_before_the_next_operand_is_factored() {
    let got = first_line(&["x", SLOW], Stream::Stderr);
    assert_eq!(got, invalid("x"));
}
