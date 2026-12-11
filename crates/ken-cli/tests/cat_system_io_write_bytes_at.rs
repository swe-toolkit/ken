//! `Capability.System.IO.writeBytesAt` on a real host, through `ken run`.
//!
//! The fixture writes a `Bytes` value into `target.bin` through an 8-octet
//! buffer and prints `ok` or `err <ResourceError constructor>`. Every row
//! starts from the same 16-octet file and counts the positioned writes the
//! process issues.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// `ken run` of this fixture took about 3 s locally, checking included.
// Twenty times that, rounded up to a minute, absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(60);

const BEFORE: &[u8] = b"0123456789abcdef";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/write_bytes_at.ken")
}

// A test-side counter of positioned writes: every `pwrite`/`pwrite64` call
// appends one line to the file named by `KEN_TEST_PWRITE_LOG`, then writes.
fn pwrite_counter_preload(dir: &Path) -> PathBuf {
    let source = dir.join("count_pwrite.c");
    let library = dir.join("libcount_pwrite.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/types.h>
#include <unistd.h>

static void note(void) {
  const char *path = getenv("KEN_TEST_PWRITE_LOG");
  if (!path) return;
  int fd = open(path, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0644);
  if (fd < 0) return;
  (void)write(fd, "w\n", 2);
  close(fd);
}

ssize_t pwrite(int fd, const void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, const void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pwrite");
  note();
  return next(fd, buf, count, offset);
}

ssize_t pwrite64(int fd, const void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, const void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pwrite64");
  note();
  return next(fd, buf, count, offset);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the pwrite-counter preload");
    assert!(
        status.success(),
        "pwrite-counter preload compilation failed"
    );
    library
}

/// What one run observed: the fixture's stdout, the target file afterwards,
/// and how many positioned writes the process issued.
struct Outcome {
    stdout: String,
    file: Vec<u8>,
    pwrites: usize,
}

/// Runs the fixture in `mode` over a fresh `target.bin` holding `BEFORE`.
fn write_bytes_at(mode: &str) -> Outcome {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let target = dir.path().join("target.bin");
    let log = dir.path().join("pwrite.log");
    std::fs::write(&target, BEFORE).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(fixture())
        .arg("--")
        .arg(mode)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .env("LD_PRELOAD", pwrite_counter_preload(dir.path()))
        .env("KEN_TEST_PWRITE_LOG", &log)
        .stdin(Stdio::null())
        .stdout(File::create(dir.path().join("stdout")).unwrap())
        .stderr(File::create(dir.path().join("stderr")).unwrap());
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
    eprintln!("write_bytes_at: {:?} (watchdog {RUN:?})", started.elapsed());
    let stderr = std::fs::read_to_string(dir.path().join("stderr")).unwrap();
    assert!(status.success(), "ken run failed: {status:?}; {stderr}");
    Outcome {
        stdout: std::fs::read_to_string(dir.path().join("stdout")).unwrap(),
        file: std::fs::read(&target).unwrap(),
        pwrites: std::fs::read_to_string(&log)
            .map(|text| text.lines().count())
            .unwrap_or(0),
    }
}

/// SOURCE: APP-SYSTEM-IO-WRITE-BYTES-AT AC-4 (Architect AC-0
/// evt_5gkzwba6fparc, Q2: empty `Bytes` return `Ok` at once).
/// MEASURED: empty bytes at offset 3 through an 8-octet buffer.
/// CLAIMED: the result is `Ok`, the process issues no positioned write, and
/// the file is unchanged (durable invariant). Without the empty arm, `thaw`
/// refuses the empty bytes and the result is `err InvalidBounds`.
/// GAP: the counter observes `pwrite`/`pwrite64` only; the `thaw` request
/// itself is a runtime buffer operation and is not observed directly.
#[test]
fn empty_bytes_succeed_without_a_positioned_write() {
    let outcome = write_bytes_at("empty");
    assert_eq!(outcome.stdout, "ok\n");
    assert_eq!(outcome.pwrites, 0, "empty bytes must not reach the host");
    assert_eq!(outcome.file, BEFORE);
}

/// SOURCE: AC-4; AC-0 Q2 (bytes longer than the buffer return `thaw`'s
/// pre-host `InvalidBounds`; no clamping, no chunking).
/// MEASURED: nine octets, one over the 8-octet buffer, at offset 3.
/// CLAIMED: the result is `InvalidBounds` (normative vector: the error
/// identity is the contract), no positioned write is issued, and the file is
/// unchanged (durable invariant). A clamping or chunking procedure would
/// write and change the file.
/// GAP: the buffer's own contents after the refusal are not read back.
#[test]
fn bytes_one_over_capacity_refuse_before_any_write() {
    let outcome = write_bytes_at("over");
    assert_eq!(outcome.stdout, "err InvalidBounds\n");
    assert_eq!(outcome.pwrites, 0, "oversize bytes must not reach the host");
    assert_eq!(outcome.file, BEFORE);
}

/// SOURCE: AC-4; AC-0 Q2 (success means the file holds the bytes at
/// `[offset, offset + length)`).
/// MEASURED: eight octets, exactly the buffer, at offset 3 of the 16-octet
/// file.
/// CLAIMED: the result is `Ok` and the file is the original with octets
/// 3..11 replaced by the payload, length unchanged (durable invariant). At
/// least one positioned write is counted, which also shows the counter the
/// zero-write rows rely on observes this write path. A procedure that skips
/// `writeAll` and returns `Ok` leaves the file unchanged.
/// GAP: one write per request here; short host writes are `writeAll`'s own
/// rows.
#[test]
fn bytes_at_capacity_land_exactly_at_a_nonzero_offset() {
    let outcome = write_bytes_at("full");
    assert_eq!(outcome.stdout, "ok\n");
    let mut expected = BEFORE.to_vec();
    expected[3..11].copy_from_slice(b"ABCDEFGH");
    assert_eq!(outcome.file, expected);
    assert!(outcome.pwrites >= 1, "the write must reach the host");
}

/// SOURCE: AC-4; AC-0 Q1 (write errors are `writeAll`'s first error,
/// unchanged).
/// MEASURED: eight octets at offset -1.
/// CLAIMED: `thaw` succeeds and `writeAll`'s `InvalidOffset` comes back
/// unchanged (normative vector); no positioned write is issued and the file
/// is unchanged (durable invariant).
/// GAP: other `writeAll` errors (`Closed`, host I/O) are not exercised here.
#[test]
fn negative_offset_passes_write_all_invalid_offset_through() {
    let outcome = write_bytes_at("neg");
    assert_eq!(outcome.stdout, "err InvalidOffset\n");
    assert_eq!(
        outcome.pwrites, 0,
        "a refused offset must not reach the host"
    );
    assert_eq!(outcome.file, BEFORE);
}
