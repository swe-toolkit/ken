//! APP-COREUTILS-WC-HEAD: `examples/wc/wc.ken` on a real host, through
//! `ken run`.
//!
//! The expected counts come from `counts`, a Rust reading of spec §77's
//! counting rules, not from the Ken package the tool folds.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took about 8 s locally, checking
// included. Fifteen times that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in wc.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of each boundary row. It is prime,
// so its boundaries drift across the fixture's repeating pattern and many
// fall inside a word.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/wc/wc.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs wc in a fresh directory holding `files`, with `args` as its
/// operands. `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    run_in(dir.path(), args, read_cap, full_stdout)
}

/// Runs wc in `dir`, already populated, with `args` as its operands;
/// `read_cap` and `full_stdout` are as for `run`.
fn run_in(dir: &Path, args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let stdout = if full_stdout {
        File::options().write(true).open("/dev/full").unwrap()
    } else {
        File::create(dir.join("stdout")).unwrap()
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(File::create(dir.join("stderr")).unwrap());
    if let Some(cap) = read_cap {
        command.env("LD_PRELOAD", short_pread_preload(dir, cap));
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
    eprintln!("wc: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("wc exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.join("stderr")).unwrap(),
    }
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

/// Spec §77: a line is an LF; a word starts at a byte outside HT, LF, VT,
/// FF, CR and SP that follows one of them or the start; every byte counts.
fn counts(bytes: &[u8]) -> (usize, usize, usize) {
    let space = |b: u8| matches!(b, 9..=13 | 32);
    let lines = bytes.iter().filter(|&&b| b == b'\n').count();
    let mut words = 0;
    let mut in_word = false;
    for &b in bytes {
        if space(b) {
            in_word = false;
        } else {
            words += usize::from(!in_word);
            in_word = true;
        }
    }
    (lines, words, bytes.len())
}

fn line(counted: (usize, usize, usize), name: &str) -> String {
    format!("{} {} {} {name}\n", counted.0, counted.1, counted.2)
}

/// Three chunks and a tail. The word `straddle` spans offset 4096; an LF is
/// the last octet of the second chunk and a word starts the third.
fn boundary_fixture() -> Vec<u8> {
    let mut bytes = Vec::new();
    while bytes.len() < CHUNK - 4 {
        bytes.extend_from_slice(b"ab cd\tef\r\n");
    }
    bytes.truncate(CHUNK - 4);
    bytes.push(b' ');
    bytes.extend_from_slice(b"straddle ");
    while bytes.len() < 2 * CHUNK - 1 {
        bytes.extend_from_slice(b"\xc3\xa9t\x00 x\x0b");
    }
    bytes.truncate(2 * CHUNK - 1);
    bytes.push(b'\n');
    bytes.extend_from_slice(b"third chunk\x0cwords\nand an unterminated tail");
    bytes
}

/// AC-1. Promise class: durable invariant. wc's line equals the whole-file
/// counts at the natural 4096-octet boundaries and at 61-octet ones.
/// MEASURED: stdout bytes against `counts` of the whole file. CLAIMED: the
/// carried Counts makes the chunking invisible. THE GAP: the natural run
/// relies on the host transferring each 4096-octet request in full, which a
/// regular file does, and the capped run on the preload capping every read
/// at 61 octets.
#[test]
fn counts_equal_the_whole_file_at_any_read_boundary() {
    let input = boundary_fixture();
    assert_eq!(&input[CHUNK - 3..CHUNK + 5], b"straddle");
    assert_eq!(input[2 * CHUNK - 1], b'\n');
    for chunk in [CHUNK, SHORT] {
        assert_ne!(
            counts(&input).1,
            restarted_words(&input, chunk),
            "at {chunk} octets the fixture must separate carried from restarted word counts"
        );
    }
    let expected = line(counts(&input), "input");
    for cap in [None, Some(SHORT)] {
        let ran = run(&[("input", &input)], &["input"], cap, false);
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout),
            expected,
            "read cap {cap:?}"
        );
        assert!(ran.stderr.is_empty());
    }
}

/// Words counted with the state restarted at every `chunk` octets and the
/// results summed: what a client that drops the carried Counts prints.
fn restarted_words(bytes: &[u8], chunk: usize) -> usize {
    bytes.chunks(chunk).map(|part| counts(part).1).sum()
}

