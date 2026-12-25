//! `Capability.System.IO.readRange` on a real host, through `ken run`, and in
//! the last row as a native program.
//!
//! The fixture reads a range of `input.bin` from offset 1 and prints the
//! result kind, the offset it reached, and every chunk the step saw as
//! `offset:octets`.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// `ken run` of this fixture took 3 s locally, checking included. Twenty
// times that, rounded up to a minute, absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(60);

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

const TEN: &[u8] = b"abcdefghij";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/read_range_window.ken")
}

// A test-side cap on positioned reads: every `pread`/`pread64` transfers at
// most `cap` octets, so `readAt` answers short without any runtime change.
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
    compile_preload(&source, &library, &[format!("-DCAP={cap}")]);
    library
}

// A test-side host read failure, the fault QA injected for the
// APP-COREUTILS-CAT repro: the first positioned read of `input.bin` that
// transfers octets succeeds, and every later one fails with `EIO`. Reads of
// any other file pass through, so `ken run` still loads the fixture.
fn failing_pread_preload(dir: &Path) -> PathBuf {
    let source = dir.join("failing_pread.c");
    let library = dir.join("libfailing_pread.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/types.h>
#include <unistd.h>

static int transferred;

static int is_input(int fd) {
  char link[64];
  char path[4096];
  snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
  ssize_t n = readlink(link, path, sizeof path - 1);
  if (n <= 0) return 0;
  path[n] = 0;
  const char *suffix = "/input.bin";
  size_t length = strlen(suffix);
  return (size_t)n >= length && strcmp(path + n - length, suffix) == 0;
}

static int fails(int fd) {
  if (transferred && is_input(fd)) {
    errno = EIO;
    return 1;
  }
  return 0;
}

static ssize_t note(int fd, ssize_t result) {
  if (result > 0 && is_input(fd)) transferred = 1;
  return result;
}

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread");
  if (fails(fd)) return -1;
  return note(fd, next(fd, buf, count, offset));
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  if (fails(fd)) return -1;
  return note(fd, next(fd, buf, count, offset));
}
"#,
    )
    .unwrap();
    compile_preload(&source, &library, &[]);
    library
}

fn compile_preload(source: &Path, library: &Path, defines: &[String]) {
    let status = Command::new("cc")
        .args(defines)
        .args(["-shared", "-fPIC", "-o"])
        .arg(library)
        .arg(source)
        .arg("-ldl")
        .status()
        .expect("compile a pread preload");
    assert!(status.success(), "{} compilation failed", source.display());
}

/// Runs the fixture over `input` with a 4-octet buffer (`narrow`) or a
/// 16-octet one, optionally under the short-pread preload; returns stdout.
fn read_range(input: &[u8], narrow: bool, short_reads: bool) -> String {
    run_fixture(input, if narrow { "short" } else { "wide" }, short_reads)
}

/// Runs the fixture in `mode` (its argument) over `input`, under the
/// two-octet preload when `short_reads`; returns stdout.
fn run_fixture(input: &[u8], mode: &str, short_reads: bool) -> String {
    run_capped(input, mode, if short_reads { Some(2) } else { None })
}

/// Runs the fixture in `mode` over `input`, with every positioned read capped
/// at `cap` octets when given; returns stdout.
fn run_capped(input: &[u8], mode: &str, cap: Option<usize>) -> String {
    run_preloaded(input, mode, |dir| {
        cap.map(|cap| short_pread_preload(dir, cap))
    })
}

/// Runs the fixture in `mode` over `input` under the preload `preload` builds
/// in the run's directory, if any; returns stdout.
fn run_preloaded(
    input: &[u8],
    mode: &str,
    preload: impl FnOnce(&Path) -> Option<PathBuf>,
) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command.arg("run").arg(fixture()).arg("--").arg(mode);
    run_command(command, input, preload)
}

