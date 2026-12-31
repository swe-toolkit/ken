//! APP-COREUTILS-EXPAND: the literate `examples/expand/expand.ken.md` on a
//! real host, through `ken run`.
//!
//! Every expected output is a constant. Each was compared with GNU
//! coreutils 9.7 `LC_ALL=C expand` on the same file and arguments when the
//! row was written, except where a row says it pins one of the divergences
//! the tool's README states. None is computed from the Ken package the tool
//! calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run took about 10 s locally, checking included. The watchdog is many
// times that, to absorb a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The tool's buffer capacity, `chunk_capacity` in expand.ken.md.
const CHUNK: usize = 4096;

const USAGE: &[u8] = b"usage: expand [-i] [-t N] FILE\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/expand/expand.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs the tool in a fresh directory holding `files`, with `args` as its
/// arguments. `prepare` may change the directory before the run.
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_in(
    files: &[(&str, &[u8])],
    prepare: impl FnOnce(&Path),
    args: &[&str],
    full_stdout: bool,
) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    prepare(dir.path());
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.path().join("stdout")).unwrap()
    };
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env("LC_ALL", "C")
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap())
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
        "expand {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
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

/// Runs the tool on one file named `input` and asserts exit 0, `expected`
/// on stdout and nothing on stderr.
fn expands(input: &[u8], options: &[&str], expected: &[u8]) {
    let mut args = options.to_vec();
    args.push("input");
    let ran = run_in(&[("input", input)], |_| {}, &args, false);
    assert_eq!(
        ran.code,
        0,
        "{options:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(expected),
        "{options:?} on {:?}",
        String::from_utf8_lossy(input)
    );
    assert!(ran.stdout == expected, "{options:?}: stdout bytes differ");
    assert!(ran.stderr.is_empty(), "{options:?}");
}

/// AC-1. Promise class: normative compatibility vector; each expected output
/// is `LC_ALL=C expand` of the same file with the same options. The frame's
/// GNU rows: the default spacing of 8; a tab at a stop emits a full N; `-i`
/// converts only the leading blanks' tabs, and a tab after the first
/// nonblank is copied; BS steps the column back one and CR advances it by
/// one; an unterminated last line gets no LF. Then: BS at column 0 stays at
/// 0, BS ends the leading blanks under `-i`, options may follow FILE, `-tN`
/// is attached, leading zeros are allowed and `-i` may repeat.
#[test]
fn the_frame_rows_match_gnu() {
    let rows: [(&[u8], &[&str], &[u8]); 15] = [
        (b"a\tb\n", &[], b"a       b\n"),
        (b"a\tb\n", &["-t", "4"], b"a   b\n"),
        (b"abcd\te\n", &["-t", "4"], b"abcd    e\n"),
        (b"\tx\ty\n", &["-i", "-t", "4"], b"    x\ty\n"),
        (b" \t x\n", &["-i", "-t", "4"], b"     x\n"),
        (b"ab\x08c\td\n", &["-t", "4"], b"ab\x08c  d\n"),
        (b"abc\r\tz\n", &["-t", "4"], b"abc\r    z\n"),
        (b"a\tb", &["-t", "3"], b"a  b"),
        (b"\x08\tx\n", &["-t", "4"], b"\x08    x\n"),
        (b"\t\x08\tx\n", &["-i", "-t", "4"], b"    \x08\tx\n"),
        (b"\t \tx\tq\n", &["-i"], b"                x\tq\n"),
        (b"a\tb\n", &["-t4"], b"a   b\n"),
        (b"a\tb\n", &["-t", "04"], b"a   b\n"),
        (b"\tx\ty\n", &["-t", "4", "-i", "-i"], b"    x\ty\n"),
        (b"a\tb\tc\n", &["-t", "5"], b"a    b    c\n"),
    ];
    for (input, options, expected) in rows {
        expands(input, options, expected);
    }
    let ran = run_in(
        &[("input", b"\tx\ty\n")],
        |_| {},
        &["input", "-t", "4", "-i"],
        false,
    );
    assert_eq!(ran.code, 0);
    assert_eq!(ran.stdout, b"    x\ty\n", "options after FILE");
}

/// AC-1. Promise class: durable invariant. An empty file prints nothing,
/// with and without `-i`, and exits 0.
#[test]
fn an_empty_file_prints_nothing() {
    expands(b"", &[], b"");
    expands(b"", &["-i", "-t", "4"], b"");
}

/// AC-1 and AC-3. Promise class: normative compatibility vector; both
/// expected outputs are `LC_ALL=C expand` of the fixture. The file is `ab`
/// LF, then 4093 `x`, so the first read ends with the second line at
/// column 4093, and the second read begins with an HT and then `y` LF.
/// MEASURED: stdout bytes against the constants. CLAIMED: the column and
/// the leading-blank flag carried from one read to the next make the read
/// boundary invisible. THE GAP: the run relies on the host transferring the
/// 4096-octet request in full, which a regular file does. A client that
/// reset the state at each read starts the HT at column 0: without `-i` it
/// emits 8 spaces instead of 3, and with `-i` the reset flag says the line
/// is all blanks so far, and it converts the HT that GNU copies. 4093 is
/// not a multiple of 8, so the reset is visible at the default spacing.
#[test]
fn a_tab_after_the_read_boundary_uses_the_carried_state() {
    let mut input = b"ab\n".to_vec();
    input.extend(std::iter::repeat_n(b'x', 4093));
    assert_eq!(input.len(), CHUNK);
    input.extend_from_slice(b"\ty\n");

    let mut expected = b"ab\n".to_vec();
    expected.extend(std::iter::repeat_n(b'x', 4093));
    expected.extend_from_slice(b"   y\n");
    expands(&input, &[], &expected);
    expands(&input, &["-i"], &input);
}

