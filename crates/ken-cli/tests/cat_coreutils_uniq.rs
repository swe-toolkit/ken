//! APP-COREUTILS-SORT-UNIQ: `examples/uniq/uniq.ken` on a real host, through
//! `ken run`.
//!
//! The expected output is a constant recorded from `LC_ALL=C uniq` on the
//! fixture's bytes, not computed from the Ken packages the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took about 10 s locally, checking
// included. Twelve times that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in uniq.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the adjacency row. It is prime,
// so its boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/uniq/uniq.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs uniq in a fresh directory holding `files`, with `args` as its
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
    eprintln!("uniq: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("uniq exited with a code"),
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

/// A record longer than half a buffer, so its adjacent copy spans offset
/// 4096.
fn long() -> Vec<u8> {
    let mut record = b"long ".to_vec();
    record.extend(b"0123456789".repeat(210));
    record
}

/// Two copies of `long()`, then an adjacent run `a a a`, `b`, a
/// non-adjacent repeat `a`, and `c` followed by an unterminated `c` that
/// duplicates it.
fn fixture() -> Vec<u8> {
    let mut input = Vec::new();
    for _ in 0..2 {
        input.extend(long());
        input.push(b'\n');
    }
    input.extend(b"a\na\na\nb\na\nc\nc");
    input
}

/// `LC_ALL=C uniq` on `fixture()`, after the one `long()` line it prints.
const UNIQ_TAIL: &[u8] = b"a\nb\na\nc\n";

/// What a client that also removed non-adjacent repeats would print after
/// the `long()` line.
const ALL_REPEATS_REMOVED_TAIL: &[u8] = b"a\nb\nc\n";

/// What a client that compared records with their LF kept would print after
/// the `long()` line: the unterminated `c` differs from the `c\n` before it.
const LF_KEPT_TAIL: &[u8] = b"a\nb\na\nc\nc\n";

/// AC-2. Promise class: normative compatibility vector; the output is the
/// contract, `LC_ALL=C uniq` on these bytes. MEASURED: stdout against the
/// recorded output, at the natural 4096-octet boundaries and at 61-octet
/// ones. CLAIMED: uniq removes exactly the adjacent duplicates of the
/// file's records, each compared without its LF, wherever the reads split
/// them. THE GAP: the constant was recorded from one coreutils `uniq` on one
/// host; the discriminators below are what make it separate removing every
/// repeat, and comparing with the LF kept, from the contract.
#[test]
fn adjacent_duplicates_are_removed_and_no_others() {
    let input = fixture();
    let first_copy_ends = long().len() + 1;
    assert!(first_copy_ends < CHUNK && CHUNK < 2 * first_copy_ends);
    assert!(
        !input.ends_with(b"\n"),
        "the last record must be unterminated"
    );
    assert_ne!(UNIQ_TAIL, ALL_REPEATS_REMOVED_TAIL);
    assert_ne!(UNIQ_TAIL, LF_KEPT_TAIL);
    let mut expected = long();
    expected.push(b'\n');
    expected.extend(UNIQ_TAIL);
    for cap in [None, Some(SHORT)] {
        let ran = run(&[("input", &input)], &["input"], cap, false);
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

/// AC-3. Promise class: durable invariant. An empty file has no records, so
/// uniq prints nothing and succeeds.
#[test]
fn empty_file_prints_nothing() {
    let ran = run(&[("empty", b"")], &["empty"], None, false);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty());
    assert!(ran.stderr.is_empty());
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// messages are wc's scheme. 2 for an invalid invocation, 1 for an
/// unreadable file, 3 when stdout fails.
#[test]
fn exit_codes_follow_the_wc_scheme() {
    for args in [&[][..], &["here", "here"][..]] {
        let usage = run(&[("here", b"a\na\n")], args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: uniq FILE\n");
    }

    let missing = run(&[], &["missing"], None, false);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, b"cannot read file: missing\n");

    let full = run(&[("here", b"a\na\n")], &["here"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
