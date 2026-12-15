//! APP-COREUTILS-NL: `examples/nl/nl.ken` on a real host, through `ken run`.
//!
//! Every expected output is GNU `nl` (coreutils 9.7, default options) on the
//! fixture's bytes, not computed from the Ken packages the tool calls. The
//! rows write each one as a literal constant, except the long row, whose
//! expected bytes are assembled from the same records as its input; that
//! assembly was compared equal to GNU `nl` on those bytes.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 7 to 14 s locally, checking
// included; the slowest is the 61-octet read of the long row. Eight times
// that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in nl.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the long row. It is prime, so its
// boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/nl/nl.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs nl in a fresh directory holding `files`, with `args` as its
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
    eprintln!("nl {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("nl exited with a code"),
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

/// A blank record between two numbered ones.
const GAP: &[u8] = b"a\n\nb\n";

/// Two records, both terminated.
const CD: &[u8] = b"c\nd\n";

/// Two records, the last unterminated.
const UNTERMINATED: &[u8] = b"x\ny";

/// Three blank records and nothing else.
const BLANKS: &[u8] = b"\n\n\n";

/// The fixtures every row may name.
const FILES: &[(&str, &[u8])] = &[
    ("gap", GAP),
    ("cd", CD),
    ("unterminated", UNTERMINATED),
    ("empty", b""),
    ("blanks", BLANKS),
    ("q", b"q\n"),
    ("unreadable/", b""),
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

/// AC-1, blank records. Promise class: normative compatibility vector; each
/// constant is GNU `nl` with those operands. MEASURED: stdout for a blank
/// record between two numbered ones, a file of only blank records, and that
/// file before a numbered one. CLAIMED: a blank record prints seven spaces
/// and an LF and takes no number, so the next non-empty record gets the
/// number the blank one did not. THE GAP: a tool that numbered blank records
/// prints `     2\t\n     3\tb\n` after the first line of the first row.
#[test]
fn blank_records_are_not_numbered() {
    expect_outputs(&[
        (&["gap"], b"     1\ta\n       \n     2\tb\n"),
        (&["blanks"], b"       \n       \n       \n"),
        (&["blanks", "q"], b"       \n       \n       \n     1\tq\n"),
    ]);
}

/// AC-1, several files. Promise class: normative compatibility vector, as
/// above. MEASURED: stdout for two files in both orders, one file three
/// times, and an empty file before a nonempty one. CLAIMED: the files are
/// numbered as one stream, each from where the one before it stopped. THE
/// GAP: a tool that restarted the counter at each file prints
/// `     1\tc\n     2\td\n` for the second file of the first row.
#[test]
fn files_are_numbered_as_one_stream() {
    expect_outputs(&[
        (
            &["gap", "cd"],
            b"     1\ta\n       \n     2\tb\n     3\tc\n     4\td\n",
        ),
        (
            &["cd", "gap"],
            b"     1\tc\n     2\td\n     3\ta\n       \n     4\tb\n",
        ),
        (&["q", "q", "q"], b"     1\tq\n     2\tq\n     3\tq\n"),
        (&["empty", "gap"], b"     1\ta\n       \n     2\tb\n"),
    ]);
}

/// AC-1, unterminated and empty files. Promise class: normative
/// compatibility vector, as above. MEASURED: stdout for a file whose last
/// record is unterminated, alone and before another file, and for an empty
/// file. CLAIMED: every output line ends with exactly one LF, the
/// unterminated record's included, and an empty file prints nothing. THE
/// GAP: a tool that wrote the record as it was read prints `     2\ty` with
/// no LF in the first row, and runs it into `     3\tc` in the second.
#[test]
fn every_output_line_ends_with_one_lf() {
    expect_outputs(&[
        (&["unterminated"], b"     1\tx\n     2\ty\n"),
        (
            &["unterminated", "cd"],
            b"     1\tx\n     2\ty\n     3\tc\n     4\td\n",
        ),
        (&["empty"], b""),
    ]);
}

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("filler {n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// AC-1, records that span reads. Promise class: normative compatibility
/// vector, as above. The file is `head`, a blank record and four long
/// records, the last unterminated and spanning offset 4096. MEASURED: stdout
/// of `nl long` against GNU `nl`, at the natural 4096-octet boundaries and at
/// 61-octet ones. CLAIMED: records are cut after the whole file is read, so a
/// record split by a read is still one numbered line. THE GAP: a tool that
/// cut records per read would number the pieces of a long record separately.
#[test]
fn records_that_span_reads_are_numbered_whole() {
    let mut file = b"head\n\n".to_vec();
    file.extend([filler(0), filler(1), filler(2), filler(3)].join(&b"\n"[..]));
    assert!(file.len() > CHUNK, "the file must span two buffers");
    assert!(
        !file.ends_with(b"\n"),
        "the last record must be unterminated"
    );

    // GNU `nl long` on these bytes.
    let mut expected = b"     1\thead\n       \n".to_vec();
    for n in [0, 1, 2, 3] {
        expected.extend(format!("     {}\t", n + 2).into_bytes());
        expected.extend(filler(n));
        expected.extend(b"\n");
    }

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

/// AC-2. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 for an invalid invocation; 1 for an
/// unreadable file, named on stderr, with every other file still numbered
/// and printed as GNU `nl` prints them; 3 when stdout fails. Two inputs are
/// unreadable in different ways: `missing` does not open, and `unreadable`
/// is a directory, which opens and then fails its first read with EISDIR.
/// THE GAP: a tool that took a failed read for the end of the file would
/// exit 0 with an empty stderr on the `unreadable` rows.
#[test]
fn exit_codes_follow_the_head_scheme() {
    for args in [&[][..], &["-b", "a", "gap"][..], &["gap", "-v2"][..]] {
        let usage = run(FILES, args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty(), "{args:?}");
        assert_eq!(usage.stderr, b"usage: nl FILE...\n", "{args:?}");
    }

    for name in ["missing", "unreadable"] {
        for (args, expected) in [
            (&[name][..], &b""[..]),
            (
                &["gap", name, "cd"][..],
                &b"     1\ta\n       \n     2\tb\n     3\tc\n     4\td\n"[..],
            ),
        ] {
            let failed = run(FILES, args, None, false);
            assert_eq!(failed.code, 1, "{args:?}");
            assert_eq!(
                failed.stdout,
                expected,
                "{args:?}: {:?}",
                String::from_utf8_lossy(&failed.stdout)
            );
            assert_eq!(
                failed.stderr,
                format!("cannot read file: {name}\n").as_bytes(),
                "{args:?}"
            );
        }
    }

    let full = run(FILES, &["gap", "cd"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
