//! APP-COREUTILS-COMM: `examples/comm/comm.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is a constant recorded from `LC_ALL=C comm` on the
//! fixture's bytes, not computed from the Ken packages the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 8 to 20 s locally, checking
// included; the slowest is the 61-octet read of the records row. Six times
// that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in comm.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the record row. It is prime, so
// its boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/comm/comm.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs comm in a fresh directory holding `files`, with `args` as its
/// operands. `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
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
    eprintln!("comm {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("comm exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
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

/// The frame's pair, one record per line: FILE1 `a b b c`, FILE2 `b c d`.
const FILE1: &[u8] = b"a\nb\nb\nc\n";
const FILE2: &[u8] = b"b\nc\nd\n";

/// `LC_ALL=C comm FILE1 FILE2`. The first `b` of FILE1 pairs with FILE2's
/// `b`, and the second is only in FILE1.
const COMM: &[u8] = b"a\n\t\tb\nb\n\t\tc\n\td\n";

/// AC-1. Promise class: normative compatibility vector; the layout is the
/// contract, `LC_ALL=C comm` on these bytes. MEASURED: stdout of
/// `comm FILE1 FILE2` against the recorded constant. CLAIMED: each row is
/// printed in its constructor's column, behind one tab per column to its
/// left, and a duplicate pairs once. THE GAP: the constant was recorded from
/// one coreutils `comm`; a tool that printed common rows in column 1 prints
/// `a b b c` then a tab and `d`, which differs, and one that paired every
/// duplicate prints a second common `b`.
#[test]
fn three_columns_match_comm() {
    let ran = run(
        &[("one", FILE1), ("two", FILE2)],
        &["one", "two"],
        None,
        false,
    );
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(
        ran.stdout,
        COMM,
        "{:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert!(ran.stderr.is_empty());
}

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("filler {n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// AC-1, the records. Promise class: normative compatibility vector, as
/// above. FILE1 is `ab`, `ab\x01` and four long records whose fourth spans
/// offset 4096 and is unterminated; FILE2 is `ab\x01`, `b` and that fourth
/// record with its LF. MEASURED: stdout against `LC_ALL=C comm`, at the
/// natural 4096-octet boundaries and at 61-octet ones. CLAIMED: records are
/// cut as sort cuts them, after the whole file is read, and compared without
/// their LF. THE GAP: a client that kept the LF would order `ab\x01` before
/// `ab` and pair neither the `ab\x01` records nor the long one; a client
/// that cut records per read would split the long records.
#[test]
fn records_are_cut_as_sort_cuts_them() {
    let first = [
        b"ab".to_vec(),
        b"ab\x01".to_vec(),
        filler(0),
        filler(1),
        filler(2),
        filler(3),
    ]
    .join(&b"\n"[..]);
    let mut second = b"ab\x01\nb\n".to_vec();
    second.extend(filler(3));
    second.push(b'\n');
    assert!(first.len() > CHUNK, "FILE1 must span two buffers");
    assert!(
        !first.ends_with(b"\n"),
        "FILE1's last record must be unterminated"
    );

    // `LC_ALL=C comm` on these bytes.
    let mut expected = b"ab\n\t\tab\x01\n\tb\n".to_vec();
    for n in 0..3 {
        expected.extend(filler(n));
        expected.push(b'\n');
    }
    expected.extend(b"\t\t");
    expected.extend(filler(3));
    expected.push(b'\n');

    for cap in [None, Some(SHORT)] {
        let ran = run(
            &[("one", &first), ("two", &second)],
            &["one", "two"],
            cap,
            false,
        );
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

/// AC-2. Promise class: normative compatibility vector; each output is
/// `LC_ALL=C comm` with those flags on the frame's pair. A suppressed
/// column prints nothing, and the columns to its right lose its tab.
#[test]
fn suppressed_columns_shift_left_as_comm_prints_them() {
    let cases: [(&[&str], &[u8]); 8] = [
        (&["-12"], b"b\nc\n"),
        (&["-3"], b"a\nb\n\td\n"),
        (&["-23"], b"a\nb\n"),
        (&["-1"], b"\tb\n\tc\nd\n"),
        (&["-2"], b"a\n\tb\nb\n\tc\n"),
        (&["-13"], b"d\n"),
        (&["-123"], b""),
        (&["-3", "-1"], b"d\n"),
    ];
    for (flags, expected) in cases {
        let mut args = flags.to_vec();
        args.extend(["one", "two"]);
        let ran = run(&[("one", FILE1), ("two", FILE2)], &args, None, false);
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

/// AC-3. Promise class: durable invariant. Two empty files have no rows; with
/// one empty file every record of the other is in that file's column.
#[test]
fn an_empty_file_leaves_the_other_in_its_own_column() {
    let cases: [(&[u8], &[u8], &[u8]); 3] = [
        (b"", b"", b""),
        (b"", FILE2, b"\tb\n\tc\n\td\n"),
        (FILE1, b"", b"a\nb\nb\nc\n"),
    ];
    for (one, two, expected) in cases {
        let ran = run(&[("one", one), ("two", two)], &["one", "two"], None, false);
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(
            ran.stdout,
            expected,
            "{:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(ran.stderr.is_empty());
    }
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 for an invalid invocation, 1 for an
/// unreadable file, 3 when stdout fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let files: &[(&str, &[u8])] = &[("one", FILE1), ("two", FILE2)];
    for args in [
        &[][..],
        &["one"][..],
        &["one", "two", "two"][..],
        &["-1"][..],
        &["-1", "one"][..],
        &["-4", "one", "two"][..],
        &["-x", "one", "two"][..],
        &["-1x", "one", "two"][..],
    ] {
        let usage = run(files, args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty(), "{args:?}");
        assert_eq!(
            usage.stderr, b"usage: comm [-123] FILE1 FILE2\n",
            "{args:?}"
        );
    }

    for (args, named) in [
        (&["missing", "two"][..], "missing"),
        (&["one", "missing"][..], "missing"),
        (&["gone", "missing"][..], "gone"),
    ] {
        let unreadable = run(files, args, None, false);
        assert_eq!(unreadable.code, 1, "{args:?}");
        assert!(unreadable.stdout.is_empty(), "{args:?}");
        assert_eq!(
            unreadable.stderr,
            format!("cannot read file: {named}\n").as_bytes(),
            "{args:?}"
        );
    }

    let full = run(files, &["one", "two"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
