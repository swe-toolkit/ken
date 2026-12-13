//! APP-COREUTILS-TAIL-CUT: `examples/tail/tail.ken` on a real host, through
//! `ken run`.
//!
//! The expected outputs were recorded from `LC_ALL=C tail -n N` (GNU coreutils
//! 9.7) on the same fixtures, not computed from the Ken package the tool folds.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The slowest run of this tool on these fixtures took about 17 s locally,
// checking included, with the rows of this file running in parallel.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in tail.ken.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the boundary row.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tail/tail.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs tail in a fresh directory holding `files`, with `args` as its
/// arguments. `prepare` may change the directory before the run.
/// `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_in(
    files: &[(&str, &[u8])],
    prepare: impl FnOnce(&Path),
    args: &[&str],
    read_cap: Option<usize>,
    full_stdout: bool,
) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    prepare(dir.path());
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
    eprintln!("tail: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("tail exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_in(files, |_| {}, args, None, false)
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

/// The AC-1 fixture: 409 ten-octet lines that end at offset 4090, then a line
/// that straddles the 4096-octet buffer boundary, a line holding only a CR,
/// and an unterminated last line. The lines are short because the pending
/// line costs time quadratic in its length in the evaluator; see the README.
fn boundary_fixture() -> Vec<u8> {
    let mut bytes: Vec<u8> = (0..409)
        .flat_map(|i| format!("line {i:04}\n").into_bytes())
        .collect();
    bytes.extend_from_slice(b"straddle\n\r\nend");
    bytes
}

/// `LC_ALL=C tail -n 3` of `boundary_fixture()`, and of the same bytes with a
/// final LF.
const LAST_THREE: &[u8] = b"straddle\n\r\nend";
const LAST_THREE_LF: &[u8] = b"straddle\n\r\nend\n";

/// AC-1. Promise class: normative compatibility vector; the bytes are GNU
/// tail's on the same input. MEASURED: stdout of `tail -n 3` against the
/// recorded output, with and without a final LF, at natural read boundaries
/// and at 61-octet ones. CLAIMED: the client carries one TailState across
/// every chunk, so the read boundaries do not change the output. THE GAP: the
/// natural run relies on the host transferring each 4096-octet request in
/// full, as a regular file does; a client that restarted the state at each
/// read would print only what follows offset 4096, "le\n\r\nend".
#[test]
fn tail_equals_the_last_lines_at_any_read_boundary() {
    let unterminated = boundary_fixture();
    let straddle = unterminated.len() - LAST_THREE.len();
    assert!(straddle < CHUNK && CHUNK < straddle + b"straddle\n".len());
    let mut terminated = unterminated.clone();
    terminated.push(b'\n');
    for (input, expected) in [(&unterminated, LAST_THREE), (&terminated, LAST_THREE_LF)] {
        assert!(input.ends_with(expected));
        for cap in [None, Some(SHORT)] {
            let ran = run_in(
                &[("input", input)],
                |_| {},
                &["-n", "3", "input"],
                cap,
                false,
            );
            assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
            assert_eq!(ran.stdout, expected, "read cap {cap:?}");
            assert!(ran.stderr.is_empty());
        }
    }
}

/// AC-1. Promise class: durable invariant. Zero prints nothing; an N above
/// the line count prints the whole file; the default is ten lines.
#[test]
fn zero_lines_more_lines_than_the_file_and_the_default() {
    let input = boundary_fixture();
    let zero = run(&[("input", &input)], &["-n", "0", "input"]);
    assert_eq!(zero.code, 0);
    assert!(zero.stdout.is_empty() && zero.stderr.is_empty());

    // Few lines: the kept lines cost time cubic in their count when N is
    // above it; see the README.
    let short = b"a\nb\nno newline".to_vec();
    let whole = run(&[("input", &short)], &["-n", "5", "input"]);
    assert_eq!((whole.code, whole.stdout), (0, short));

    let lines: Vec<u8> = (0..12)
        .flat_map(|i| format!("line {i}\n").into_bytes())
        .collect();
    let ten = run(&[("input", &lines)], &["input"]);
    assert_eq!(ten.code, 0);
    assert_eq!(ten.stdout, &lines[b"line 0\nline 1\n".len()..]);
}

/// AC-3. Promise class: durable invariant. An empty file has no lines.
#[test]
fn empty_file_prints_nothing() {
    let ran = run(&[("input", b"")], &["input"]);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty());
}

/// AC-3. Promise class: normative compatibility vector. N is decimal and at
/// most 100000, as for head; above it, or not a decimal, is an invalid
/// invocation.
#[test]
fn line_count_ceiling() {
    let input = b"a\nb\n".to_vec();
    let at = run(&[("input", &input)], &["-n", "100000", "input"]);
    assert_eq!((at.code, at.stdout), (0, input.clone()));

    let over = run(&[("input", &input)], &["-n", "100001", "input"]);
    assert_eq!(over.code, 2);
    assert!(over.stdout.is_empty());
    assert_eq!(over.stderr, b"line count exceeds 100000\n");

    let word = run(&[("input", &input)], &["-n", "ten", "input"]);
    assert_eq!(word.code, 2);
    assert_eq!(word.stderr, b"invalid line count: ten\n");
}

/// AC-3. Promise class: normative compatibility vector; head's scheme. 2 for
/// an invalid invocation, 1 for an unreadable file, 3 when stdout fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    for args in [&[][..], &["a", "b"], &["-n", "3"], &["-n", "3", "a", "b"]] {
        let usage = run(&[("a", b"x\n")], args);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: tail [-n N] FILE\n");
    }
    let missing = run(&[], &["missing"]);
    assert_eq!(missing.code, 1);
    assert!(missing.stdout.is_empty());
    assert_eq!(missing.stderr, b"cannot read file: missing\n");

    let directory = run_in(
        &[],
        |dir| std::fs::create_dir(dir.join("d")).unwrap(),
        &["d"],
        None,
        false,
    );
    assert_eq!(directory.code, 1);
    assert_eq!(directory.stderr, b"cannot read file: d\n");

    let full = run_in(&[("a", b"x\n")], |_| {}, &["a"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
