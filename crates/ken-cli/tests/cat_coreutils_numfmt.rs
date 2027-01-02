//! APP-COREUTILS-NUMFMT: `examples/numfmt/numfmt.ken.md` on a real host,
//! through `ken run`.
//!
//! The expected text is what GNU coreutils 9.7 `numfmt` printed with
//! `LC_ALL=C` for the same arguments and input, recorded as constants. Where
//! the tool diverges, the row says what GNU printed.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// A run took about 15 s locally, nearly all of it checking the import closure,
// and about 50 s for the 21 E-unit numbers. The test binary runs its tests on
// parallel threads, which slows each run; this is about five times the
// longest and absorbs that and a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

const NUMBERS: [&str; 11] = [
    "0",
    "999",
    "1000",
    "1023",
    "1024",
    "1100",
    "1101",
    "9950",
    "1047552",
    "1047553",
    "18446744073709551615",
];

// What GNU printed for NUMBERS under each scale.
const GNU_SI: &str = "0\n999\n1.0k\n1.1k\n1.1k\n1.1k\n1.2k\n10k\n1.1M\n1.1M\n19E\n";
const GNU_IEC: &str = "0\n999\n1000\n1023\n1.0K\n1.1K\n1.1K\n9.8K\n1023K\n1.0M\n16E\n";
const GNU_IEC_I: &str = "0\n999\n1000\n1023\n1.0Ki\n1.1Ki\n1.1Ki\n9.8Ki\n1023Ki\n1.0Mi\n16Ei\n";

// The numbers below 2^64 that GNU rounds down in `long double`: the number,
// GNU's `--to=iec` result, and the exact ceiling. `iec-i` differs from GNU on
// the same numbers, by the same tenth.
const GNU_ROUNDS_DOWN: [(&str, &str, &str); 21] = [
    ("3804640965202595021", "3.3E", "3.4E"),
    ("4381101717506018509", "3.8E", "3.9E"),
    ("4957562469809441997", "4.3E", "4.4E"),
    ("5534023222112865485", "4.8E", "4.9E"),
    ("6110483974416288973", "5.3E", "5.4E"),
    ("6686944726719712461", "5.8E", "5.9E"),
    ("7263405479023135949", "6.3E", "6.4E"),
    ("7609281930405190042", "6.6E", "6.7E"),
    ("7839866231326559437", "6.8E", "6.9E"),
    ("8185742682708613530", "7.1E", "7.2E"),
    ("8416326983629982925", "7.3E", "7.4E"),
    ("8762203435012037018", "7.6E", "7.7E"),
    ("8992787735933406413", "7.8E", "7.9E"),
    ("9338664187315460506", "8.1E", "8.2E"),
    ("9569248488236829901", "8.3E", "8.4E"),
    ("9915124939618883994", "8.6E", "8.7E"),
    ("10145709240540253389", "8.8E", "8.9E"),
    ("10491585691922307482", "9.1E", "9.2E"),
    ("10722169992843676877", "9.3E", "9.4E"),
    ("11068046444225730970", "9.6E", "9.7E"),
    ("11298630745147100365", "9.8E", "9.9E"),
];

const NO_SCALE: &str = "numfmt: only scaling is supported, with --to=si, --to=iec or --to=iec-i\n";
const HELP: &str = "\
usage: numfmt --to=SCALE [NUMBER]...
Print each NUMBER scaled, or each line of standard input if there is none.

      --to=SCALE  scale to si (1000 is 1.0k), iec (1024 is 1.0K)
                  or iec-i (1024 is 1.0Ki)
      --help      print this text
      --version   print the tool's name
";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/numfmt/numfmt.ken.md")
}

