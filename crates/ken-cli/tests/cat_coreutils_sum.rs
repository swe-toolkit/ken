//! APP-COREUTILS-SUM: `examples/sum/sum.ken` on a real host, through
//! `ken run`.
//!
//! The expected lines come from two independent sources: a Rust reading of
//! the BSD and System V checksums written from spec/50-stdlib/82-byte-sum.md,
//! which does not use the Ken package, and the lines GNU coreutils 9.7
//! `sum -r` and `sum -s` printed for the frame's named inputs. Each named row
//! asserts both.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run took 7 to 25 s locally, one run at a time, checking included; the
// longest is the four named files in one invocation, 108894 octets of them in
// one file. About five times the longest absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The short-read cap for the chunked rows. It is prime, so the 1025-octet
// file splits into seventeen reads with no boundary at a power of two.
const SHORT: usize = 61;

// The tool's own read size; the named multi-chunk row relies on the
// 108894-octet file taking more than one read of it.
const TOOL_CHUNK: usize = 4096;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sum/sum.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    /// Reads the `FailFor` preload refused.
    refused: usize,
}

/// How the host's positioned reads behave for one run.
#[derive(Clone, Copy)]
enum Reads {
    Whole,
    /// Every read transfers at most this many octets.
    Capped(usize),
    /// Every read of the file with this name fails with EIO.
    FailFor(&'static str),
}

/// Runs sum in a fresh directory holding `files`, with `args` as its
/// arguments. A name ending in `/` is created as a directory. `reads` shapes
/// every positioned read; `full_stdout` sends stdout to `/dev/full`, so every
/// write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], reads: Reads, full_stdout: bool) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        if let Some(name) = name.strip_suffix('/') {
            std::fs::create_dir(dir.path().join(name)).unwrap();
        } else {
            std::fs::write(dir.path().join(name), bytes).unwrap();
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
    match reads {
        Reads::Whole => {}
        Reads::Capped(cap) => {
            command.env("LD_PRELOAD", short_pread_preload(dir.path(), cap));
        }
        Reads::FailFor(name) => {
            command.env("LD_PRELOAD", eio_pread_preload(dir.path(), name));
        }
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
    eprintln!("sum {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("sum exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
        refused: std::fs::read(dir.path().join("refused.log"))
            .map_or(0, |log| log.iter().filter(|&&b| b == b'\n').count()),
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

// A test-side read fault: every `pread`/`pread64` on a descriptor whose path
// ends in `/name` fails with EIO and appends a line to `refused.log`, so a run
// shows that the fault was injected. Other descriptors read normally.
fn eio_pread_preload(dir: &Path, name: &str) -> PathBuf {
    let source = dir.join("eio_pread.c");
    let library = dir.join("libeio_pread.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <sys/types.h>
#include <unistd.h>

static int refused(int fd) {
  char link[64], path[4096];
  snprintf(link, sizeof link, "/proc/self/fd/%d", fd);
  ssize_t n = readlink(link, path, sizeof path - 1);
  if (n < 0) return 0;
  path[n] = 0;
  const char *base = strrchr(path, '/');
  if (!base || strcmp(base + 1, TARGET) != 0) return 0;
  int log = open(LOG, O_WRONLY | O_CREAT | O_APPEND, 0600);
  if (log >= 0) {
    (void)!write(log, "eio\n", 4);
    close(log);
  }
  errno = EIO;
  return 1;
}

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread");
  if (refused(fd)) return -1;
  return next(fd, buf, count, offset);
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  if (refused(fd)) return -1;
  return next(fd, buf, count, offset);
}
"#,
    )
    .unwrap();
    let status = Command::new("cc")
        .arg(format!("-DTARGET=\"{name}\""))
        .arg(format!("-DLOG=\"{}\"", dir.join("refused.log").display()))
        .args(["-shared", "-fPIC", "-o"])
        .arg(&library)
        .arg(&source)
        .arg("-ldl")
        .status()
        .expect("compile the EIO preload");
    assert!(status.success(), "EIO preload compilation failed");
    library
}

/// The BSD state after `bytes`: rotate the 16-bit state right by one, then
/// add the byte modulo 2^16.
fn bsd_from(mut state: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        state = (state >> 1) | ((state & 1) << 15);
        state = (state + u32::from(byte)) & 0xFFFF;
    }
    state
}

/// The System V total after `bytes`, modulo 2^32.
fn sysv_total(total: u32, bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(total, |total, &byte| total.wrapping_add(u32::from(byte)))
}

/// Folds the high half of the total into the low half, twice.
fn sysv_finish(total: u32) -> u32 {
    let r = (total & 0xFFFF) + (total >> 16);
    (r & 0xFFFF) + (r >> 16)
}

fn blocks(size: usize, block: usize) -> usize {
    size.div_ceil(block)
}

fn bsd_line(bytes: &[u8], name: &str) -> String {
    format!(
        "{:05} {:5} {name}\n",
        bsd_from(0, bytes),
        blocks(bytes.len(), 1024)
    )
}

fn sysv_line(bytes: &[u8], name: &str) -> String {
    format!(
        "{} {} {name}\n",
        sysv_finish(sysv_total(0, bytes)),
        blocks(bytes.len(), 512)
    )
}

/// The value a client prints if it restarts the BSD state at zero for every
/// `chunk` octets.
fn bsd_restarted_per_chunk(bytes: &[u8], chunk: usize) -> u32 {
    bytes.chunks(chunk).fold(0, |_, part| bsd_from(0, part))
}

/// The value a client prints if it restarts the System V total at zero for
/// every `chunk` octets.
fn sysv_restarted_per_chunk(bytes: &[u8], chunk: usize) -> u32 {
    bytes
        .chunks(chunk)
        .fold(0, |_, part| sysv_finish(sysv_total(0, part)))
}

/// `seq 1 20000`: the decimal integers from 1 to 20000, one per line.
fn seq_file() -> Vec<u8> {
    (1..=20000)
        .map(|n| format!("{n}\n"))
        .collect::<String>()
        .into_bytes()
}

/// Bytes whose value changes with position and with each 61-octet read.
fn pattern(length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| ((i * 7 + i / SHORT) % 256) as u8)
        .collect()
}