/// AC-1. Promise class: normative compatibility vector; the expected output
/// is `LC_ALL=C expand -t 4` of the 256 octet values in order. Octets 0 to 7
/// advance the column to 8, BS (8) steps it back to 7, and HT (9) emits one
/// space to the stop at 8. LF (10) resets the column, and no later octet is
/// an HT, so every other octet, CR and those above 127 included, is copied.
#[test]
fn all_256_octets_at_spacing_four() {
    let input: Vec<u8> = (0..=255).collect();
    let mut expected: Vec<u8> = (0..=8).collect();
    expected.push(b' ');
    expected.extend(10..=255);
    expands(&input, &["-t", "4"], &expected);
}

/// AC-2. Promise class: normative compatibility vector; the exit code and
/// usage line are head's scheme, and the divergences are the README's. A
/// tab list, a second `-t`, a zero, empty, signed or non-numeric size, a
/// size of 2^63 or more (GNU's "tab stop is too large", leading zeros
/// included), a missing size, GNU's `-N` size, an unknown or combined or long
/// option, a lone `-`, `--`, no FILE and two FILEs each exit 2 with the
/// usage line and print nothing on stdout.
#[test]
fn an_invalid_invocation_exits_2_with_the_usage_line() {
    let files: &[(&str, &[u8])] = &[("f", b"a\tb\n")];
    for args in [
        &[][..],
        &["-i"],
        &["-t", "4"],
        &["f", "f"],
        &["-t", "2,5", "f"],
        &["-t", "4", "-t", "4", "f"],
        &["-t", "0", "f"],
        &["-t", "000", "f"],
        &["-t", "", "f"],
        &["-t", "+4", "f"],
        &["-t", "x", "f"],
        &["-t", "4x", "f"],
        &["-t", "9223372036854775808", "f"],
        &["-t", "99999999999999999999", "f"],
        &["-t", "009223372036854775808", "f"],
        &["f", "-t"],
        &["-4", "f"],
        &["-q", "f"],
        &["-it4", "f"],
        &["-ii", "f"],
        &["--initial", "f"],
        &["--tabs=4", "f"],
        &["-"],
        &["--", "f"],
    ] {
        let ran = run_in(files, |_| {}, args, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            String::from_utf8_lossy(USAGE),
            "{args:?}"
        );
    }
}

/// AC-1 and AC-2. Promise class: normative compatibility vector; each
/// message is `LC_ALL=C expand`'s for the same name, with its exit code 1. A
/// name that needs quoting is quoted as GNU quotes it.
#[test]
fn an_unreadable_file_is_named_and_exits_1() {
    let make_dir = |dir: &Path| std::fs::create_dir(dir.join("d")).unwrap();
    for (name, message) in [
        (
            "missing",
            &b"expand: missing: No such file or directory\n"[..],
        ),
        ("a b", b"expand: 'a b': No such file or directory\n"),
        ("it's", b"expand: \"it's\": No such file or directory\n"),
        ("d", b"expand: d: Is a directory\n"),
    ] {
        let ran = run_in(&[], make_dir, &["-t", "4", name], false);
        assert_eq!(ran.code, 1, "{name:?}");
        assert!(ran.stdout.is_empty(), "{name:?}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            String::from_utf8_lossy(message),
            "{name:?}"
        );
    }
}

/// APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE AC-1. Promise class:
/// normative compatibility vector; each message is `LC_ALL=C expand`'s for
/// the same missing name, with its exit code 1. A lone `{` or `}` is quoted
/// and `{}` is not; `#` needs quotes only at the start; `x'(` has a single
/// quote and an octet that double quotes do not admit, so it goes in single
/// quotes.
#[test]
fn a_missing_name_is_quoted_as_gnu_quotes_it() {
    for (name, shown) in [
        ("abc", "abc"),
        ("a#", "a#"),
        ("a:b", "'a:b'"),
        ("it's", "\"it's\""),
        ("{", "'{'"),
        ("}", "'}'"),
        ("{}", "{}"),
        ("x'(", r"'x'\''('"),
    ] {
        let ran = run_in(&[], |_| {}, &[name], false);
        assert_eq!(ran.code, 1, "{name:?}");
        assert!(ran.stdout.is_empty(), "{name:?}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            format!("expand: {shown}: No such file or directory\n"),
            "{name:?}"
        );
    }
}

/// Promise class: normative compatibility vector; GNU's message and exit code.
#[test]
fn a_failed_write_matches_gnu() {
    let ran = run_in(&[("f", b"a\tb\n")], |_| {}, &["f"], true);
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "expand: write error: No space left on device\n"
    );
    assert_eq!(ran.code, 1);
}
