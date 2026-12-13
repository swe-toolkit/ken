//! APP-COREUTILS-SORT-UNIQ: `examples/sort/sort.ken` on a real host, through
//! `ken run`.
//!
//! The expected order is a constant recorded from `LC_ALL=C sort` on the
//! fixture's bytes, not computed from the Ken packages the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took about 10 s locally, checking
// included. Twelve times that absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in sort.ken. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the order row. It is prime, so
// its boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sort/sort.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs sort in a fresh directory holding `files`, with `args` as its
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
    eprintln!("sort: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("sort exited with a code"),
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

fn filler(n: u8) -> Vec<u8> {
    let mut record = format!("filler {n} ").into_bytes();
    record.extend(b"0123456789".repeat(110));
    record
}

/// The fixture's records in file order, without their LFs. Four long
/// records come first, so the fourth spans offset 4096 and every short one
/// lies in the second buffer. `ab` is a prefix of `ab\x01`, `ab\tq` and
/// `abc`; `\x01` and `\t` sort below LF after that common prefix; `b\xc3\xa9`
/// carries bytes above 0x7f; the empty record is a blank line; the last
/// record, `aa`, is unterminated.
fn records() -> Vec<Vec<u8>> {
    let mut records = vec![filler(2), filler(0), filler(3), filler(1)];
    for short in [
        &b"abc"[..],
        b"ab\x01",
        b"",
        b"ab",
        b"b\xc3\xa9",
        b"B",
        b"ab\tq",
        b"a\r",
        b"ab",
        b"aa",
    ] {
        records.push(short.to_vec());
    }
    records
}

/// The records joined by LF, with no LF after the last.
fn fixture() -> Vec<u8> {
    records().join(&b"\n"[..])
}

/// `LC_ALL=C sort` on `fixture()`, as indices into `records()`: the
/// empty record, `B`, `a\r`, `aa`, `ab`, `ab`, `ab\x01`, `ab\tq`, `abc`,
/// `b\xc3\xa9`, then the fillers 0 to 3. The two `ab` records are equal, so
/// their relative order does not show in the output.
const SORTED: [usize; 14] = [6, 9, 11, 13, 7, 12, 5, 10, 4, 8, 1, 3, 0, 2];

/// Each record named by `order`, followed by one LF.
fn emitted(records: &[Vec<u8>], order: &[usize]) -> Vec<u8> {
    order
        .iter()
        .flat_map(|&i| records[i].iter().copied().chain([b'\n']))
        .collect()
}

/// What a client that compared records with their LF kept would print: the
/// unterminated last record has no LF to keep.
fn lf_kept_order(records: &[Vec<u8>]) -> Vec<usize> {
    let last = records.len() - 1;
    let key = |i: usize| {
        let mut key = records[i].clone();
        if i != last {
            key.push(b'\n');
        }
        key
    };
    let mut order: Vec<usize> = (0..records.len()).collect();
    order.sort_by_key(|&i| key(i));
    order
}

/// AC-1. Promise class: normative compatibility vector; the order is the
/// contract, `LC_ALL=C sort` on these bytes. MEASURED: stdout against the
/// recorded order, at the natural 4096-octet boundaries and at 61-octet
/// ones. CLAIMED: sort prints the file's records, each without its LF, in
/// byte order, wherever the reads split them. THE GAP: the order constant
/// was recorded from one coreutils `sort` on one host; the fixture's
/// discriminators below are what make it separate the LF-kept order and a
/// one-buffer read from the contract.
#[test]
fn output_is_the_byte_order_of_the_records_without_their_lf() {
    let records = records();
    let input = fixture();
    assert!(input.len() > CHUNK, "the fixture must span two buffers");
    assert!(
        !input.ends_with(b"\n"),
        "the last record must be unterminated"
    );
    assert_ne!(
        lf_kept_order(&records)
            .iter()
            .map(|&i| &records[i])
            .collect::<Vec<_>>(),
        SORTED.iter().map(|&i| &records[i]).collect::<Vec<_>>(),
        "the fixture must separate the LF-kept order from the contract"
    );
    let expected = emitted(&records, &SORTED);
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
/// sort prints nothing and succeeds; a file of one LF has one empty record.
#[test]
fn empty_file_prints_nothing() {
    let ran = run(&[("empty", b"")], &["empty"], None, false);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty());
    assert!(ran.stderr.is_empty());

    let blank = run(&[("blank", b"\n")], &["blank"], None, false);
    assert_eq!(
        blank.code,
        0,
        "{:?}",
        String::from_utf8_lossy(&blank.stderr)
    );
    assert_eq!(blank.stdout, b"\n");
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// messages are wc's scheme. 2 for an invalid invocation, 1 for an
/// unreadable file, 3 when stdout fails.
#[test]
fn exit_codes_follow_the_wc_scheme() {
    for args in [&[][..], &["here", "here"][..]] {
        let usage = run(&[("here", b"b\na\n")], args, None, false);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: sort FILE\n");
    }

    let missing = run(&[], &["missing"], None, false);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, b"cannot read file: missing\n");

    let full = run(&[("here", b"b\na\n")], &["here"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