fn assert_sums(files: &[(&str, &[u8])], args: &[&str], cap: Option<usize>, expected: &str) {
    let ran = run(files, args, cap.map_or(Reads::Whole, Reads::Capped), false);
    assert_eq!(
        ran.code,
        0,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        expected,
        "{args:?}, read cap {cap:?}"
    );
    assert!(ran.stderr.is_empty(), "{args:?}");
}

/// AC-1. Promise class: normative compatibility vector. The eight lines are
/// what GNU `sum -r` and `sum -s` printed for the frame's inputs, and the
/// Rust oracle is asserted to agree with each before the tool is compared.
/// MEASURED: stdout bytes and exit code for each small file alone and for
/// all four in one invocation, under each algorithm; the 108894-octet file is
/// longer than one read of the tool, and the oracle shows that restarting the
/// BSD state or the System V total per read would print a different line for
/// it. CLAIMED: the output is GNU's, byte for byte. THE GAP: the boundaries
/// fall where the host's reads end; the next test moves them. Finishing the
/// System V total after every read instead of once is not separated by any
/// row: below a total of 2^32, which takes 16843010 octets, it prints the
/// same line.
#[test]
fn named_inputs_print_gnu_sum_lines() {
    let q = vec![b'q'; 1025];
    let seq = seq_file();
    assert!(seq.len() > TOOL_CHUNK);
    assert_ne!(
        bsd_from(0, &seq),
        bsd_restarted_per_chunk(&seq, TOOL_CHUNK),
        "the fixture must separate a carried state from a restarted one"
    );
    assert_ne!(
        sysv_finish(sysv_total(0, &seq)),
        sysv_restarted_per_chunk(&seq, TOOL_CHUNK),
        "the fixture must separate a carried total from a restarted one"
    );
    let named: [(&str, &[u8], &str, &str); 4] = [
        ("a.txt", b"abc\n", "08288     1 a.txt\n", "304 1 a.txt\n"),
        ("e.txt", b"", "00000     0 e.txt\n", "0 0 e.txt\n"),
        ("q.bin", &q, "00049     2 q.bin\n", "50290 3 q.bin\n"),
        (
            "seq.txt",
            &seq,
            "01918   107 seq.txt\n",
            "52859 213 seq.txt\n",
        ),
    ];
    let files: Vec<(&str, &[u8])> = named.iter().map(|&(n, b, _, _)| (n, b)).collect();
    let mut bsd = String::new();
    let mut sysv = String::new();
    for &(name, bytes, gnu_bsd, gnu_sysv) in &named {
        assert_eq!(bsd_line(bytes, name), gnu_bsd, "oracle against GNU -r");
        assert_eq!(sysv_line(bytes, name), gnu_sysv, "oracle against GNU -s");
        bsd.push_str(gnu_bsd);
        sysv.push_str(gnu_sysv);
    }
    for &(name, _, gnu_bsd, gnu_sysv) in &named[..3] {
        assert_sums(&files, &["-r", name], None, gnu_bsd);
        assert_sums(&files, &["-s", name], None, gnu_sysv);
    }
    let all = ["a.txt", "e.txt", "q.bin", "seq.txt"];
    assert_sums(&files, &[&["-s"][..], &all].concat(), None, &sysv);
    assert_sums(&files, &[&["-r"][..], &all].concat(), None, &bsd);
}

