//! APP-COREUTILS-WC-HEAD: `examples/head/head.ken` on a real host, through
//! `ken run`.
//!
//! The expected output comes from `head`, a Rust reading of spec §77's
//! `head_bytes`, not from the Ken package the tool folds.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took about 8 s locally, checking
// included. This is also the AC-0 wall bound for the sparse-file row: a
// client that kept reading after its last owed line would read 2^24 more
// chunks and not finish inside it.
const RUN: Duration = Duration::from_secs(120);

// The tool's buffer capacity, `chunk_capacity` in head.ken.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the boundary row.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/head/head.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs head in a fresh directory holding `files`, with `args` as its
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
    eprintln!("head: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("head exited with a code"),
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

/// Spec §77 `head_bytes n`: empty for zero; otherwise the input through its
/// `n`th LF, or the whole input if it has fewer.
fn head(n: usize, bytes: &[u8]) -> &[u8] {
    if n == 0 {
        return &[];
    }
    match bytes
        .iter()
        .enumerate()
        .filter(|(_, &b)| b == b'\n')
        .nth(n - 1)
    {
        Some((at, _)) => &bytes[..=at],
        None => bytes,
    }
}

/// Three LFs in the first chunk, the fourth at offset 5000 in the second,
/// and more after it.
fn boundary_fixture() -> Vec<u8> {
    let mut bytes = b"one\ntwo\r\nthree\n".to_vec();
    bytes.resize(5000, b'x');
    bytes.extend_from_slice(b"\nfive\nsix\n");
    bytes.resize(3 * CHUNK, b'y');
    bytes.extend_from_slice(b"\nunterminated");
    bytes
}

/// AC-2. Promise class: durable invariant. head -n 4 prints the input
/// through its fourth LF, which falls in the second chunk, at the natural
/// boundaries and at 61-octet ones. MEASURED: stdout bytes against `head` of
/// the whole file. CLAIMED: the carried allowance makes the chunking
/// invisible. THE GAP: the natural run relies on the host transferring each
/// 4096-octet request in full, which a regular file does, and the capped run
/// on the preload capping every read at 61 octets.
#[test]
fn head_equals_the_whole_file_prefix_at_any_read_boundary() {
    let input = boundary_fixture();
    let fourth = head(4, &input);
    assert!(
        fourth.len() > CHUNK,
        "the fourth LF is past the first chunk"
    );
    assert!(head(3, &input).len() < SHORT);
    for cap in [None, Some(SHORT)] {
        let ran = run_in(
            &[("input", &input)],
            |_| {},
            &["-n", "4", "input"],
            cap,
            false,
        );
        assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(ran.stdout, fourth, "read cap {cap:?}");
        assert!(ran.stderr.is_empty());
    }
}

/// Promise class: durable invariant. The default is ten lines; an input with
/// fewer prints whole, unterminated tail included; zero prints nothing.
#[test]
fn default_short_input_and_zero_lines() {
    let lines: Vec<u8> = (0..12)
        .flat_map(|i| format!("line {i}\n").into_bytes())
        .collect();
    let ten = run(&[("input", &lines)], &["input"]);
    assert_eq!((ten.code, ten.stdout.as_slice()), (0, head(10, &lines)));

    let short = b"a\nb\nno newline".to_vec();
    let whole = run(&[("input", &short)], &["-n", "5", "input"]);
    assert_eq!((whole.code, whole.stdout), (0, short));

    let zero = run(&[("input", &lines)], &["-n", "0", "input"]);
    assert_eq!(zero.code, 0);
    assert!(zero.stdout.is_empty() && zero.stderr.is_empty());
}

/// AC-2, the stop (AC-0). Promise class: durable invariant. The five owed
/// lines are in the first chunk of a 2^36-octet sparse file. MEASURED: head
/// prints exactly them and exits 0 within `RUN`. CLAIMED: no read starts
/// after the allowance reaches zero. THE GAP: the read count is not
/// observed; a client that read on would need 2^24 more reads of 4096
/// octets, which the wall bound refuses (the AC-0 mutation of
/// `head_continue` is killed by it).
#[test]
fn no_read_follows_the_last_owed_line() {
    let lines = b"1\n22\n333\n4444\n55555\n666666\n".to_vec();
    let ran = run_in(
        &[("sparse", &lines)],
        |dir| {
            File::options()
                .write(true)
                .open(dir.join("sparse"))
                .unwrap()
                .set_len(1 << 36)
                .unwrap()
        },
        &["-n", "5", "sparse"],
        None,
        false,
    );
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert_eq!(ran.stdout, b"1\n22\n333\n4444\n55555\n");
}

/// AC-4 of APP-COREUTILS-TAIL-CUT. Promise class: durable invariant. At zero
/// lines head opens the file and makes no read, so a directory, which opens
/// but fails to read, exits 0 with nothing on either stream (spec §77.2.1).
/// MEASURED: exit code and both streams on a directory operand. CLAIMED: no
/// read starts at zero allowance. THE GAP: the read is observed only through
/// its failure on a directory; at -n 1 the same operand exits 1.
#[test]
fn zero_lines_make_no_read_of_a_directory() {
    let make_dir = |dir: &Path| std::fs::create_dir(dir.join("d")).unwrap();
    let zero = run_in(&[], make_dir, &["-n", "0", "d"], None, false);
    assert_eq!(zero.code, 0, "{:?}", String::from_utf8_lossy(&zero.stderr));
    assert!(zero.stdout.is_empty() && zero.stderr.is_empty());

    let one = run_in(&[], make_dir, &["-n", "1", "d"], None, false);
    assert_eq!(one.code, 1);
    assert_eq!(one.stderr, b"cannot read file: d\n");
}

/// Promise class: normative compatibility vector. N is decimal and at most
/// 100000, the ceiling the unary allowance sets; above it, or not a decimal,
/// is an invalid invocation.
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

    let padded = run(&[("input", &input)], &["-n", "0001", "input"]);
    assert_eq!((padded.code, padded.stdout.as_slice()), (0, &b"a\n"[..]));
}

/// AC-3. Promise class: normative compatibility vector; the exit codes and
/// messages are tree_verify's scheme. 2 for an invalid invocation, 1 for an
/// unreadable file (also at -n 0, which opens the file), 3 when stdout fails.
#[test]
fn exit_codes_follow_the_tree_verify_scheme() {
    for args in [&[][..], &["a", "b"], &["-n", "3"], &["-n", "3", "a", "b"]] {
        let usage = run(&[("a", b"x\n")], args);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: head [-n N] FILE\n");
    }
    for args in [&["missing"][..], &["-n", "0", "missing"]] {
        let missing = run(&[], args);
        assert_eq!(missing.code, 1, "{args:?}");
        assert!(missing.stdout.is_empty());
        assert_eq!(missing.stderr, b"cannot read file: missing\n");
    }
    let full = run_in(&[("a", b"x\n")], |_| {}, &["a"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
