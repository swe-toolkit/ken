//! APP-COREUTILS-TAIL-CUT: `examples/cut/cut.ken` on a real host, through
//! `ken run`.
//!
//! The expected outputs were recorded from `LC_ALL=C cut` (GNU coreutils
//! 9.7) on the same fixtures, not computed from the Ken package the tool folds.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The slowest run of this tool on these fixtures took about 11 s locally,
// checking included, with the rows of this file running in parallel.
const RUN: Duration = Duration::from_secs(120);

// The short-read cap for the second run of the selection row.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cut/cut.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs cut in a fresh directory holding `files`, with `args` as its
/// arguments. `prepare` may change the directory before the run.
/// `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_in(
    files: &[(&str, &[u8])],
    prepare: impl FnOnce(&Path),
    args: &[&str],
    read_cap: Option<usize>,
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
    if let Some(cap) = read_cap {
        command.env("LD_PRELOAD", short_pread_preload(dir.path(), cap));
    }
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
    eprintln!("cut: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("cut exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_in(files, |_| {}, args, None, false)
}

// A test-side cap on positioned reads: every `pread`/`pread64` transfers at
// most `cap` octets, so the host returns short chunks without any runtime
// change.
fn short_pread_preload(dir: &Path, cap: usize) -> PathBuf {
    let source = dir.join("short_pread.c");
    let library = dir.join("libshort_pread.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <stddef.h>
#include <sys/types.h>
#include <unistd.h>

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread");
  return next(fd, buf, count > CAP ? CAP : count, offset);
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  return next(fd, buf, count > CAP ? CAP : count, offset);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .arg(format!("-DCAP={cap}"))
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the short-pread preload");
    assert!(status.success(), "short-pread preload compilation failed");
    library
}

/// The AC-2 fixture: an empty first and third field, a line with no
/// delimiter, an empty line, a byte above 0x7f, a line ending in an empty
/// field, and an unterminated last line.
const COMMA_INPUT: &[u8] = b"a,b,c,d\n,x,,y\nnodelim\n\nh\xc3\xa9,,\nlast,one,two";

/// `LC_ALL=C cut -d , -f 1,3-` of `COMMA_INPUT`.
const COMMA_1_3_ON: &[u8] = b"a,c,d\n,,y\nnodelim\n\nh\xc3\xa9,\nlast,two\n";

/// AC-2. Promise class: normative compatibility vector; the bytes are GNU
/// cut's on the same input. MEASURED: stdout of `-d , -f 1,3-` against the
/// recorded output, at natural read boundaries and at 61-octet ones.
/// CLAIMED: the client selects field number N at index N - 1, keeps empty
/// fields, prints a line with no delimiter unchanged and ends every line
/// with one LF. THE GAP: field selection itself is the package's `fields`;
/// this row observes it only through the client, so a fault in either reddens
/// it.
#[test]
fn comma_list_with_an_open_range_matches_cut() {
    // Discriminators: dropping empty fields would print "y" for the second
    // line, and keeping every field would print it whole.
    assert!(!COMMA_1_3_ON.starts_with(b"a,c,d\ny\n"));
    assert!(!COMMA_1_3_ON.starts_with(b"a,b,c,d\n"));
    for cap in [None, Some(SHORT)] {
        let ran = run_in(
            &[("input", COMMA_INPUT)],
            |_| {},
            &["-d", ",", "-f", "1,3-", "input"],
            cap,
            false,
        );
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(ran.stdout, COMMA_1_3_ON, "read cap {cap:?}");
        assert!(ran.stderr.is_empty());
    }
    // The options may come in either order.
    let swapped = run(
        &[("input", COMMA_INPUT)],
        &["-f", "1,3-", "-d", ",", "input"],
    );
    assert_eq!((swapped.code, swapped.stdout.as_slice()), (0, COMMA_1_3_ON));
}

const TAB_INPUT: &[u8] = b"a\tb\tc\nx\ty\nno tab\n\tz";

/// `LC_ALL=C cut -f -2` of `TAB_INPUT`.
const TAB_TO_2: &[u8] = b"a\tb\nx\ty\nno tab\n\tz\n";

/// AC-2, second row. Promise class: normative compatibility vector. TAB is
/// the default delimiter, and `-M` selects fields 1 through M.
#[test]
fn tab_default_with_a_leading_range_matches_cut() {
    let ran = run(&[("input", TAB_INPUT)], &["-f", "-2", "input"]);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(ran.stdout, TAB_TO_2);
    assert!(ran.stderr.is_empty());
}

/// AC-2 and AC-3. Promise class: normative compatibility vector; the exit
/// code and messages are the head scheme's. A field list is invalid if it is
/// empty, has an empty item, a field number zero, a range with no endpoint or
/// a decreasing range; a field number above 100000 is refused as head refuses
/// such a line count, and 100000 itself is accepted.
#[test]
fn invalid_field_lists_and_delimiters_exit_2() {
    let input: &[u8] = b"a,b\n";
    for list in ["0", "", "1,,2", "-", "3-1", "-0", "1-0", "x", "1-2-3"] {
        let ran = run(&[("input", input)], &["-d", ",", "-f", list, "input"]);
        assert_eq!(ran.code, 2, "{list:?}");
        assert!(ran.stdout.is_empty(), "{list:?}");
        assert_eq!(
            ran.stderr,
            format!("invalid field list: {list}\n").into_bytes()
        );
    }
    for list in ["100001", "1-100001", "100001-"] {
        let ran = run(&[("input", input)], &["-d", ",", "-f", list, "input"]);
        assert_eq!(ran.code, 2, "{list:?}");
        assert_eq!(ran.stderr, b"field number exceeds 100000\n");
    }
    let at = run(&[("input", input)], &["-d", ",", "-f", "100000", "input"]);
    assert_eq!((at.code, at.stdout.as_slice()), (0, &b"\n"[..]));

    // An LF delimiter is refused rather than given GNU's whole-input record
    // model, in which the fields are the lines.
    for delimiter in ["", ",,", "\n"] {
        let ran = run(&[("input", input)], &["-d", delimiter, "-f", "1", "input"]);
        assert_eq!(ran.code, 2, "{delimiter:?}");
        assert!(ran.stdout.is_empty(), "{delimiter:?}");
        assert_eq!(
            ran.stderr,
            format!("invalid delimiter: {delimiter}\n").into_bytes()
        );
    }
}

/// AC-3. Promise class: durable invariant. An empty file has no lines.
#[test]
fn empty_file_prints_nothing() {
    let ran = run(&[("input", b"")], &["-f", "1", "input"]);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty());
}

/// AC-3. Promise class: normative compatibility vector; head's scheme. 2 for
/// an invalid invocation, 1 for an unreadable file, 3 when stdout fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    for args in [
        &[][..],
        &["a"],
        &["-f", "1"],
        &["-d", ",", "a"],
        &["-f", "1", "a", "b"],
        &["-f", "1", "-f", "2", "a"],
        &["-d", ",", "-d", ",", "-f", "1", "a"],
        &["-f"],
    ] {
        let usage = run(&[("a", b"x\n")], args);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: cut [-d C] -f LIST FILE\n");
    }
    let missing = run(&[], &["-f", "1", "missing"]);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, b"cannot read file: missing\n");

    let directory = run_in(
        &[],
        |dir| std::fs::create_dir(dir.join("d")).unwrap(),
        &["-f", "1", "d"],
        None,
        false,
    );
    assert_eq!(directory.code, 1);
    assert_eq!(directory.stderr, b"cannot read file: d\n");

    let full = run_in(&[("a", b"x\n")], |_| {}, &["-f", "1", "a"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
