//! APP-COREUTILS-PASTE: `examples/paste/paste.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is a constant recorded from GNU `paste` (coreutils
//! 9.7) on the fixture's bytes, not computed from the Ken packages the tool
//! calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 7 to 14 s locally, checking
// included; the slowest is the 61-octet read of the long row. Eight times
// that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in paste.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the long row. It is prime, so its
// boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/paste/paste.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs paste in a fresh directory holding `files`, with `args` as its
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
    eprintln!("paste {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("paste exited with a code"),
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

/// Three records, each terminated.
const ABC: &[u8] = b"a\nb\nc\n";

/// Two records, each terminated.
const ONE_TWO: &[u8] = b"1\n2\n";

/// One record.
const P: &[u8] = b"p\n";

/// Two records, the last unterminated.
const UNTERMINATED: &[u8] = b"x\ny";

/// The fixtures every row may name.
const FILES: &[(&str, &[u8])] = &[
    ("abc", ABC),
    ("one_two", ONE_TWO),
    ("p", P),
    ("unterminated", UNTERMINATED),
    ("empty", b""),
    ("empty2", b""),
    ("blanks", b"\n\nq\n"),
];

/// Runs each `(operands, GNU stdout)` case and asserts exit 0, that stdout,
/// and an empty stderr.
fn expect_outputs(cases: &[(&[&str], &[u8])]) {
    for (args, expected) in cases {
        let ran = run(FILES, args, None, false);
        assert_eq!(
            ran.code,
            0,
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert_eq!(
            ran.stdout,
            *expected,
            "{args:?}: {:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert!(ran.stderr.is_empty(), "{args:?}");
    }
}

/// AC-1, two files of unequal length. Promise class: normative
/// compatibility vector; each constant is GNU `paste` with those operands.
/// MEASURED: stdout for a three-record and a two-record file in both orders,
/// and for a file beside an empty file in both orders. CLAIMED: the shorter
/// file contributes an empty field, and its TAB is still written. THE GAP: a
/// tool that stopped at the shorter file prints `a\t1\nb\t2\n` in the first
/// row, and one that dropped the TAB before an empty field prints
/// `a\t1\nb\t2\nc\n` there.
#[test]
fn the_shorter_of_two_files_contributes_empty_fields() {
    expect_outputs(&[
        (&["abc", "one_two"], b"a\t1\nb\t2\nc\t\n"),
        (&["one_two", "abc"], b"1\ta\n2\tb\n\tc\n"),
        (&["abc", "empty"], b"a\t\nb\t\nc\t\n"),
        (&["empty", "abc"], b"\ta\n\tb\n\tc\n"),
    ]);
}

/// AC-1, three files of unequal length. Promise class: normative
/// compatibility vector, as above. MEASURED: stdout for three files of three,
/// two and one records in both orders, and for two empty files before a
/// nonempty one. CLAIMED: a row past the end of several files carries one
/// empty field, and so one TAB, for each of them. THE GAP: a tool that padded
/// the earlier columns as a single field prints `\tc\n` for the last row of
/// the second case, not `\t\tc\n`.
#[test]
fn three_files_keep_a_tab_for_every_ended_file() {
    expect_outputs(&[
        (&["abc", "one_two", "p"], b"a\t1\tp\nb\t2\t\nc\t\t\n"),
        (&["p", "one_two", "abc"], b"p\t1\ta\n\t2\tb\n\t\tc\n"),
        (&["empty", "empty2", "abc"], b"\t\ta\n\t\tb\n\t\tc\n"),
    ]);
}

/// AC-1, unterminated and empty files. Promise class: normative
/// compatibility vector, as above. MEASURED: stdout for a file whose last
/// record is unterminated, alone and beside a longer file; two empty files;
/// and a file of blank records. CLAIMED: every output line ends with exactly
/// one LF, an unterminated record included, and two empty files print
/// nothing. THE GAP: a tool that wrote each record as it was read prints
/// `x\ny` in the first row.
#[test]
fn every_output_line_ends_with_one_lf() {
    expect_outputs(&[
        (&["unterminated"], b"x\ny\n"),
        (&["unterminated", "abc"], b"x\ta\ny\tb\n\tc\n"),
        (&["empty", "empty2"], b""),
        (&["blanks", "abc"], b"\ta\n\tb\nq\tc\n"),
    ]);
}

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("filler {n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// AC-1, records that span reads. Promise class: normative compatibility
/// vector, as above. The file is `head` and four long records, the last
/// unterminated and spanning offset 4096. MEASURED: stdout of
/// `paste long one_two` against GNU `paste`, at the natural 4096-octet
/// boundaries and at 61-octet ones. CLAIMED: records are cut after the whole
/// file is read, so a record split by a read is still one field. THE GAP: a
/// tool that cut records per read would pair the pieces of a long record
/// with separate fields.
#[test]
fn records_that_span_reads_are_paired_whole() {
    let file = [b"head".to_vec(), filler(0), filler(1), filler(2), filler(3)].join(&b"\n"[..]);
    assert!(file.len() > CHUNK, "the file must span two buffers");
    assert!(
        !file.ends_with(b"\n"),
        "the last record must be unterminated"
    );

    // GNU `paste long one_two` on these bytes.
    let mut expected = b"head\t1\n".to_vec();
    expected.extend(filler(0));
    expected.extend(b"\t2\n");
    for n in [1, 2, 3] {
        expected.extend(filler(n));
        expected.extend(b"\t\n");
    }

    for cap in [None, Some(SHORT)] {
        let ran = run(
            &[("long", &file), ("one_two", ONE_TWO)],
            &["long", "one_two"],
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

/// AC-2. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 for an invalid invocation, 1 for an
/// unreadable file, named, with nothing on stdout, 3 when stdout fails. As
/// with GNU `paste`, every file is read before anything is printed.
#[test]
fn exit_codes_follow_the_head_scheme() {
    for args in [
        &[][..],
        &["-s", "abc"][..],
        &["-d", ",", "abc", "one_two"][..],
        &["abc", "-z"][..],
    ] {
        let usage = run(FILES, args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty(), "{args:?}");
        assert_eq!(usage.stderr, b"usage: paste FILE...\n", "{args:?}");
    }

    for args in [&["missing"][..], &["abc", "missing", "one_two"][..]] {
        let missing = run(FILES, args, None, false);
        assert_eq!(missing.code, 1, "{args:?}");
        assert!(
            missing.stdout.is_empty(),
            "{args:?}: {:?}",
            String::from_utf8_lossy(&missing.stdout)
        );
        assert_eq!(missing.stderr, b"cannot read file: missing\n", "{args:?}");
    }

    let full = run(FILES, &["abc", "one_two"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
