//! `examples/printf/printf.ken.md` on a real host, through `ken run`.
//!
//! Every expected output, message and exit code is a constant recorded from
//! GNU `printf` 9.7 with `LC_ALL=C` on the same arguments, except where a
//! table says it pins one of the tool's stated divergences.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// A run took 19 to 37 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

/// The arguments, the output, the messages and the exit code.
type Row = (&'static [&'static [u8]], &'static [u8], &'static str, i32);

const REPEAT_ROWS: [Row; 4] = [
    (&[b"%s-%s\\n", b"a", b"b", b"c"], b"a-b\nc-\n", "", 0),
    (
        &[b"%s %2$s\\n", b"a", b"b", b"c", b"d"],
        b"a b\nc d\n",
        "",
        0,
    ),
    (&[b"%2$s\\n", b"a", b"b", b"c"], b"b\n\n", "", 0),
    (
        &[b"%1$s %2$s %s|", b"a", b"b", b"c", b"d", b"e"],
        b"a b a|c d c|e  e|",
        "",
        0,
    ),
];

const NUMBER_ROWS: [Row; 4] = [
    (
        &[b"%d %d\\n", b"x", b"3"],
        b"0 3\n",
        "printf: 'x': expected a numeric value\n",
        1,
    ),
    (
        &[b"%d\\n", b"12x"],
        b"12\n",
        "printf: '12x': value not completely converted\n",
        1,
    ),
    (
        &[b"%d\\n", b"'AB"],
        b"65\n",
        "printf: warning: B: character(s) following character constant have been ignored\n",
        0,
    ),
    (
        &[
            b"%d|%i|%u\\n",
            b"99999999999999999999",
            b"-99999999999999999999",
            b"'",
        ],
        b"9223372036854775807|-9223372036854775808|0\n",
        "printf: '99999999999999999999': Numerical result out of range\n\
         printf: '-99999999999999999999': Numerical result out of range\n\
         printf: '\\'': expected a numeric value\n",
        1,
    ),
];

const STOP_ROWS: [Row; 5] = [
    (
        &[b"a%d%y\\n", b"x"],
        b"a0",
        "printf: 'x': expected a numeric value\n\
         printf: %y: invalid conversion specification\n",
        1,
    ),
    (
        &[b"a\\xz"],
        b"a",
        "printf: missing hexadecimal number in escape\n",
        1,
    ),
    (
        &[b"\\ud800"],
        b"",
        "printf: invalid universal character name \\ud800\n",
        1,
    ),
    (
        &[b"%b|", b"a\\xz", b"q"],
        b"a",
        "printf: missing hexadecimal number in escape\n",
        1,
    ),
    (&[b"%s|\\c%y", b"a", b"b"], b"a|", "", 0),
];

const TEXT_ROWS: [Row; 4] = [
    (&[b"%b\\n", b"a\\tb\\cz", b"q"], b"a\tb", "", 0),
    (
        &[b"\\045s\\n", b"a"],
        b"%s\n",
        "printf: warning: ignoring excess arguments, starting with 'a'\n",
        0,
    ),
    (&[b"%q\\n", b"a:b", b"a b"], b"a:b\n'a b'\n", "", 0),
    (
        &[b"%s%b\\n", b"\xff\xfe", b"\x80\\t\xff"],
        b"\xff\xfe\x80\t\xff\n",
        "",
        0,
    ),
];

const FIELD_ROWS: [Row; 6] = [
    (
        &[b"%-*d|%*d|\\n", b"5", b"42", b"-5", b"42"],
        b"42   |42   |\n",
        "",
        0,
    ),
    (
        &[b"%*s|\\n", b"99999999999", b"a"],
        b"",
        "printf: invalid field width: '99999999999'\n",
        1,
    ),
    (&[b"%.99999999999s|\\n", b"a"], b"a|\n", "", 0),
    (
        &[b"%.*s|%.*d|\\n", b"-1", b"abc", b"3", b"7"],
        b"abc|007|\n",
        "",
        0,
    ),
    (
        &[b"%.*s|", b"2147483648", b"abc"],
        b"",
        "printf: invalid precision: '2147483648'\n",
        1,
    ),
    (
        &[
            b"%+05d|%#x|% d|%-4c|%4.2s|%05.3d|%#o|%X|%u\\n",
            b"7",
            b"255",
            b"5",
            b"xyz",
            b"abc",
            b"-9",
            b"8",
            b"0x2f",
            b"-1",
        ],
        b"+0007|0xff| 5|x   |  ab| -009|010|2F|18446744073709551615\n",
        "",
        0,
    ),
];

const MISSING: &str = "printf: missing operand\nTry 'printf --help' for more information.\n";

const FORMAT_ROWS: [Row; 6] = [
    (
        &[b"x", b"a", b"b"],
        b"x",
        "printf: warning: ignoring excess arguments, starting with 'a'\n",
        0,
    ),
    (&[b"%c|"], b"\0|", "", 0),
    (&[b"--", b"%s\\n", b"a"], b"a\n", "", 0),
    (&[b"-x"], b"-x", "", 0),
    (&[], b"", MISSING, 1),
    (&[b"--"], b"", MISSING, 1),
];