struct Ran {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs numfmt with `args`, standard input opened on `stdin` and stdout sent
/// to `stdout`.
fn run_on(args: &[&str], stdin: &Path, stdout: &Path) -> Ran {
    run_in(args, stdin, stdout, false)
}

/// The same, with `POSIXLY_CORRECT` set to nothing if `posix`, or else not set.
fn run_in(args: &[&str], stdin: &Path, stdout: &Path, posix: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let stderr = dir.path().join("stderr");
    let started = Instant::now();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.env_remove("POSIXLY_CORRECT");
    if posix {
        command.env("POSIXLY_CORRECT", "");
    }
    let mut child = command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(File::open(stdin).unwrap())
        .stdout(File::options().write(true).open(stdout).unwrap())
        .stderr(File::create(&stderr).unwrap())
        .spawn()
        .expect("spawn ken run");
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
        "numfmt {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("numfmt exited with a code"),
        stdout: String::new(),
        stderr: std::fs::read_to_string(&stderr).unwrap(),
    }
}

/// Runs numfmt with `args` and a file holding `input` as standard input.
fn run(args: &[&str], input: &str) -> Ran {
    run_with(args, input, false)
}

fn run_with(args: &[&str], input: &str, posix: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let stdin = dir.path().join("stdin");
    let stdout = dir.path().join("stdout");
    std::fs::write(&stdin, input).unwrap();
    File::create(&stdout).unwrap();
    let mut ran = run_in(args, &stdin, &stdout, posix);
    ran.stdout = std::fs::read_to_string(&stdout).unwrap();
    ran
}

fn assert_ran(args: &[&str], input: &str, code: i32, stdout: &str, stderr: &str) {
    let ran = run(args, input);
    let shown: String = input.chars().take(60).collect();
    assert_eq!(ran.stdout, stdout, "stdout of {args:?} on {shown:?}");
    assert_eq!(ran.stderr, stderr, "stderr of {args:?} on {shown:?}");
    assert_eq!(ran.code, code, "exit code of {args:?} on {shown:?}");
}

fn assert_refused(args: &[&str], input: &str, stdout: &str, quoted: &str) {
    let message = format!("numfmt: invalid number: {quoted}\n");
    assert_ran(args, input, 2, stdout, &message);
}

fn assert_measured_rows(scale: &str, gnu: &str) {
    let mut args = vec![scale];
    args.extend(NUMBERS);
    assert_ran(&args, "", 0, gnu, "");
    let input: String = NUMBERS.iter().map(|n| format!("{n}\n")).collect();
    assert_ran(&[scale], &input, 0, gnu, "");
}

/// AC-1. Promise class: normative compatibility vector; the text is GNU's.
/// MEASURED: stdout, stderr and exit code for the frame's eleven numbers,
/// from operands and from standard input. CLAIMED: the `si` output is GNU's.
/// THE GAP: eleven numbers; between them the package's laws carry the claim.
#[test]
fn si_rows_match_gnu() {
    assert_measured_rows("--to=si", GNU_SI);
}

/// AC-1, as `si_rows_match_gnu`, for `iec`.
#[test]
fn iec_rows_match_gnu() {
    assert_measured_rows("--to=iec", GNU_IEC);
}

/// AC-1, as `si_rows_match_gnu`, for `iec-i`.
#[test]
fn iec_i_rows_match_gnu() {
    assert_measured_rows("--to=iec-i", GNU_IEC_I);
}

/// AC-1, the line rows. Promise class: normative compatibility vector; GNU
/// printed each stdout, including the missing last LF. The leading zeros of
/// the long input put `1047553` across the tool's 4096-octet read boundary,
/// so that line is only right if its start survives the read. MEASURED:
/// output for a terminated, an unterminated, an empty and a two-read input.
/// THE GAP: reads that return less than was asked for are not provoked.
#[test]
fn standard_input_is_scaled_line_by_line() {
    let iec = &["--to=iec"][..];
    assert_ran(iec, "1000\n2048\n", 0, "1000\n2.0K\n", "");
    assert_ran(iec, "1000\n2048", 0, "1000\n2.0K", "");
    assert_ran(iec, "", 0, "", "");
    let across = format!("2048\n{}1047553\n1000\n", "0".repeat(4096 - 5 - 3));
    assert_ran(iec, &across, 0, "2.0K\n1.0M\n1000\n", "");
}

