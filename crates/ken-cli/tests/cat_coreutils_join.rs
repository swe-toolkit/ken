//! APP-COREUTILS-JOIN: `examples/join/join.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is `LC_ALL=C join` (coreutils 9.7) on the fixture's
//! bytes, not computed from the Ken packages the tool calls. The rows write
//! each one as a literal constant, except the long row, whose expected bytes
//! are assembled from the same records as its input; that assembly was
//! compared equal to GNU `join` on those bytes.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 9 to 18 s locally, one run at a
// time, reading and the order check included. Six times the slowest absorbs a
// shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in join.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the long row. It is prime, so its
// boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/join/join.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs join in a fresh directory holding `files`, with `args` as its
/// operands. A name ending in `/` is created as an empty directory, which
/// opens but fails its first read. `read_cap` caps every positioned read at
/// that many octets; `full_stdout` sends stdout to `/dev/full`, so every
/// write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        match name.strip_suffix('/') {
            Some(directory) => std::fs::create_dir(dir.path().join(directory)).unwrap(),
            None => std::fs::write(dir.path().join(name), bytes).unwrap(),
        }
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
    eprintln!("join {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("join exited with a code"),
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

/// The frame's pair. Key `b` occurs twice in each file, `a` only in FILE1
/// and `c` only in FILE2.
const ONE: &[u8] = b"a 1\nb 2\nb 3\nd 4\n";
const TWO: &[u8] = b"b x\nb y\nc z\nd w\n";

/// Runs join on `one` and `two` with `args` and asserts exit 0, `expected`
/// on stdout and an empty stderr.
fn assert_joins(one: &[u8], two: &[u8], args: &[&str], expected: &[u8]) {
    let ran = run(&[("one", one), ("two", two)], args, None, false);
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

/// AC-1. Promise class: normative compatibility vector; each output is
/// `LC_ALL=C join` with those options on the frame's pair. MEASURED: stdout
/// of each invocation against its recorded constant. CLAIMED: equal keys
/// pair as a cross product with FILE1 major, `-aN` adds FILE N's unpaired
/// records in key order, `-vN` prints them instead of the paired rows, and
/// the options commute and may follow the files. THE GAP: a walk that paired
/// a run one for one prints `b 2 x` and `b 3 y` only; one that dropped
/// FILE1's unpaired rows loses `a 1` from the `-a1` row; one keyed on field
/// 2 pairs nothing on these bytes.
#[test]
fn equal_keys_pair_as_a_cross_product() {
    let cases: [(&[&str], &[u8]); 10] = [
        (&[], b"b 2 x\nb 2 y\nb 3 x\nb 3 y\nd 4 w\n"),
        (&["-a1"], b"a 1\nb 2 x\nb 2 y\nb 3 x\nb 3 y\nd 4 w\n"),
        (&["-a2"], b"b 2 x\nb 2 y\nb 3 x\nb 3 y\nc z\nd 4 w\n"),
        (&["-v1"], b"a 1\n"),
        (&["-v2"], b"c z\n"),
        (
            &["-a1", "-a2"],
            b"a 1\nb 2 x\nb 2 y\nb 3 x\nb 3 y\nc z\nd 4 w\n",
        ),
        (&["-v1", "-v2"], b"a 1\nc z\n"),
        (&["-v1", "-a1"], b"a 1\n"),
        (&["-a", "1"], b"a 1\nb 2 x\nb 2 y\nb 3 x\nb 3 y\nd 4 w\n"),
        (&["-a2", "-v2"], b"c z\n"),
    ];
    for (flags, expected) in cases {
        let mut args = flags.to_vec();
        args.extend(["one", "two"]);
        assert_joins(ONE, TWO, &args, expected);
    }
    assert_joins(
        ONE,
        TWO,
        &["one", "two", "-a1"],
        b"a 1\nb 2 x\nb 2 y\nb 3 x\nb 3 y\nd 4 w\n",
    );
}

/// AC-1, the fields. Promise class: normative compatibility vector; each
/// output is `LC_ALL=C join` on those bytes. MEASURED: stdout against the
/// recorded constants. CLAIMED: only space and tab separate fields, a run of
/// them is one separator, leading and trailing blanks make no empty field,
/// CR and VT are field bytes, a blank-only record has the empty key, and
/// every printed row, unpaired ones included, is rebuilt one space apart.
/// THE GAP: a splitter that kept empty fields keys `  b` on the empty field;
/// one that treated CR or VT as blanks keys `a\rb 1` on `a`, which still
/// pairs but prints `a b 1 b 2`.
#[test]
fn fields_are_separated_by_runs_of_space_and_tab() {
    let cases: [(&[u8], &[u8], &[&str], &[u8]); 6] = [
        (b"  b\t 2  z \n", b"b x\n", &[], b"b 2 z x\n"),
        (b"a\rb 1\n", b"a\rb 2\n", &[], b"a\rb 1 2\n"),
        (b"a\x0bq 3\n", b"a\x0bq 4\n", &[], b"a\x0bq 3 4\n"),
        (b"\t \n", b"\t \n", &[], b"\n"),
        (b"a x\nb y\n", b"\t \n", &["-a2"], b"\n"),
        (b"a  1\n", b"b\t\ty\n", &["-a1", "-a2"], b"a 1\nb y\n"),
    ];
    for (one, two, flags, expected) in cases {
        let mut args = flags.to_vec();
        args.extend(["one", "two"]);
        assert_joins(one, two, &args, expected);
    }
}

/// AC-1, the edges. Promise class: durable invariant, with constants from
/// `LC_ALL=C join`. An empty file pairs nothing, and with `-a` the other
/// file's records print unpaired; an unterminated last record is a record,
/// and its row ends with one LF.
#[test]
fn an_empty_file_pairs_nothing_and_a_last_record_needs_no_lf() {
    assert_joins(b"", TWO, &["one", "two"], b"");
    assert_joins(b"", TWO, &["-a2", "one", "two"], TWO);
    assert_joins(ONE, b"", &["one", "two"], b"");
    assert_joins(b"a 1\nb 2", b"b x", &["-a1", "one", "two"], b"a 1\nb 2 x\n");
}

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("k{n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// AC-1, the reads. Promise class: normative compatibility vector, as above.
/// FILE1 is `a 1` and four long records whose fourth spans offset 4096 and
/// is unterminated; FILE2 pairs the second and fourth. MEASURED: stdout
/// against `LC_ALL=C join`, at the natural 4096-octet boundaries and at
/// 61-octet ones. CLAIMED: records are cut after the whole file is read.
/// THE GAP: a client that cut records per read would split the long records
/// and pair neither.
#[test]
fn records_that_span_reads_are_joined_whole() {
    let first = [b"a 1".to_vec(), filler(0), filler(1), filler(2), filler(3)].join(&b"\n"[..]);
    let second = b"k1 x\nk3 y\n".to_vec();
    assert!(first.len() > CHUNK, "FILE1 must span two buffers");
    assert!(
        !first.ends_with(b"\n"),
        "FILE1's last record must be unterminated"
    );

    // `LC_ALL=C join` on these bytes.
    let mut expected = Vec::new();
    for (n, tail) in [(1, b"x"), (3, b"y")] {
        expected.extend(filler(n));
        expected.push(b' ');
        expected.extend(tail);
        expected.push(b'\n');
    }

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

/// AC-2, unsorted input. Promise class: normative compatibility vector for
/// the message text, which is GNU's; the timing is this tool's divergence.
/// Both files are checked before any row is printed, FILE1 first, and the
/// first record ordered before its predecessor is named by its 1-based line
/// number and raw bytes. GNU prints `a 1 x` before reporting `one:3`; this
/// tool prints nothing.
#[test]
fn unsorted_input_prints_no_rows() {
    let unsorted: &[u8] = b"a 1\nc 2\nb 3\n";
    let tab_line: &[u8] = b"a x\n\t\n";
    let cases: [(&[u8], &[u8], &[u8]); 3] = [
        (
            unsorted,
            b"a x\nb y\n",
            b"join: one:3: is not sorted: b 3\njoin: input is not in sorted order\n",
        ),
        (
            b"a 1\n",
            tab_line,
            b"join: two:2: is not sorted: \t\njoin: input is not in sorted order\n",
        ),
        (
            unsorted,
            tab_line,
            b"join: one:3: is not sorted: b 3\njoin: input is not in sorted order\n",
        ),
    ];
    for (one, two, message) in cases {
        let ran = run(&[("one", one), ("two", two)], &["one", "two"], None, false);
        assert_eq!(ran.code, 1, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert!(
            ran.stdout.is_empty(),
            "{:?}",
            String::from_utf8_lossy(&ran.stdout)
        );
        assert_eq!(
            ran.stderr,
            message,
            "{:?}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// AC-2. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 for an invalid invocation, 1 for an invalid
/// file number or an unreadable file, with the rest of the work skipped, and
/// 3 when stdout fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let files: &[(&str, &[u8])] = &[("one", ONE), ("two", TWO), ("unreadable/", b"")];
    for args in [
        &[][..],
        &["one"][..],
        &["one", "two", "two"][..],
        &["-", "two"][..],
        &["-t,", "one", "two"][..],
        &["-1", "2", "one", "two"][..],
        &["one", "two", "-a"][..],
    ] {
        let usage = run(files, args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty(), "{args:?}");
        assert_eq!(
            usage.stderr, b"usage: join [-a N] [-v N] FILE1 FILE2\n",
            "{args:?}"
        );
    }

    for (args, number) in [
        (&["-a3", "one", "two"][..], "3"),
        (&["-v", "12", "one", "two"][..], "12"),
    ] {
        let invalid = run(files, args, None, false);
        assert_eq!(invalid.code, 1, "{args:?}");
        assert!(invalid.stdout.is_empty(), "{args:?}");
        assert_eq!(
            invalid.stderr,
            format!("join: invalid file number: '{number}'\n").as_bytes(),
            "{args:?}"
        );
    }

    for (args, named) in [
        (&["missing", "two"][..], "missing"),
        (&["one", "missing"][..], "missing"),
        (&["unreadable", "two"][..], "unreadable"),
        (&["one", "unreadable"][..], "unreadable"),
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