/// AC-1, the short-read row. Promise class: durable invariant. The line
/// equals the oracle's line for the whole file when every read returns at
/// most 61 octets. MEASURED: stdout bytes under both algorithms against the
/// whole-file oracle, with each fixture shown to separate it from a BSD or
/// System V restart per read. CLAIMED: the state is carried across reads, so the read
/// size never changes the result. THE GAP: one read size other than the
/// tool's own.
#[test]
fn the_state_carries_across_short_reads() {
    let q = vec![b'q'; 1025];
    let long = pattern(600);
    for bytes in [&q, &long] {
        assert!(bytes.len() > SHORT);
        assert_ne!(bsd_from(0, bytes), bsd_restarted_per_chunk(bytes, SHORT));
        assert_ne!(
            sysv_finish(sysv_total(0, bytes)),
            sysv_restarted_per_chunk(bytes, SHORT)
        );
    }
    let files: [(&str, &[u8]); 2] = [("q.bin", &q), ("long", &long)];
    assert_sums(
        &files,
        &["-s", "long", "q.bin"],
        Some(SHORT),
        &(sysv_line(&long, "long") + &sysv_line(&q, "q.bin")),
    );
    assert_sums(
        &files,
        &["long", "q.bin"],
        Some(SHORT),
        &(bsd_line(&long, "long") + &bsd_line(&q, "q.bin")),
    );
}

/// Promise class: durable invariant. BSD is the default; `-r` chooses BSD,
/// `-s` and `--sysv` choose System V, options may be clustered and may follow
/// the files, and the last one wins, as GNU 9.7 does. Any other option, a
/// lone dash, `--` and a missing file list are a usage error with exit 2 and
/// no stdout.
#[test]
fn options_choose_the_algorithm() {
    let files: [(&str, &[u8]); 1] = [("a.txt", b"abc\n")];
    for (args, expected) in [
        (&["a.txt"][..], "08288     1 a.txt\n"),
        (&["--sysv", "a.txt"], "304 1 a.txt\n"),
        (&["-rs", "a.txt"], "304 1 a.txt\n"),
        (&["-s", "a.txt", "-r"], "08288     1 a.txt\n"),
    ] {
        assert_sums(&files, args, None, expected);
    }
    for args in [
        &[][..],
        &["-r"],
        &["-"],
        &["--", "a.txt"],
        &["-rx", "a.txt"],
        &["--help", "a.txt"],
    ] {
        let ran = run(&files, args, Reads::Whole, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, b"usage: sum [-r|-s] FILE...\n", "{args:?}");
    }
}

/// APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE AC-1. Promise class: durable
/// invariant. GNU 9.7 accepts any unambiguous abbreviation of `--sysv`, and
/// each chooses System V as `--sysv` does. Adding another long option that
/// begins with `s` would make these ambiguous and turn the rows red, as it
/// should.
#[test]
fn abbreviations_of_sysv_choose_system_v() {
    let files: [(&str, &[u8]); 1] = [("a.txt", b"abc\n")];
    for option in ["--s", "--sy", "--sys"] {
        assert_sums(&files, &[option, "a.txt"], None, "304 1 a.txt\n");
    }
}