/// AC-2. Promise class: normative compatibility vector; GNU printed the same
/// stdout and message for each and exited 2. The results before the refused
/// number are printed and the ones after it are not.
#[test]
fn an_invalid_operand_stops_the_run() {
    assert_refused(&["--to=si", "1000", "abc", "2000"], "", "1.0k\n", "'abc'");
    assert_refused(&["--to=si", ""], "", "", "''");
    assert_refused(&["--to=si", "+1000"], "", "", "'+1000'");
    assert_refused(&["--to=si", "a'\\b"], "", "", r"'a\'\\b'");
}

/// AC-2, as `an_invalid_operand_stops_the_run`, on standard input: an invalid
/// line, an empty line and an invalid unterminated last line.
#[test]
fn an_invalid_line_stops_the_run() {
    let si = &["--to=si"][..];
    assert_refused(si, "1000\nabc\n2000\n", "1.0k\n", "'abc'");
    assert_refused(si, "1000\n\n2000\n", "1.0k\n", "''");
    assert_refused(si, "1000\nabc", "1.0k\n", "'abc'");
}

/// AC-2, the 2^64 bound. Promise class: normative compatibility vector for
/// the tool's own domain, which ends at 2^64 - 1; GNU prints `19E` for both.
#[test]
fn numbers_end_below_two_to_the_64() {
    assert_refused(
        &["--to=si", "18446744073709551615", "18446744073709551616"],
        "",
        "19E\n",
        "'18446744073709551616'",
    );
    // Twenty-one digits, past the count that is read at all.
    assert_refused(
        &["--to=si", "100000000000000000000"],
        "",
        "",
        "'100000000000000000000'",
    );
}

/// AC-2, the divergences in spelling. Promise class: normative compatibility
/// vector for the tool's refusals. GNU printed `-1.0k`, `2` and ` 1.0k`.
#[test]
fn signs_fractions_and_blanks_are_refused() {
    assert_refused(&["--to=si", "--", "-1000"], "", "", "'-1000'");
    assert_refused(&["--to=si", "1.5"], "", "", "'1.5'");
    assert_refused(&["--to=si", " 1000"], "", "", "' 1000'");
}

/// AC-2, as `signs_fractions_and_blanks_are_refused`. GNU exits 2 with
/// another message for the first three and prints `2.0K abc` for the last.
#[test]
fn suffixes_and_fields_are_refused() {
    assert_refused(&["--to=iec", "10x"], "", "", "'10x'");
    assert_refused(&["--to=iec", "0x10"], "", "", "'0x10'");
    assert_refused(&["--to=iec", "1K"], "", "", "'1K'");
    assert_refused(&["--to=iec", "2048 abc"], "", "", "'2048 abc'");
}

fn assert_exact_ceiling(scale: &str, suffix: &str) {
    let mut args = vec![scale];
    let mut expected = String::new();
    for (number, gnu, exact) in GNU_ROUNDS_DOWN {
        assert_ne!(gnu, exact, "{number} is a divergence");
        args.push(number);
        expected.push_str(&format!("{exact}{suffix}\n"));
    }
    assert_ran(&args, "", 0, &expected, "");
}

/// AC-2, the E-unit rows. Promise class: normative compatibility vector for
/// the contract of spec §89, the exact ceiling. GNU prints one tenth less for
/// each, a divergence that is not reproduced.
#[test]
fn iec_rounds_up_where_gnu_rounds_down() {
    assert_exact_ceiling("--to=iec", "");
}

/// AC-2, as `iec_rounds_up_where_gnu_rounds_down`, for `iec-i`.
#[test]
fn iec_i_rounds_up_where_gnu_rounds_down() {
    assert_exact_ceiling("--to=iec-i", "i");
}

