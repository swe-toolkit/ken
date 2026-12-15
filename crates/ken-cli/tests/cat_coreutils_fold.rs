//! APP-COREUTILS-FOLD: `examples/fold/fold.ken` on a real host, through
//! `ken run`.
//!
//! Every expected output is a constant, or is built in this file from a
//! stated layout. Each was compared with GNU coreutils 9.7 `LC_ALL=C fold`
//! on the same input when the row was written; none is computed from the Ken
//! package the tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The per-run wall bound. A small run took about 9 s locally, nearly all of
// it checking the program; the long-line rows took 43 to 56 s with the
// test's own threads in parallel. The bound leaves room for parallel test threads and slower CI
// runners.
const RUN: Duration = Duration::from_secs(300);

// The tool's buffer capacity, `chunk_capacity` in fold.ken.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the blank-cut row.
const SHORT: usize = 61;

// GNU's default width.
const DEFAULT_WIDTH: usize = 80;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/fold/fold.ken")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs fold in a fresh directory holding `files`, with `args` as its
/// arguments. A name ending in `/` is created as a directory instead.
/// `read_cap` caps every positioned read at that many octets;
/// `full_stdout` sends stdout to `/dev/full`, so every write to it fails.
fn run_with(
    files: &[(&str, &[u8])],
    args: &[&str],
    read_cap: Option<usize>,
    full_stdout: bool,
) -> Ran {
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
    eprintln!(
        "fold {args:?} cap {read_cap:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("fold exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_with(files, args, None, false)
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

fn assert_prints(ran: &Ran, expected: &[u8], row: &str) {
    assert_eq!(
        ran.code,
        0,
        "{row}: {:?}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(expected),
        "{row}"
    );
    assert!(ran.stdout == expected, "{row}: stdout bytes differ");
    assert!(ran.stderr.is_empty(), "{row}");
}

/// `line` cut into consecutive pieces of `width` bytes, joined by LF.
fn hard_folded(line: &[u8], width: usize) -> Vec<u8> {
    line.chunks(width).collect::<Vec<_>>().join(&b'\n')
}

/// AC-1. Promise class: normative compatibility vector; each expected output
/// is `LC_ALL=C fold` on the same input, as measured for the frame. A line of
/// exactly the width gets no inserted LF; `-s` breaks after the last blank
/// that fits and keeps a run of blanks on the left; without a blank `-s`
/// cuts at the width; an unterminated last line gets no LF; HT is one byte.
#[test]
fn frame_rows_match_gnu() {
    let rows: [(&[&str], &[u8], &[u8]); 7] = [
        (&["-b", "-w", "5"], b"abcde\nabcdef\n", b"abcde\nabcde\nf\n"),
        (&["-b", "-s", "-w", "4"], b"ab  cdefgh", b"ab  \ncdef\ngh"),
        (&["-b", "-s", "-w", "3"], b"abc def", b"abc\n \ndef"),
        (&["-b", "-s", "-w", "3"], b"abcdefgh", b"abc\ndef\ngh"),
        (&["-b", "-w", "3"], b"abcdefg", b"abc\ndef\ng"),
        (&["-b", "-w", "8"], b"a\tbcdefghij\n", b"a\tbcdefg\nhij\n"),
        (&["-b"], b"", b""),
    ];
    for (options, input, expected) in rows {
        let mut args = options.to_vec();
        args.push("input");
        let ran = run(&[("input", input)], &args);
        assert_prints(&ran, expected, &format!("{args:?} on {input:?}"));
    }
}

/// AC-1. Promise class: normative compatibility vector; GNU's default width
/// is 80, so a 200-byte line prints lines of 80, 80 and 40 bytes. A tool
/// defaulting to any other width cuts elsewhere.
#[test]
fn default_width_is_80() {
    let line = vec![b'x'; 200];
    let mut input = line.clone();
    input.push(b'\n');
    let mut expected = hard_folded(&line, DEFAULT_WIDTH);
    expected.push(b'\n');
    let ran = run(&[("input", &input)], &["-b", "input"]);
    assert_prints(&ran, &expected, "-b on 200 bytes");
}

// The long-line fixture: a 13-byte line, then one line of `WORDS` copies of
// `WORD` (24 bytes ending in its only blank), then an unterminated `tail`.
const LEAD: &[u8] = b"zzzzzzzzzzzz\n";
const WORD: &[u8] = b"abcdefghijklmnopqrstuvw ";
const WORDS: usize = 175;
const LONG_WIDTH: usize = 30;
const TAIL: &[u8] = b"tail";

fn long_line() -> Vec<u8> {
    WORD.repeat(WORDS)
}

fn long_fixture() -> Vec<u8> {
    [LEAD, &long_line(), b"\n", TAIL].concat()
}

/// AC-1. Promise class: normative compatibility vector; the expected bytes are
/// `LC_ALL=C fold -b -s -w 30` of the fixture: each output line of the long
/// line is one `WORD`, cut after its blank, as the next word would overflow
/// the width.
/// MEASURED: stdout bytes against the expected layout, at the natural
/// 4096-octet reads and at 61-octet ones. CLAIMED: the carried state makes
/// read boundaries invisible to the blank cut. THE GAP: at the natural reads
/// the segment holding offset 4096 has its blank before that offset and the
/// byte that forces the cut after it (asserted below), so the cut uses a
/// blank from the previous read; the capped run puts dozens of boundaries
/// inside the line, relying on the preload. A client that reset the state at
/// each read loses the pending bytes there.
#[test]
fn blank_cut_crosses_read_boundaries() {
    let input = long_fixture();
    let segment_start = LEAD.len() + (CHUNK - LEAD.len()) / WORD.len() * WORD.len() - WORD.len();
    let blank = segment_start + WORD.len() - 1;
    let forced = segment_start + LONG_WIDTH;
    assert!(blank < CHUNK && CHUNK <= forced && LEAD.len() + long_line().len() > CHUNK);
    let expected = [LEAD, &[WORD, b"\n"].concat().repeat(WORDS), TAIL].concat();
    for cap in [None, Some(SHORT)] {
        let ran = run_with(
            &[("input", &input)],
            &["-b", "-s", "-w", "30", "input"],
            cap,
            false,
        );
        assert_prints(&ran, &expected, &format!("-s -w 30, read cap {cap:?}"));
    }
}

/// AC-1. Promise class: normative compatibility vector; the expected bytes are
/// `LC_ALL=C fold -b -w 30` of the fixture: the long line is cut every 30
/// bytes. Its length is a multiple of 30, so its last piece is followed by
/// the input's LF alone. At offset 4096 three bytes of the current piece are
/// pending and cross into the next read.
#[test]
fn width_cut_crosses_a_read_boundary() {
    let input = long_fixture();
    assert!((CHUNK - LEAD.len()) % LONG_WIDTH != 0);
    let expected = [LEAD, &hard_folded(&long_line(), LONG_WIDTH), b"\n", TAIL].concat();
    let ran = run(&[("input", &input)], &["-b", "-w", "30", "input"]);
    assert_prints(&ran, &expected, "-w 30 on the long line");
}

/// AC-1. Promise class: normative compatibility vector; the expected bytes are
/// `LC_ALL=C fold -b -w 16` of the 256 octet values in order. Octet 10 is LF
/// and ends the first line; the remaining octets are cut every 16 bytes, and
/// the last line is unterminated.
#[test]
fn all_octets_fold_at_16() {
    let input: Vec<u8> = (0..=255).collect();
    let newline = input.iter().position(|&b| b == b'\n').unwrap();
    let expected = [&input[..=newline], &hard_folded(&input[newline + 1..], 16)].concat();
    let ran = run(&[("input", &input)], &["-b", "-w", "16", "input"]);
    assert_prints(&ran, &expected, "-w 16 on all octets");
}

/// Promise class: normative compatibility vector; each expected output is
/// `LC_ALL=C fold` with the same arguments. Options come in any order, the
/// width may be attached to `-w`, the last `-w` wins, and leading zeros are
/// accepted.
#[test]
fn options_come_in_any_order() {
    let rows: [(&[&str], &[u8], &[u8]); 3] = [
        (&["-s", "-w4", "-b"], b"ab  cdefgh", b"ab  \ncdef\ngh"),
        (
            &["-b", "-w", "4", "-w", "5"],
            b"abcde\nabcdef\n",
            b"abcde\nabcde\nf\n",
        ),
        (&["-b", "-w", "04"], b"abcdefg", b"abcd\nefg"),
    ];
    for (options, input, expected) in rows {
        let mut args = options.to_vec();
        args.push("input");
        let ran = run(&[("input", input)], &args);
        assert_prints(&ran, expected, &format!("{args:?}"));
    }
}

/// AC-1. Promise class: normative compatibility vector; each expected output
/// is `LC_ALL=C fold -b -w N` of `ab` LF `abcdefgh`, whose longest line is
/// its unterminated last one, of 8 bytes. The tool folds at N or at one more
/// than the longest line, whichever is smaller, so the rows cover both: N of
/// 7 and 8 at or below the longest line, 100001 above it. A first read that
/// missed the unterminated line would fold at 3 there. GNU refuses
/// `99999999999999999999` as beyond its size type; the frame has the tool
/// accept any positive decimal, and the output is the input, as at 100001.
#[test]
fn width_has_no_ceiling() {
    let input: &[u8] = b"ab\nabcdefgh";
    let rows: [(&str, &[u8]); 4] = [
        ("7", b"ab\nabcdefg\nh"),
        ("8", input),
        ("100001", input),
        ("99999999999999999999", input),
    ];
    for (width, expected) in rows {
        let ran = run(&[("input", input)], &["-b", "-w", width, "input"]);
        assert_prints(&ran, expected, &format!("-w {width}"));
    }
}

/// AC-2. Promise class: normative compatibility vector; the exit codes and
/// messages are head's scheme. 2 with the usage line for an invalid
/// invocation, including a missing `-b`, a width that is zero or not decimal,
/// and any unsupported option; 1 for a missing file or one that opens but
/// cannot be read, named; 3 when stdout fails.
#[test]
fn exit_codes_follow_the_head_scheme() {
    let files: &[(&str, &[u8])] = &[("a", b"abcdef\n"), ("b", b"x\n")];
    for args in [
        &[][..],
        &["a"],
        &["-s", "a"],
        &["-b"],
        &["-b", "a", "b"],
        &["-b", "-w", "0", "a"],
        &["-b", "-w", "x", "a"],
        &["-b", "-w", "", "a"],
        &["-b", "a", "-w"],
        &["-b", "-q", "a"],
        &["-bs", "a"],
        &["-b", "-5", "a"],
        &["-b", "--", "a"],
        &["-b", "-"],
    ] {
        let ran = run(files, args);
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            "usage: fold -b [-s] [-w N] FILE\n",
            "{args:?}"
        );
    }
    let with_dir: &[(&str, &[u8])] = &[("d/", b"")];
    for (files, name) in [(&[][..], "missing"), (with_dir, "d")] {
        let ran = run(files, &["-b", name]);
        assert_eq!(ran.code, 1, "{name}");
        assert!(ran.stdout.is_empty(), "{name}");
        assert_eq!(
            String::from_utf8_lossy(&ran.stderr),
            format!("cannot read file: {name}\n")
        );
    }

    let full = run_with(files, &["-b", "a"], None, true);
    assert_eq!(full.code, 3, "{:?}", String::from_utf8_lossy(&full.stderr));
}
