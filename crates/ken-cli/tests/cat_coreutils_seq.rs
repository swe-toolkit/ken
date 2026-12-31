//! APP-COREUTILS-SEQ: the literate `examples/seq/seq.ken.md` on a real
//! host, through `ken run`.
//!
//! The stdout constants are recorded from GNU coreutils 9.7 `seq` with
//! `LC_ALL=C` on the same argv, not computed from the tool, with two
//! exceptions. `the_separator_continues_across_writes` builds bytes equal to
//! GNU's in Rust. The negative row of `values_past_2_to_the_64_stay_exact`
//! is the tool's own, since GNU rounds there, as its comment says. The zero
//! increment rows compare the first stderr line GNU prints. The usage rows
//! are the tool's own: GNU accepts floating point and exits 1 for an invalid
//! invocation, while the tool takes integers only and exits 2 with its usage
//! line, a divergence `seq.ken.md` states. The exit codes follow the tac
//! scheme.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// One run took about 6 s locally, checking included. Twenty times that
// absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

const USAGE: &[u8] = b"usage: seq [-s SEP] [-w] [FIRST [INCREMENT]] LAST\n";

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/seq/seq.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs the tool with `args` in a fresh empty directory. `full_stdout` sends
/// stdout to `/dev/full`, so every write to it fails.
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
        .arg(source())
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
    eprintln!("seq {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("the tool exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

/// Runs one row and asserts exit 0, exactly `expected` on stdout, and
/// nothing on stderr.
fn prints(args: &[&str], expected: &[u8]) {
    let ran = run(args, false);
    assert_eq!(
        ran.code,
        0,
        "seq {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        ran.stdout,
        expected,
        "seq {args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert!(ran.stderr.is_empty(), "seq {args:?}");
}

#[test]
fn equal_width_counts_the_minus_sign() {
    prints(&["-w", "-3", "3"], b"-3\n-2\n-1\n00\n01\n02\n03\n");
    prints(&["-w", "10", "-3", "-2"], b"10\n07\n04\n01\n-2\n");
}

#[test]
fn a_negative_descending_sequence_pads_after_the_sign() {
    prints(&["-w", "-1", "-3", "-12"], b"-01\n-04\n-07\n-10\n");
}

/// The width is that of the wider of the FIRST and LAST operands as
/// written: LAST counts though it is never printed, leading zeros count, a
/// plus sign does not, and INCREMENT does not.
#[test]
fn equal_width_comes_from_the_operand_text() {
    prints(&["-w", "1", "4", "10"], b"01\n05\n09\n");
    prints(&["-w", "001", "3"], b"001\n002\n003\n");
    prints(&["-w", "+3", "9"], b"3\n4\n5\n6\n7\n8\n9\n");
    prints(&["-w", "1", "0010", "30"], b"01\n11\n21\n");
    prints(&["-w", "007", "9"], b"007\n008\n009\n");
    prints(&["-w", "-05", "0"], b"-05\n-04\n-03\n-02\n-01\n000\n");
    prints(&["-w", "1", "100", "5"], b"1\n");
}

#[test]
fn the_separator_goes_between_values_not_after_the_last() {
    prints(&["-s,", "3"], b"1,2,3\n");
    prints(&["-s", "ab", "-w", "2"], b"1ab2\n");
}

/// The tool writes up to 100 values at a time, so 205 values take three
/// writes. The expected bytes are built here and equal GNU `seq -s, 205`:
/// a comma between every two values, the two pairs that straddle a write
/// included, and one LF at the end.
#[test]
fn the_separator_continues_across_writes() {
    let values: Vec<String> = (1..=205).map(|value| value.to_string()).collect();
    prints(
        &["-s,", "205"],
        format!("{}\n", values.join(",")).as_bytes(),
    );
}

#[test]
fn a_negative_increment_counts_down() {
    prints(&["5", "-2", "0"], b"5\n3\n1\n");
    prints(&["-1", "-2", "-5"], b"-1\n-3\n-5\n");
}

#[test]
fn a_sequence_that_starts_past_last_prints_nothing() {
    prints(&["1", "0"], b"");
}

/// The first row is GNU's. The second is the tool's own: GNU computes a
/// negative sequence in `long double` and starts it at
/// `-18446744073709551616`, a divergence `seq.ken.md` states.
#[test]
fn values_past_2_to_the_64_stay_exact() {
    prints(
        &["18446744073709551615", "18446744073709551617"],
        b"18446744073709551615\n18446744073709551616\n18446744073709551617\n",
    );
    prints(
        &["-18446744073709551617", "-18446744073709551615"],
        b"-18446744073709551617\n-18446744073709551616\n-18446744073709551615\n",
    );
}

#[test]
fn option_spellings_match_gnu() {
    prints(&["3"], b"1\n2\n3\n");
    prints(&["-ws,", "3"], b"1,2,3\n");
    prints(&["-sw", "3"], b"1w2w3\n");
    prints(&["-s", "-1", "3"], b"1-12-13\n");
    prints(&["-w", "--", "-2", "0"], b"-2\n-1\n00\n");
    prints(&["--", "3"], b"1\n2\n3\n");
}

/// GNU's first stderr line, with the operand quoted as given.
#[test]
fn a_zero_increment_exits_1_and_names_the_operand() {
    for (args, stderr) in [
        (
            ["1", "0", "5"],
            &b"seq: invalid Zero increment value: '0'\n"[..],
        ),
        (
            ["1", "00", "5"],
            b"seq: invalid Zero increment value: '00'\n",
        ),
        (
            ["1", "-0", "5"],
            b"seq: invalid Zero increment value: '-0'\n",
        ),
    ] {
        let ran = run(&args, false);
        assert_eq!(ran.code, 1, "seq {args:?}");
        assert!(ran.stdout.is_empty(), "seq {args:?}");
        assert_eq!(
            ran.stderr,
            stderr,
            "seq {args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// Integers only: a fractional, exponent or hexadecimal operand is invalid,
/// as are a bad option, a missing SEP, a missing LAST, a fourth operand and
/// an option after the first operand.
#[test]
fn invalid_invocations_exit_2_with_usage() {
    let rows: [&[&str]; 10] = [
        &["1.5"],
        &["1e2"],
        &["0x10"],
        &["1", "1", "+-3"],
        &["-x", "3"],
        &["--equal-width", "3"],
        &["-s"],
        &[],
        &["1", "2", "3", "4"],
        &["1", "-w", "3"],
    ];
    for args in rows {
        let ran = run(args, false);
        assert_eq!(ran.code, 2, "seq {args:?}");
        assert!(ran.stdout.is_empty(), "seq {args:?}");
        assert_eq!(
            ran.stderr,
            USAGE,
            "seq {args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// Promise class: normative compatibility vector; GNU's message and exit code.
#[test]
fn a_failed_write_matches_gnu() {
    let ran = run(&["3"], true);
    assert_eq!(ran.code, 1);
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "seq: write error: No space left on device\n"
    );
}