/// The tool's own row, the README's named divergence: GNU 9.7 exits 1 for an
/// unknown long option, with its own message. Promise class: durable
/// invariant of this tool's usage scheme.
#[test]
fn an_unknown_long_option_still_prints_usage_and_exits_2() {
    let files: [(&str, &[u8]); 1] = [("a.txt", b"abc\n")];
    for args in [&["--sysvx", "a.txt"][..], &["--bogus", "a.txt"]] {
        let ran = run(&files, args, Reads::Whole, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, b"usage: sum [-r|-s] FILE...\n", "{args:?}");
    }
}

/// Runs `sum NAME` on a name that does not exist and asserts GNU 9.7's line
/// for it, `NAME` spelled `quoted`. GNU was run as `sum -- NAME`; this tool
/// does not accept `--`, and none of these names begins with a dash.
fn missing(name: &str, quoted: &str) {
    let ran = run(&[], &[name], Reads::Whole, false);
    assert_eq!(ran.code, 1, "{name:?}");
    assert!(ran.stdout.is_empty(), "{name:?}");
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        format!("sum: {quoted}: No such file or directory\n")
    );
}

// APP-COREUTILS-DIAGNOSTICS-ONTO-SHELL-ESCAPE AC-1. Promise class for each
// `missing_*` row below: normative compatibility vector. The spelling is
// what GNU coreutils 9.7 `sum -- NAME` printed with `LC_ALL=C`, the same as
// `sha256sum`'s, and GNU's spelling is the contract.

#[test]
fn missing_abc_is_bare() {
    missing("abc", "abc");
}

#[test]
fn missing_a_hash_is_bare() {
    missing("a#", "a#");
}

#[test]
fn missing_a_colon_b_is_single_quoted() {
    missing("a:b", "'a:b'");
}

#[test]
fn missing_its_is_double_quoted() {
    missing("it's", "\"it's\"");
}

/// GNU quotes a brace only when it is the whole name.
#[test]
fn missing_open_brace_is_single_quoted() {
    missing("{", "'{'");
}

#[test]
fn missing_close_brace_is_single_quoted() {
    missing("}", "'}'");
}

#[test]
fn missing_brace_pair_is_bare() {
    missing("{}", "{}");
}

/// AC-2. Promise class: normative compatibility vector. The stderr lines are
/// GNU 9.7's for a missing file and a directory; the exit codes are the
/// scheme of the other example tools. A file that cannot be opened or read
/// is named on stderr, the later files are still summed, and the exit is 1;
/// a failed stdout write exits 3.
#[test]
fn unreadable_files_are_named_and_the_rest_summed() {
    let files: [(&str, &[u8]); 3] = [("a.txt", b"abc\n"), ("e.txt", b""), ("dir/", b"")];
    let ran = run(
        &files,
        &["a.txt", "missing", "dir", "e.txt"],
        Reads::Whole,
        false,
    );
    assert_eq!(ran.code, 1);
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "08288     1 a.txt\n00000     0 e.txt\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "sum: missing: No such file or directory\nsum: dir: Is a directory\n"
    );

    let full = run(&files, &["-s", "a.txt"], Reads::Whole, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}

/// AC-2, a read that fails after the file opened. Promise class: normative
/// compatibility vector; GNU 9.7 printed the same line and exit code with the
/// same error injected by `strace`. MEASURED: with every read of `bad.bin` failing with EIO, the run
/// names it on stderr, still sums the file after it, and exits 1; the preload
/// records that it refused at least one read; without the preload the same
/// invocation sums all three files and exits 0. CLAIMED: a host read error
/// ends only that file. THE GAP: one host error, EIO, on the file's first
/// read.
#[test]
fn a_failed_read_is_named_and_the_rest_summed() {
    let files: [(&str, &[u8]); 3] = [("a.txt", b"abc\n"), ("bad.bin", b"abc\n"), ("e.txt", b"")];
    let args = ["a.txt", "bad.bin", "e.txt"];
    let control = run(&files, &args, Reads::Whole, false);
    assert_eq!(
        control.code,
        0,
        "{:?}",
        String::from_utf8_lossy(&control.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&control.stdout),
        "08288     1 a.txt\n08288     1 bad.bin\n00000     0 e.txt\n"
    );
    assert_eq!(control.refused, 0);

    let ran = run(&files, &args, Reads::FailFor("bad.bin"), false);
    assert!(ran.refused > 0, "the preload must refuse a read of bad.bin");
    assert_eq!(ran.code, 1);
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "08288     1 a.txt\n00000     0 e.txt\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stderr),
        "sum: bad.bin: Input/output error\n"
    );
}
