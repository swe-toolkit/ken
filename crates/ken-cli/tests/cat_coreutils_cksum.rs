//! APP-COREUTILS-CKSUM-CRC32B: `examples/cksum/cksum.ken` on a real host,
//! through `ken run`.
//!
//! The expected CRCs come from two independent sources: `crc32`, a bitwise
//! Rust reading of the reflected IEEE CRC-32 that does not use the Ken
//! package, and the constants GNU coreutils 9.7 `cksum -a crc32b` printed for
//! the frame's named inputs. Each named row asserts both.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run took 7 to 21 s locally, one run at a time, checking included; the
// longest is the 600-octet file read 61 octets at a time. About six times the
// longest absorbs a shared CI runner.
const RUN: Duration = Duration::from_secs(120);

// The short-read cap for the chunked rows. It is prime, so no boundary falls
// at a multiple of 8 or 32 and the 256-octet file splits into five reads.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cksum/cksum.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs cksum in a fresh directory holding `files`, with `args` as its
/// arguments. A name ending in `/` is created as a directory. `read_cap` caps
/// every positioned read at that many octets; `full_stdout` sends stdout to
/// `/dev/full`, so every write to it fails.
fn run(files: &[(&str, &[u8])], args: &[&str], read_cap: Option<usize>, full_stdout: bool) -> Ran {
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
    eprintln!("cksum {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("cksum exited with a code"),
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

/// The unfinished register after feeding `bytes` to `register`: the
/// reflected IEEE polynomial, one bit at a time, least significant first.
fn update(mut register: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        register ^= u32::from(byte);
        for _ in 0..8 {
            let low = register & 1;
            register >>= 1;
            if low == 1 {
                register ^= 0xEDB8_8320;
            }
        }
    }
    register
}

fn crc32(bytes: &[u8]) -> u32 {
    !update(0xFFFF_FFFF, bytes)
}

/// The value a client prints if it complements the register after every
/// `chunk` octets and carries the complemented register on.
fn finished_per_chunk(bytes: &[u8], chunk: usize) -> u32 {
    bytes
        .chunks(chunk)
        .fold(0xFFFF_FFFF, |register, part| !update(register, part))
}

fn line(crc: u32, bytes: &[u8], name: &str) -> String {
    format!("{crc} {} {name}\n", bytes.len())
}

fn all_octets() -> Vec<u8> {
    (0..=255).collect()
}

/// Bytes whose value changes with position and with each 61-octet read.
fn pattern(length: usize) -> Vec<u8> {
    (0..length)
        .map(|i| ((i * 7 + i / SHORT) % 256) as u8)
        .collect()
}

fn assert_sums(files: &[(&str, &[u8])], args: &[&str], cap: Option<usize>, expected: &str) {
    let ran = run(files, args, cap, false);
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

/// AC-1. Promise class: normative compatibility vector. The four constants
/// are what GNU `cksum -a crc32b` printed for the frame's inputs, and
/// `3421780262` is the standard check value 0xCBF43926; the Rust oracle is
/// asserted to agree with each before the tool is compared. MEASURED: stdout
/// bytes and exit code for each file alone and for all four in one
/// invocation. CLAIMED: the output is GNU's, byte for byte. THE GAP: these
/// files fit in one read, so the chunk carry is the next test's.
#[test]
fn named_inputs_print_gnu_crc32b_lines() {
    let all = all_octets();
    let named: [(&str, &[u8], u32); 4] = [
        ("a.txt", b"abc", 891_568_578),
        ("c.txt", b"123456789", 3_421_780_262),
        ("e.txt", b"", 0),
        ("all.bin", &all, 688_229_491),
    ];
    let files: Vec<(&str, &[u8])> = named.iter().map(|&(n, b, _)| (n, b)).collect();
    let mut every = String::new();
    for &(name, bytes, gnu) in &named {
        assert_eq!(crc32(bytes), gnu, "oracle against GNU for {name}");
        let expected = line(gnu, bytes, name);
        assert_sums(&files, &["-a", "crc32b", name], None, &expected);
        every.push_str(&expected);
    }
    assert_eq!(
        every,
        "891568578 3 a.txt\n3421780262 9 c.txt\n0 0 e.txt\n688229491 256 all.bin\n"
    );
    assert_sums(
        &files,
        &["-a", "crc32b", "a.txt", "c.txt", "e.txt", "all.bin"],
        None,
        &every,
    );
}

/// AC-1, the multi-read row. Promise class: durable invariant. The line
/// equals the CRC of the whole file when every read returns at most 61
/// octets. MEASURED: stdout bytes against the oracle's whole-file CRC, with
/// the fixture shown to separate it from a register finished after each
/// read. CLAIMED: the register is carried unfinished across reads and
/// finished once, so the read size never changes the result. THE GAP: the
/// tool's 4096-octet reads are not exercised here; a file that size takes
/// about a minute locally, and the 64 KiB measurement is the README's.
#[test]
fn the_register_carries_across_short_reads() {
    let all = all_octets();
    let long = pattern(600);
    for bytes in [&all, &long] {
        assert!(bytes.len() > SHORT);
        assert_ne!(
            crc32(bytes),
            finished_per_chunk(bytes, SHORT),
            "the fixture must separate one finish from a finish per read"
        );
    }
    let files: [(&str, &[u8]); 2] = [("all.bin", &all), ("long", &long)];
    assert_sums(
        &files,
        &["-a", "crc32b", "all.bin"],
        Some(SHORT),
        "688229491 256 all.bin\n",
    );
    assert_sums(
        &files,
        &["-a", "crc32b", "long", "all.bin"],
        Some(SHORT),
        &(line(crc32(&long), &long, "long") + &line(crc32(&all), &all, "all.bin")),
    );
}

/// Promise class: durable invariant. `-a crc32b` may be attached, may follow
/// the files, and may repeat; anything else, a missing file list included,
/// is a usage error with exit 2 and no stdout.
#[test]
fn only_the_crc32b_algorithm_is_accepted() {
    let files: [(&str, &[u8]); 1] = [("a.txt", b"abc")];
    for args in [
        &["-acrc32b", "a.txt"][..],
        &["a.txt", "-a", "crc32b"],
        &["-a", "crc32b", "-a", "crc32b", "a.txt"],
    ] {
        assert_sums(&files, args, None, "891568578 3 a.txt\n");
    }
    for args in [
        &[][..],
        &["a.txt"],
        &["-a", "crc32b"],
        &["-a", "md5", "a.txt"],
        &["a.txt", "-a"],
        &["--tag", "-a", "crc32b", "a.txt"],
        &["-a", "crc32b", "-"],
        &["-a", "crc32b", "--", "a.txt"],
    ] {
        let ran = run(&files, args, None, false);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(ran.stderr, b"usage: cksum -a crc32b FILE...\n", "{args:?}");
    }
}

/// AC-2. Promise class: normative compatibility vector; the codes and the
/// message are the scheme of the other example tools. A file that cannot be
/// opened or read is named on stderr, the later files are still summed, and
/// the exit is 1; a failed stdout write exits 3.
#[test]
fn unreadable_files_are_named_and_the_rest_summed() {
    let files: [(&str, &[u8]); 3] = [("a.txt", b"abc"), ("c.txt", b"123456789"), ("dir/", b"")];
    for (missing, message) in [
        ("nope", "cannot read file: nope\n"),
        ("dir", "cannot read file: dir\n"),
    ] {
        let ran = run(
            &files,
            &["-a", "crc32b", "a.txt", missing, "c.txt"],
            None,
            false,
        );
        assert_eq!(ran.code, 1, "{missing}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout),
            "891568578 3 a.txt\n3421780262 9 c.txt\n",
            "{missing}"
        );
        assert_eq!(String::from_utf8_lossy(&ran.stderr), message);
    }

    let full = run(&files, &["-a", "crc32b", "a.txt"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