/// Runs `command`, one lane of the fixture with its mode, over `input` under
/// the preload `preload` builds in the run's directory, if any; returns stdout.
fn run_command(
    mut command: Command,
    input: &[u8],
    preload: impl FnOnce(&Path) -> Option<PathBuf>,
) -> String {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    std::fs::write(dir.path().join("input.bin"), input).unwrap();
    command
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(dir.path().join("stdout")).unwrap())
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    if let Some(library) = preload(dir.path()) {
        command.env("LD_PRELOAD", library);
    }
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn the fixture");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{command:?} exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "read_range_window: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    let stderr = std::fs::read_to_string(dir.path().join("stderr")).unwrap();
    assert!(status.success(), "{command:?} failed: {status:?}; {stderr}");
    std::fs::read_to_string(dir.path().join("stdout")).unwrap()
}

/// Parses a `complete` line into its chunks as `(offset, octets)`.
fn complete_chunks(line: &str) -> Vec<(usize, String)> {
    let rest = line
        .strip_suffix('\n')
        .and_then(|line| line.strip_prefix("complete"))
        .unwrap_or_else(|| panic!("expected a complete result, got {line:?}"));
    parse_chunks(rest)
}

/// Parses an `eof <reached>` line into the offset reached and its chunks.
fn eof_chunks(line: &str) -> (usize, Vec<(usize, String)>) {
    let rest = line
        .strip_suffix('\n')
        .and_then(|line| line.strip_prefix("eof "))
        .unwrap_or_else(|| panic!("expected an eof result, got {line:?}"));
    let (reached, chunks) = rest.split_once(' ').unwrap_or((rest, ""));
    (
        reached.parse().expect("decimal offset"),
        parse_chunks(chunks),
    )
}

/// Parses space-separated `offset:octets` chunks.
fn parse_chunks(rest: &str) -> Vec<(usize, String)> {
    rest.split(' ')
        .filter(|chunk| !chunk.is_empty())
        .map(|chunk| {
            let (offset, octets) = chunk.split_once(':').expect("offset:octets");
            (offset.parse().expect("decimal offset"), octets.to_string())
        })
        .collect()
}

/// Asserts that `chunks` cover `input[offset..offset + length]` exactly:
/// each chunk starts where the previous one ended, none exceeds `capacity`,
/// the last ends at the range's end, and the octets in order are the slice.
fn assert_covers(
    chunks: &[(usize, String)],
    input: &[u8],
    offset: usize,
    length: usize,
    capacity: usize,
) {
    let mut reached = offset;
    let mut folded = Vec::new();
    for (at, octets) in chunks {
        assert_eq!(*at, reached, "chunk offsets must be contiguous: {chunks:?}");
        assert!(
            !octets.is_empty() && octets.len() <= capacity,
            "chunk length {} outside 1..={capacity}: {chunks:?}",
            octets.len()
        );
        reached += octets.len();
        folded.extend_from_slice(octets.as_bytes());
    }
    assert_eq!(reached, offset + length, "chunks must end at the range end");
    assert_eq!(folded, &input[offset..offset + length]);
}

/// A file longer than the `l` mode's range: letters only, so a chunk's octets
/// contain no separator.
fn long_input() -> Vec<u8> {
    (0..100u8).map(|i| b'a' + i % 26).collect()
}

/// SOURCE: APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER AC-1 (Architect AC-0
/// evt_4h9eft1awhpcw: the bound is the range length, not the first clamped
/// remainder).
/// MEASURED: a 65-octet range, 3 * 16 + 17, from offset 1 of a 100-octet file
/// through a 16-octet buffer; every request is clamped to the buffer.
/// CLAIMED: the result is `ReadRangeComplete`; the step saw every octet of the
/// range once, in order, in chunks no larger than the buffer that start where
/// the previous one ended (durable invariant). The pre-repair bound, the first
/// response's remainder, is 0 here and ends `short 17` after one chunk.
/// GAP: the host answers each clamped request in full; the next row forces
/// one-octet reads.
#[test]
fn range_of_several_windows_completes_through_a_fixed_buffer() {
    let input = long_input();
    let out = run_capped(&input, "long", None);
    let chunks = complete_chunks(&out);
    assert_covers(&chunks, &input, 1, 65, 16);
    assert!(chunks.len() > 4, "the range must cross windows: {chunks:?}");
}

