//! `Capability.System.IO.readRange` on a real host, through `ken run`.
//!
//! The fixture reads octets 1..10 of `input.bin` and prints the result kind,
//! the offset it reached, and every chunk the step saw as `offset:octets`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// `ken run` of this fixture took 3 s locally, checking included. Twenty
// times that, rounded up to a minute, absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(60);

const TEN: &[u8] = b"abcdefghij";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_range_window.ken")
}

// A test-side cap on positioned reads: every `pread`/`pread64` transfers at
// most two octets, so `readAt` answers short without any runtime change.
fn short_pread_preload(dir: &Path) -> PathBuf {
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
  return next(fd, buf, count > 2 ? 2 : count, offset);
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  return next(fd, buf, count > 2 ? 2 : count, offset);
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
        .expect("compile the short-pread preload");
    assert!(status.success(), "short-pread preload compilation failed");
    library
}

/// Runs the fixture over `input` with a 4-octet buffer (`narrow`) or a
/// 16-octet one, optionally under the short-pread preload; returns stdout.
fn read_range(input: &[u8], narrow: bool, short_reads: bool) -> String {
    run_fixture(input, if narrow { "short" } else { "wide" }, short_reads)
}

/// Runs the fixture in `mode` (its argument) over `input`; returns stdout.
fn run_fixture(input: &[u8], mode: &str, short_reads: bool) -> String {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(dir.path().join("input.bin"), input).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(fixture())
        .arg("--")
        .arg(mode)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(dir.path().join("stdout")).unwrap())
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    if short_reads {
        command.env("LD_PRELOAD", short_pread_preload(dir.path()));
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
    eprintln!(
        "read_range_window: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    let stderr = std::fs::read_to_string(dir.path().join("stderr")).unwrap();
    assert!(status.success(), "ken run failed: {status:?}; {stderr}");
    std::fs::read_to_string(dir.path().join("stdout")).unwrap()
}

/// SOURCE: APP-SYSTEM-IO-POSITIONED-READ-LOOP AC-0 R2.
/// MEASURED: a 9-octet range from offset 1 through a 4-octet buffer.
/// CLAIMED: the loop's bound runs out after one full buffer, so the result is
/// `ReadRangeShort` at offset + capacity, and the step saw exactly the
/// capacity's octets (durable invariant). A loop that ignores its bound
/// reads on and completes.
/// GAP: the host transfers each request in one read here; the forced short
/// rows below cover the remaining-count path.
#[test]
fn range_beyond_buffer_ends_short_at_offset_plus_capacity() {
    assert_eq!(read_range(TEN, true, false), "short 5 1:bcde\n");
}

/// MEASURED: the same range through a 16-octet buffer, one host read.
/// CLAIMED: the final chunk, here the only one, reaches the step before the
/// loop completes (durable invariant).
/// GAP: one read size; the forced short rows cover several chunks.
#[test]
fn range_within_buffer_completes_with_its_only_chunk() {
    assert_eq!(read_range(TEN, false, false), "complete 1:bcdefghij\n");
}

/// SOURCE: AC-0 R2 bound, at the capacity's neighbours.
/// MEASURED: the 9-octet range through an 8-octet buffer (`m`), one under the
/// range, and through a 10-octet buffer (`p`), one over, with the 9-octet
/// buffer (`e`) between them.
/// CLAIMED: one octet short of the range ends `ReadRangeShort` at
/// offset + capacity with the capacity's octets; a buffer equal to or one
/// over the range completes with the whole range in one chunk (durable
/// invariant). A bound one larger than the first remainder reads the ninth
/// octet and completes the one-under row.
/// GAP: one read per request here; the forced short rows cover the
/// remaining-count path.
#[test]
fn buffer_one_under_the_range_ends_short_after_its_capacity() {
    assert_eq!(run_fixture(TEN, "minus", false), "short 9 1:bcdefghi\n");
}

/// The equal neighbour of the row above: same claim and promise class.
#[test]
fn buffer_equal_to_the_range_completes_in_one_chunk() {
    assert_eq!(run_fixture(TEN, "equal", false), "complete 1:bcdefghij\n");
}

/// The one-over neighbour of the rows above: same claim and promise class.
#[test]
fn buffer_one_over_the_range_completes_in_one_chunk() {
    assert_eq!(run_fixture(TEN, "plus", false), "complete 1:bcdefghij\n");
}

/// SOURCE: AC-0 EOF policy.
/// MEASURED: the 9-octet range over a 5-octet file through a 16-octet buffer.
/// CLAIMED: end of file before the range's end is the `ReadRangeEof` result
/// at the offset reached, with every octet read so far (durable invariant).
/// GAP: EOF after one chunk; EOF on the first request is not exercised.
#[test]
fn end_of_file_before_the_range_is_a_result() {
    assert_eq!(read_range(b"abcde", false, false), "eof 5 1:bcde\n");
}

/// SOURCE: AC-0 R3 (forced short reads, the `Suc` path).
/// MEASURED: the range through a 16-octet buffer while every positioned read
/// transfers at most two octets.
/// CLAIMED: each short response's remainder bounds the rest, so the loop
/// completes with every chunk, at its own offset, in order (durable
/// invariant).
/// GAP: a uniform two-octet cap; irregular short sizes are not exercised.
#[test]
fn forced_short_reads_complete_the_range_in_order() {
    assert_eq!(
        read_range(TEN, false, true),
        "complete 1:bc 3:de 5:fg 7:hi 9:j\n"
    );
}

/// SOURCE: AC-0 bound: fuel is the first response's `transfer_count_remaining`.
/// MEASURED: the 4-octet buffer under the two-octet cap. The first request is
/// clamped to 4 and transfers 2, leaving 2 of fuel; two more reads use it.
/// CLAIMED: the loop stops `ReadRangeShort` at offset 7 after exactly three
/// chunks (normative vector: the ruled bound fixes the count).
/// GAP: the vector holds for this clamp and cap only.
#[test]
fn forced_short_reads_stop_at_the_first_remainder() {
    assert_eq!(read_range(TEN, true, true), "short 7 1:bc 3:de 5:fg\n");
}

/// SOURCE: AC-0 L1 (zero length returns `ReadRangeComplete initial` without
/// visiting the host).
/// MEASURED: a zero-length range at offset 1 of a ten-octet file.
/// CLAIMED: the result is `ReadRangeComplete` with the initial, empty state
/// and no chunk (durable invariant). `ReadRangeComplete` carries no offset,
/// so the line is `complete` alone. A zero length that reached the host would
/// request an empty window and end `eof 1`.
/// GAP: the host trace is not read; the result and the empty state stand in
/// for "no visit".
#[test]
fn zero_length_range_completes_without_a_chunk() {
    assert_eq!(run_fixture(TEN, "zero", false), "complete\n");
}