/// Promise class: durable invariant. One line per operand in order, then a
/// total of the three columns; an empty file counts zeros.
#[test]
fn several_operands_print_a_total() {
    let first = boundary_fixture();
    let second = b"one two\nthree".to_vec();
    let ran = run(
        &[("first", &first), ("second", &second), ("empty", b"")],
        &["first", "second", "empty"],
        None,
        false,
    );
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    let (a, b) = (counts(&first), counts(&second));
    let expected = [
        line(a, "first"),
        line(b, "second"),
        line((0, 0, 0), "empty"),
        line((a.0 + b.0, a.1 + b.1, a.2 + b.2), "total"),
    ]
    .concat();
    assert_eq!(String::from_utf8_lossy(&ran.stdout), expected);
    assert!(ran.stderr.is_empty());
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// the usage message are tree_verify's scheme, and the unreadable-file
/// message is GNU's (see `a_missing_file_prints_gnus_message`). 2 for an
/// invalid invocation, 1 for an unreadable file (after the lines already
/// printed), 3 when stdout fails.
#[test]
fn exit_codes_follow_the_tree_verify_scheme() {
    let usage = run(&[], &[], None, false);
    assert_eq!(usage.code, 2);
    assert!(usage.stdout.is_empty());
    assert_eq!(usage.stderr, b"usage: wc FILE...\n");

    let missing = run(
        &[("here", b"a b\n")],
        &["here", "missing", "here"],
        None,
        false,
    );
    assert_eq!(missing.code, 1);
    assert_eq!(missing.stdout, b"1 2 4 here\n");
    assert_eq!(missing.stderr, b"wc: missing: No such file or directory\n");

    let full = run(&[("here", b"a b\n")], &["here"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}

/// CAT-SYSTEM-IO-FILE-UNREADABLE-REASON AC-3. Promise class: normative
/// compatibility vector; each expected line is GNU coreutils 9.7 `wc` under
/// `LC_ALL=C` on the same missing operand.
/// MEASURED: for four missing operands, wc exits 1, prints nothing on stdout,
/// and prints GNU's `wc: NAME: REASON` line on stderr. The operands need no
/// quoting, a space, a single quote alone, and a single quote with a `$`.
/// CLAIMED: the open failure reaches wc with the host's reason through
/// `FileUnopenable`, and wc quotes NAME as GNU does. THE GAP: only
/// `NotFound` is exercised; the read arm is `a_directory_prints_gnus_reason`'s.
#[test]
fn a_missing_file_prints_gnus_message() {
    let rows: [(&str, &[u8]); 4] = [
        ("missing", b"wc: missing: No such file or directory\n"),
        ("a b", b"wc: 'a b': No such file or directory\n"),
        ("it's", b"wc: \"it's\": No such file or directory\n"),
        ("x'$y", b"wc: 'x'\\''$y': No such file or directory\n"),
    ];
    for (operand, message) in rows {
        let ran = run(&[], &[operand], None, false);
        assert_eq!(ran.code, 1, "{operand}");
        assert!(ran.stdout.is_empty(), "{operand}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            String::from_utf8_lossy(message),
            "{operand}"
        );
    }
}

/// CAT-SYSTEM-IO-FILE-UNREADABLE-REASON. Promise class: normative
/// compatibility vector for stderr and the exit code; each expected line is
/// GNU coreutils 9.7 `wc` under `LC_ALL=C` on a directory of the same name on
/// Linux.
/// MEASURED: for two directory operands, wc exits 1 and prints GNU's
/// `wc: NAME: Is a directory` line on stderr. On Linux a directory opens and
/// fails at the first read, so this is the read arm. CLAIMED: a read failure
/// reaches wc through `FileUnreadable` with the host's reason. THE GAP: GNU
/// also prints a zero-counts line for the directory on stdout, which this
/// tool does not; stdout is not asserted here.
#[test]
fn a_directory_prints_gnus_reason() {
    let rows: [(&str, &[u8]); 2] = [
        ("d", b"wc: d: Is a directory\n"),
        ("a b", b"wc: 'a b': Is a directory\n"),
    ];
    for (operand, message) in rows {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        std::fs::create_dir(dir.path().join(operand)).unwrap();
        let ran = run_in(dir.path(), &[operand], None, false);
        assert_eq!(ran.code, 1, "{operand}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            String::from_utf8_lossy(message),
            "{operand}"
        );
    }
}