/// The tool's own output. GNU converts the number, writes 65,536 columns or
/// digits, writes `\u00E9`, and prints its help and its version.
const DIVERGENCE_ROWS: [Row; 6] = [
    (
        &[b"a%5.2f|", b"1"],
        b"a",
        "printf: %5.2f: floating-point conversions are not supported\n",
        1,
    ),
    (
        &[b"a%65536d", b"1"],
        b"a",
        "printf: invalid field width: '65536'\n",
        1,
    ),
    (
        &[b"a%.*d", b"65536", b"1"],
        b"a",
        "printf: invalid precision: '65536'\n",
        1,
    ),
    (&[b"\\u00e9"], b"\xc3\xa9", "", 0),
    (&[b"--help"], b"--help", "", 0),
    (&[b"--version"], b"--version", "", 0),
];

const WIDEST: usize = 65535;

/// One column more is refused.
const WIDEST_ROWS: [Row; 1] = [(&[b"%*d", b"65535", b"1"], &WIDEST_OUTPUT, "", 0)];

const WIDEST_OUTPUT: [u8; WIDEST] = {
    let mut output = [b' '; WIDEST];
    output[WIDEST - 1] = b'1';
    output
};

/// The arguments, and the messages and exit code on a full device.
const FULL_ROWS: [(&[&[u8]], &str, i32); 3] = [
    (&[b"a"], "printf: write error: No space left on device\n", 1),
    (
        &[b"%d", b"x"],
        "printf: 'x': expected a numeric value\n\
         printf: write error: No space left on device\n",
        1,
    ),
    (&[b""], "", 0),
];

fn source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/printf/printf.ken.md")
}

/// Runs the tool, with stdout going to `/dev/full` if `full`, and returns its
/// stdout, stderr and exit code.
fn run(args: &[&[u8]], full: bool) -> (Vec<u8>, String, Option<i32>) {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let (out, err) = (dir.path().join("out"), dir.path().join("err"));
    let stdout = if full {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(&out).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(source())
        .arg("--")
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

/// Runs `command` to its end, or panics after `limit`.
fn finish(mut command: Command, limit: Duration) -> Option<i32> {
    command
        .env_remove("RUST_MIN_STACK")
        .env_remove("POSIXLY_CORRECT")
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

fn assert_rows(rows: &[Row]) {
    for (args, expected, message, code) in rows {
        let shown: Vec<_> = args
            .iter()
            .map(|arg| arg.escape_ascii().to_string())
            .collect();
        let (written, messages, exit) = run(args, false);
        assert_eq!(
            written.escape_ascii().to_string(),
            expected.escape_ascii().to_string(),
            "stdout of {shown:?}; stderr {messages:?}"
        );
        assert_eq!(
            (messages.as_str(), exit),
            (*message, Some(*code)),
            "{shown:?}"
        );
    }
}

/// Promise class: normative compatibility vector. The third row is red if a
/// pass uses up one argument for each directive, and the last if a position
/// moves the next argument in order.
#[test]
fn the_format_repeats_after_the_last_argument_used() {
    assert_rows(&REPEAT_ROWS);
}

/// Promise class: normative compatibility vector. The first row is red if an
/// invalid number ends the run.
#[test]
fn an_invalid_number_is_reported_and_the_run_goes_on() {
    assert_rows(&NUMBER_ROWS);
}

/// Promise class: normative compatibility vector. The first row is red if
/// FORMAT is checked before anything is written. The last is red if `%y` is
/// refused although `\c` comes first.
#[test]
fn output_before_the_end_of_a_run_is_written() {
    assert_rows(&STOP_ROWS);
}

/// Promise class: normative compatibility vector. The second row is red if
/// escapes are decoded before FORMAT is cut into directives. The operands in
/// the last are not UTF-8.
#[test]
fn escapes_never_make_a_directive_and_octets_are_unchanged() {
    assert_rows(&TEXT_ROWS);
}

/// Promise class: normative compatibility vector. The third row is red if a
/// text's precision is refused, or becomes a unary number.
#[test]
fn widths_and_precisions_come_from_the_format_or_an_argument() {
    assert_rows(&FIELD_ROWS);
}

/// Promise class: normative compatibility vector.
#[test]
fn only_a_leading_double_dash_is_not_the_format() {
    assert_rows(&FORMAT_ROWS);
}

/// Promise class: normative compatibility vector; the tool's own output, its
/// stated divergences.
#[test]
fn stated_divergences_from_gnu() {
    assert_rows(&DIVERGENCE_ROWS);
}

/// Promise class: normative compatibility vector. The widest field the tool
/// makes, which GNU makes too.
#[test]
fn the_widest_field_is_written() {
    assert_rows(&WIDEST_ROWS);
}

/// Promise class: normative compatibility vector. With nothing to write, a
/// full device is no error.
#[test]
fn a_failed_write_is_reported() {
    for (args, message, code) in FULL_ROWS {
        let (_, messages, exit) = run(args, true);
        assert_eq!((messages.as_str(), exit), (message, Some(code)));
    }
}