/// SOURCE: AC-1, as reshaped by APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL AC-0
/// (Architect evt_55br77gr8qg4x).
/// MEASURED: the same 65-octet range while every positioned read transfers one
/// octet, so the loop makes 65 reads, all under the 2^54-leaf bound, which
/// does not depend on `length`; the bound's edge is pinned by AC-3's
/// mutation, not by this row.
/// CLAIMED: a range read one octet at a time completes, so the result is
/// `ReadRangeComplete` with 65 one-octet chunks covering the slice (durable
/// invariant).
/// GAP: reads <= length is claimed (Int), measured here and at AC-1.
#[test]
fn one_octet_reads_complete_a_range_at_the_bound() {
    let input = long_input();
    let out = run_capped(&input, "long", Some(1));
    let chunks = complete_chunks(&out);
    // Capacity one: covering 65 octets takes 65 one-octet reads.
    assert_covers(&chunks, &input, 1, 65, 1);
}

/// SOURCE: APP-SYSTEM-IO-READ-RANGE-BOUNDED-FUEL AC-1 (Adversary F1: the
/// loop's memory depends on the buffer, not on the range's length).
/// MEASURED: a request for 10^12 octets from offset 0 of a 65-octet file
/// through a 16-octet buffer. The bridge bound built `length` `Suc` cells
/// before its second read, so this row exceeded its watchdog on base.
/// CLAIMED: the loop reads the file one window at a time and ends
/// `ReadRangeEof` at 65 with every octet once, in order, in chunks no larger
/// than the buffer (durable invariant).
/// GAP: the host transfers each clamped request in full. The row observes
/// that the result arrives within the `RUN` watchdog; it does not measure the
/// process's peak memory.
#[test]
fn huge_range_over_a_short_file_ends_at_eof() {
    let input = &long_input()[..65];
    let out = run_capped(input, "huge", None);
    let (reached, chunks) = eof_chunks(&out);
    assert_eq!(reached, 65, "eof must be at the file's end: {out:?}");
    assert_covers(&chunks, input, 0, 65, 16);
}

/// SOURCE: APP-SYSTEM-IO-POSITIONED-READ-LOOP AC-0 R2, as repaired by
/// APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER.
/// MEASURED: a 9-octet range from offset 1 through a 4-octet buffer.
/// CLAIMED: the loop reads one window at a time and completes, each chunk at
/// its own offset (durable invariant). The pre-repair bound ended
/// `short 5 1:bcde`.
/// GAP: the host transfers each request in one read here; the forced short
/// rows below cover several reads per window.
#[test]
fn range_beyond_buffer_completes_one_window_at_a_time() {
    assert_eq!(read_range(TEN, true, false), "complete 1:bcde 5:fghi 9:j\n");
}

/// MEASURED: the same range through a 16-octet buffer, one host read.
/// CLAIMED: the final chunk, here the only one, reaches the step before the
/// loop completes (durable invariant).
/// GAP: one read size; the forced short rows cover several chunks.
#[test]
fn range_within_buffer_completes_with_its_only_chunk() {
    assert_eq!(read_range(TEN, false, false), "complete 1:bcdefghij\n");
}

