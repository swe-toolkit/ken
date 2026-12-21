//! APP-COREUTILS-TAC: `examples/tac/tac.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is a constant recorded from GNU `tac` on the
//! fixture's bytes, not computed from the Ken packages the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 7 to 14 s locally, checking
// included; the slowest is the 61-octet read of the long row. Eight times
// that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in tac.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the long row. It is prime, so its
// boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tac/tac.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs tac in a fresh directory holding `files`, with `args` as its
/// operands. `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    run_in(dir.path(), args, read_cap, full_stdout)
}

/// Runs tac in `dir`, already populated, with `args` as its operands;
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
    eprintln!("tac {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("tac exited with a code"),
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

/// Three records, each terminated.
const MULTI: &[u8] = b"one\ntwo\nthree\n";

/// GNU `tac` on MULTI.
const MULTI_TAC: &[u8] = b"three\ntwo\none\n";

/// Two records, the last unterminated.
const UNTERMINATED: &[u8] = b"a\nb";

/// GNU `tac` on UNTERMINATED: the unterminated record comes first and is not
/// given an LF, so it runs into the record after it.
const UNTERMINATED_TAC: &[u8] = b"ba\n";

/// AC-1, one file at a time. Promise class: normative compatibility vector;
/// each constant is GNU `tac` on the same bytes. MEASURED: stdout of
/// `tac FILE` for a multi-record file, a file whose last record is
/// unterminated, an empty file, and a file with blank records. CLAIMED: the
/// records are printed in reverse order, each exactly as it was read. THE
/// GAP: a tool that printed the records in file order fails the first row,
/// and one that gave the unterminated record an LF prints `b\na\n` in the
/// second.
#[test]
fn each_file_prints_its_records_in_reverse() {
    let cases: [(&str, &[u8], &[u8]); 4] = [
        ("multi", MULTI, MULTI_TAC),
        ("unterminated", UNTERMINATED, UNTERMINATED_TAC),
        ("empty", b"", b""),
        ("blanks", b"\n\nx\n", b"x\n\n\n"),
    ];
    for (name, bytes, expected) in cases {
        let ran = run(&[(name, bytes)], &[name], None, false);
        assert_eq!(
            ran.code,
            0,
            "{name}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(
            ran.stdout,
            expected,
            "{name}: {:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(ran.stderr.is_empty(), "{name}");
    }
}

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("filler {n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// AC-1, records that span reads. Promise class: normative compatibility
/// vector, as above. The file is `head` and four long records, the last
/// unterminated and spanning offset 4096. MEASURED: stdout against GNU
/// `tac`, at the natural 4096-octet boundaries and at 61-octet ones.
/// CLAIMED: records are cut after the whole file is read, so a record split
/// by a read is still one record. THE GAP: a tool that cut records per read
/// would print the pieces of a long record as separate records.
#[test]
fn records_that_span_reads_are_reversed_whole() {
    let file = [b"head".to_vec(), filler(0), filler(1), filler(2), filler(3)].join(&b"\n"[..]);
    assert!(file.len() > CHUNK, "the file must span two buffers");
    assert!(
        !file.ends_with(b"\n"),
        "the last record must be unterminated"
    );

    // GNU `tac` on these bytes.
    let mut expected = filler(3);
    for n in [2, 1, 0] {
        expected.extend(filler(n));
        expected.push(b'\n');
    }
    expected.extend(b"head\n");

    for cap in [None, Some(SHORT)] {
        let ran = run(&[("long", &file)], &["long"], cap, false);
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(
            ran.stdout,
            expected,
            "read cap {cap:?}: {:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(ran.stderr.is_empty());
    }
}

/// AC-1, several files. Promise class: normative compatibility vector; each
/// constant is GNU `tac` with those operands. MEASURED: stdout for several
/// operand lists, an empty file among them. CLAIMED: each file is reversed
/// on its own, in argument order. THE GAP: a tool that reversed the joined
/// files would print `bc\na\n` in the second row, and one that reversed the
/// file order would print MULTI_TAC first in the first row.
#[test]
fn files_are_reversed_one_by_one_in_argument_order() {
    let files: &[(&str, &[u8])] = &[
        ("multi", MULTI),
        ("unterminated", UNTERMINATED),
        ("empty", b""),
        ("tail", b"c\n"),
    ];
    let mut joined = UNTERMINATED_TAC.to_vec();
    joined.extend(MULTI_TAC);
    let cases: [(&[&str], &[u8]); 3] = [
        (&["unterminated", "empty", "multi"], &joined),
        (&["unterminated", "tail"], b"ba\nc\n"),
        (&["multi", "multi"], b"three\ntwo\none\nthree\ntwo\none\n"),
    ];
    for (args, expected) in cases {
        let ran = run(files, args, None, false);
        assert_eq!(
            ran.code,
            0,
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(
            ran.stdout,
            expected,
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(ran.stderr.is_empty(), "{args:?}");
    }
}

/// AC-2. Promise class: normative compatibility vector; the exit codes and
/// the usage message are head's scheme, and the unreadable-file message is
/// GNU's (see `a_missing_file_prints_gnus_message`). 2 for an invalid
/// invocation, 1 for an unreadable file, 3 when stdout fails. As with GNU
/// `tac`, an unreadable file does not stop the files after it.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let files: &[(&str, &[u8])] = &[("multi", MULTI), ("unterminated", UNTERMINATED)];
    for args in [
        &[][..],
        &["-r", "multi"][..],
        &["-s", "x", "multi"][..],
        &["multi", "-b"][..],
    ] {
        let usage = run(files, args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty(), "{args:?}");
        assert_eq!(usage.stderr, b"usage: tac FILE...\n", "{args:?}");
    }

    let missing = run(files, &["missing"], None, false);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, MISSING);

    let between = run(files, &["unterminated", "missing", "multi"], None, false);
    assert_eq!(between.code, 1);
    let mut printed = UNTERMINATED_TAC.to_vec();
    printed.extend(MULTI_TAC);
    assert_eq!(
        between.stdout,
        printed,
        "{:?}",
        String::from_utf8_lossy(&between.stdout)
    );
    assert_eq!(between.stderr, MISSING);

    let full = run(files, &["multi"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}

const MISSING: &[u8] = b"tac: failed to open 'missing' for reading: No such file or directory\n";

/// CAT-SYSTEM-IO-FILE-UNREADABLE-REASON AC-3. Promise class: normative
/// compatibility vector; each expected line is GNU coreutils 9.7 `tac` under
/// `LC_ALL=C` on the same missing operand.
/// MEASURED: for four missing operands, tac exits 1, prints nothing on
/// stdout, and prints GNU's `failed to open NAME for reading: REASON` line on
/// stderr. The operands need no quoting, a space, a single quote alone, and a
/// single quote with a `$`. CLAIMED: the open failure reaches tac with the
/// host's reason through `FileUnopenable`, and tac quotes NAME as GNU does.
/// THE GAP: only `NotFound` is exercised; the read arm is
/// `a_directory_prints_gnus_read_error`'s.
#[test]
fn a_missing_file_prints_gnus_message() {
    let rows: [(&str, &[u8]); 4] = [
        ("missing", MISSING),
        (
            "a b",
            b"tac: failed to open 'a b' for reading: No such file or directory\n",
        ),
        (
            "it's",
            b"tac: failed to open \"it's\" for reading: No such file or directory\n",
        ),
        (
            "x'$y",
            b"tac: failed to open 'x'\\''$y' for reading: No such file or directory\n",
        ),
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
/// compatibility vector; each expected line is GNU coreutils 9.7 `tac` under
/// `LC_ALL=C` on a directory of the same name on Linux.
/// MEASURED: for three directory operands, tac exits 1, prints nothing on
/// stdout, and prints GNU's `NAME: read error: Is a directory` line on
/// stderr. The operands need no quoting, a space, and a single quote. On
/// Linux a directory opens and fails at the first read, so this is the read
/// arm. CLAIMED: a read failure reaches tac through `FileUnreadable`, worded
/// apart from an open failure, and tac quotes NAME as GNU quotes it there.
/// THE GAP: GNU's errno for a directory depends on the filesystem (it seeks
/// before reading, so it may print `Invalid argument`); this row pins Ken's
/// own reason text, `Is a directory`, which matches GNU here.
#[test]
fn a_directory_prints_gnus_read_error() {
    let rows: [(&str, &[u8]); 3] = [
        ("d", b"tac: d: read error: Is a directory\n"),
        ("a b", b"tac: 'a b': read error: Is a directory\n"),
        ("it's", b"tac: \"it's\": read error: Is a directory\n"),
    ];
    for (operand, message) in rows {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        std::fs::create_dir(dir.path().join(operand)).unwrap();
        let ran = run_in(dir.path(), &[operand], None, false);
        assert_eq!(ran.code, 1, "{operand}");
        assert!(ran.stdout.is_empty(), "{operand}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            String::from_utf8_lossy(message),
            "{operand}"
        );
    }
}