/// AC-2, the options. Promise class: normative compatibility vector; the output, the messages
/// and the exit codes are GNU's. MEASURED: shortened, separate and repeated options, and what
/// is wrong with one. CLAIMED: options are read as GNU reads them. THE GAP: the options that
/// the tool refuses, which are in the next test.
#[test]
fn options_match_gnu() {
    let words = "Valid arguments are:\n  - 'none'\n  - 'si'\n  - 'iec'\n  - 'iec-i'";
    let wrong = |args: &[&str], problem: &str| {
        let message = format!("numfmt: {problem}\nTry 'numfmt --help' for more information.\n");
        assert_ran(args, "", 1, "", &message);
    };
    for (word, fault) in [("bogus", "invalid"), ("ie", "ambiguous"), ("", "ambiguous")] {
        let problem = format!("{fault} argument '{word}' for '--to'\n{words}");
        wrong(&[&format!("--to={word}"), "1000", "--nope"], &problem);
    }
    wrong(
        &["--t=si", "1"],
        "option '--t=si' is ambiguous; possibilities: '--to' '--to-unit'",
    );
    wrong(
        &["--=x"],
        "option '--=x' is ambiguous; possibilities: '--from' '--from-unit' '--to' '--to-unit' \
         '--round' '--padding' '--suffix' '--grouping' '--delimiter' '--field' '--debug' \
         '---debug' '--header' '--format' '--invalid' '--zero-terminated' '--help' '--version'",
    );
    wrong(&["--to"], "option '--to' requires an argument");
    wrong(&["--help=1"], "option '--help' doesn't allow an argument");
    wrong(&["--to=si", "1000", "--foo"], "unrecognized option '--foo'");
    wrong(&["--to=si", "-5"], "invalid option -- '5'");
    assert_ran(&["--to", "si", "1000"], "", 0, "1.0k\n", "");
    assert_ran(&["1024", "--to=none", "--to=iec"], "", 0, "1.0K\n", "");
    // The last `--to` wins, wherever it stands, and `-` is an operand.
    let spread = ["2048", "--to=iec", "1000", "--to=s", "--", "-"];
    assert_refused(&spread, "", "2.1k\n1.0k\n", "'-'");
    // With `POSIXLY_CORRECT` the first operand ends the options.
    let ran = run_with(&["--to=si", "1000", "--nope"], "", true);
    assert_eq!(ran.stderr, "numfmt: invalid number: '--nope'\n");
    assert_eq!((ran.code, ran.stdout.as_str()), (2, "1.0k\n"));
}

/// AC-2, the options. Promise class: normative compatibility vector for the tool's own
/// answers. GNU prints the number in the first two runs, does what each option asks for, and
/// has texts of its own.
#[test]
fn other_options_are_refused() {
    assert_ran(&["1000"], "", 1, "", NO_SCALE);
    assert_ran(&["--to=si", "--to=none", "1000"], "", 1, "", NO_SCALE);
    for (given, option) in [
        ("--from=si", "--from"),
        ("--gr", "--grouping"),
        ("--header", "--header"),
        ("-d,", "-d"),
        ("-z", "-z"),
    ] {
        let refused = format!("numfmt: unsupported option '{option}'\n");
        assert_ran(&["--to=si", given, "1000"], "", 1, "", &refused);
    }
    assert_ran(&["--hel", "--nope"], "", 0, HELP, "");
    assert_ran(&["--version"], "", 0, "numfmt (Ken examples)\n", "");
}

/// AC-2, host failures. Promise class: normative compatibility vector. The
/// read error and the write error are GNU's texts and codes.
#[test]
fn failed_reads_and_writes_are_reported() {
    let null = Path::new("/dev/null");
    let read = run_on(&["--to=si"], Path::new("/tmp"), null);
    assert_eq!(read.stderr, "numfmt: error reading input: Is a directory\n");
    assert_eq!(read.code, 1);
    let write = run_on(&["--to=si", "1000"], null, Path::new("/dev/full"));
    assert_eq!(
        write.stderr,
        "numfmt: write error: No space left on device\n"
    );
    assert_eq!(write.code, 1);
}