/// SOURCE: the range bound, at the capacity's neighbours.
/// MEASURED: the 9-octet range through an 8-octet buffer (`m`), one under the
/// range, and through a 10-octet buffer (`p`), one over, with the 9-octet
/// buffer (`e`) between them.
/// CLAIMED: one octet short of the range takes a second window for the last
/// octet; a buffer equal to or one over the range completes with the whole
/// range in one chunk (durable invariant). The pre-repair bound ended the
/// one-under row `short 9 1:bcdefghi`.
/// GAP: one read per request here; the forced short rows cover several reads
/// per window.
#[test]
fn buffer_one_under_the_range_completes_in_two_windows() {
    assert_eq!(
        run_fixture(TEN, "minus", false),
        "complete 1:bcdefghi 9:j\n"
    );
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
/// CLAIMED: each read advances at least one octet and consumes one step, so
/// the loop completes with every chunk, at its own offset, in order (durable
/// invariant).
/// GAP: a uniform two-octet cap; irregular short sizes are not exercised.
#[test]
fn forced_short_reads_complete_the_range_in_order() {
    assert_eq!(
        read_range(TEN, false, true),
        "complete 1:bc 3:de 5:fg 7:hi 9:j\n"
    );
}

/// SOURCE: APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER AC-0: the bound does not
/// depend on the buffer.
/// MEASURED: the 4-octet buffer under the two-octet cap: every request is
/// clamped to the buffer and then answered short.
/// CLAIMED: the loop completes with five chunks at their own offsets, in
/// order (durable invariant). The pre-repair bound, the first clamped
/// remainder, ended `short 7 1:bc 3:de 5:fg`.
/// GAP: a uniform two-octet cap; irregular short sizes are not exercised.
#[test]
fn forced_short_reads_through_a_narrow_buffer_complete_in_order() {
    assert_eq!(
        read_range(TEN, true, true),
        "complete 1:bc 3:de 5:fg 7:hi 9:j\n"
    );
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

/// SOURCE: CAT-SYSTEM-IO-READ-RANGE-FAILED-STATE AC-1 (Architect ruling
/// evt_46ryesx487kje item 1: `ReadRangeFailed` carries the offset and the
/// state).
/// MEASURED: the 9-octet range from offset 1 through a 4-octet buffer, under
/// QA's APP-COREUTILS-CAT fault: the first read of `input.bin` returns
/// `bcde`, and the second, at offset 5, fails with `EIO`.
/// CLAIMED: the result is `ReadRangeFailed` at 5, the offset of the read that
/// failed, carrying the state the step returned for the chunk before it
/// (durable invariant). An arm that passed the initial state would print
/// `failed 5`; one that passed offset 0 or the range's start would print
/// `failed 0` or `failed 1`.
/// GAP: one failure after one chunk; a failure on the first read, where the
/// state is still the initial one, is not exercised.
#[test]
fn host_failure_after_a_chunk_carries_its_offset_and_state() {
    let out = run_preloaded(TEN, "short", |dir| Some(failing_pread_preload(dir)));
    assert_eq!(out, "failed 5 1:bcde\n");
}

/// SOURCE: LANG-NATIVE-BIND-FUNCTION-PARAMETER-CALL. `readRange` binds a call
/// of its own `step`, which `native-build` refused.
/// MEASURED: the fixture is built once and run natively in every mode, with
/// short reads and a failing read forced as above. Its output is compared with
/// the output each row above requires of `ken run`, or for a long range with
/// that of `ken run` itself.
/// CLAIMED: the native program answers as the interpreter does (durable
/// invariant).
/// GAP: the exit status is success in every case.
#[test]
fn the_native_program_answers_as_the_interpreter_does() {
    let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture())
        .arg(build.path())
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .env_remove("RUST_MIN_STACK")
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    let native = |input: &[u8], mode: &str, cap: Option<usize>| {
        let mut command = Command::new(build.path().join("ken-starter"));
        command.arg(mode);
        run_command(command, input, |dir| {
            cap.map(|cap| short_pread_preload(dir, cap))
        })
    };

    for (input, mode, cap, expected) in [
        (TEN, "short", None, "complete 1:bcde 5:fghi 9:j\n"),
        (TEN, "wide", None, "complete 1:bcdefghij\n"),
        (TEN, "minus", None, "complete 1:bcdefghi 9:j\n"),
        (TEN, "equal", None, "complete 1:bcdefghij\n"),
        (TEN, "plus", None, "complete 1:bcdefghij\n"),
        (TEN, "zero", None, "complete\n"),
        (&b"abcde"[..], "wide", None, "eof 5 1:bcde\n"),
        (TEN, "wide", Some(2), "complete 1:bc 3:de 5:fg 7:hi 9:j\n"),
        (TEN, "short", Some(2), "complete 1:bc 3:de 5:fg 7:hi 9:j\n"),
    ] {
        assert_eq!(
            native(input, mode, cap),
            expected,
            "{mode}, reads capped at {cap:?}"
        );
    }

    let input = long_input();
    for (input, mode, cap) in [
        (&input[..], "long", None),
        (&input[..], "long", Some(1)),
        (&input[..65], "huge", None),
    ] {
        assert_eq!(
            native(input, mode, cap),
            run_capped(input, mode, cap),
            "{mode}, reads capped at {cap:?}"
        );
    }

    let mut failing = Command::new(build.path().join("ken-starter"));
    failing.arg("short");
    assert_eq!(
        run_command(failing, TEN, |dir| Some(failing_pread_preload(dir))),
        "failed 5 1:bcde\n"
    );
}
