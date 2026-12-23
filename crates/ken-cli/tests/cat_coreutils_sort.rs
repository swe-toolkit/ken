//! `examples/sort/sort.ken.md` on a real host, through `ken run`.
//!
//! Every expected output is a constant recorded from GNU `sort` 9.7 with
//! `LC_ALL=C` on the fixture's bytes, not computed from the Ken packages the
//! tool calls.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures took 12 to 35 s on a busy shared machine,
// checking included. The watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The tool's buffer capacity, `chunk_capacity` in sort.ken.md. A full-transfer
// host splits a file at these offsets.
const CHUNK: usize = 4096;

// The short-read cap for the second run of the order row. It is prime, so
// its boundaries fall inside records.
const SHORT: usize = 61;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sort/sort.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Runs sort in a fresh directory holding `files`, with `args` as its
/// arguments and nothing on stdin.
fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_with(files, args, b"", None, Out::Kept)
}

/// Where a run's stdout goes.
#[derive(Clone, Copy, Debug)]
enum Out {
    Kept,
    /// `/dev/full`, so every write fails with ENOSPC.
    Full,
    /// A stream whose other end is closed, so every write fails with EPIPE.
    NoReader,
}

/// Runs sort with `stdin` on standard input. `read_cap` caps every
/// positioned read at that many octets, and `to` says where stdout goes. The
/// directory also holds an empty directory `d`.
fn run_with(
    files: &[(&str, &[u8])],
    args: &[&str],
    stdin: &[u8],
    read_cap: Option<usize>,
    to: Out,
) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    std::fs::create_dir(dir.path().join("d")).unwrap();
    std::fs::write(dir.path().join("stdin"), stdin).unwrap();
    let stdout: Stdio = match to {
        Out::Kept => File::create(dir.path().join("stdout")).unwrap().into(),
        Out::Full => File::options()
            .write(true)
            .open("/dev/full")
            .unwrap()
            .into(),
        Out::NoReader => {
            let (writer, reader) = UnixStream::pair().unwrap();
            drop(reader);
            OwnedFd::from(writer).into()
        }
    };
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(tool())
        .arg("--")
        .args(args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(File::open(dir.path().join("stdin")).unwrap())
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
    eprintln!("sort {args:?}: {:?} (watchdog {RUN:?})", started.elapsed());
    Ran {
        code: status.code().expect("sort exited with a code"),
        stdout: match to {
            Out::Kept => std::fs::read(dir.path().join("stdout")).unwrap(),
            Out::Full | Out::NoReader => Vec::new(),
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

/// Promise class: normative compatibility vector; the order is the contract,
/// `LC_ALL=C sort` on these bytes. MEASURED: stdout against the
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
        let ran = run_with(&[("input", &input)], &["input"], b"", cap, Out::Kept);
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

/// Promise class: durable invariant. An empty file has no records, so
/// sort prints nothing and succeeds; a file of one LF has one empty record.
#[test]
fn empty_file_prints_nothing() {
    let ran = run(&[("empty", b"")], &["empty"]);
    assert_eq!(ran.code, 0, "{:?}", String::from_utf8_lossy(&ran.stderr));
    assert!(ran.stdout.is_empty());
    assert!(ran.stderr.is_empty());

    let blank = run(&[("blank", b"\n")], &["blank"]);
    assert_eq!(
        blank.code,
        0,
        "{:?}",
        String::from_utf8_lossy(&blank.stderr)
    );
    assert_eq!(blank.stdout, b"\n");
}

/// The frame's eighteen lines, in input order.
const MEASURED: &[u8] =
    b"10\n9\n-3\n+4\nabc\n\n 2\n09\n1.5\n1.25\n-0\n0\n1,000\n2x\n-\n--5\n.5\n9\n";

/// Asserts that sort succeeds, prints `expected` and leaves stderr empty.
/// `|` stands for LF in `expected`.
fn assert_sorted(ran: &Ran, expected: &str) {
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout).replace('\n', "|"),
        expected,
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(ran.code, 0);
    assert!(ran.stderr.is_empty());
}

/// Promise class of the six rows below: normative compatibility vector; the
/// output of GNU `sort` on `MEASURED` is the contract.
fn measured_row(option: &str, expected: &str) {
    assert_sorted(&run(&[("in", MEASURED)], &[option, "in"]), expected);
}

/// The lines whose number is zero are ordered by their bytes, so the empty
/// line moves in front of `+4` and `abc` behind `0`.
#[test]
fn numeric_order_breaks_ties_by_bytes() {
    measured_row(
        "-n",
        "-3||+4|-|--5|-0|0|abc|.5|1,000|1.25|1.5| 2|2x|09|9|9|10|",
    );
}

/// The reverse of the row above, line by line: `-r` turns the comparison of
/// bytes around too.
#[test]
fn reverse_turns_the_tie_break_around() {
    measured_row(
        "-rn",
        "10|9|9|09|2x| 2|1.5|1.25|1,000|.5|abc|0|-0|--5|-|+4||-3|",
    );
}

/// One line for each number, the first in the input: `+4` for zero, ` 2`
/// before `2x` and `9` before `09`.
#[test]
fn unique_keeps_the_first_line_of_each_number() {
    measured_row("-un", "-3|+4|.5|1,000|1.25|1.5| 2|9|10|");
}

/// The same nine lines in reverse: `-r` does not change which line is kept.
#[test]
fn unique_keeps_the_first_line_under_reverse() {
    measured_row("-run", "10|9| 2|1.5|1.25|1,000|.5|+4|-3|");
}

#[test]
fn reverse_alone_is_the_reverse_byte_order() {
    measured_row(
        "-r",
        "abc|9|9|2x|10|1.5|1.25|1,000|09|0|.5|-3|-0|--5|-|+4| 2||",
    );
}

#[test]
fn unique_alone_drops_equal_lines() {
    measured_row(
        "-u",
        "| 2|+4|-|--5|-0|-3|.5|0|09|1,000|1.25|1.5|10|2x|9|abc|",
    );
}

/// Promise class: normative compatibility vector, recorded from GNU. The
/// lines vary what the measured rows hold fixed: negative numbers of
/// different lengths and fractions, blanks before a sign, leading and
/// trailing zeros, a lone sign and point, an exponent, and numbers too long
/// for a machine word that differ in their last digit.
#[test]
fn numbers_compare_by_value_at_any_length() {
    let lines = b"123456789012345678901234567891\n-1.25\n-10\n12.000\n\t-1.2\n\
        123456789012345678901234567890\n00012\n-.\n1e2\n-.5\n.\n12\n-9\n0.05\n0.5\n-\n";
    let forward = run(&[("in", lines)], &["-n", "in"]);
    assert_sorted(
        &forward,
        "-10|-9|-1.25|\t-1.2|-.5|-|-.|.|0.05|0.5|1e2|00012|12|12.000|\
         123456789012345678901234567890|123456789012345678901234567891|",
    );
    let reverse = run(&[("in", lines)], &["-nr", "in"]);
    assert_sorted(
        &reverse,
        "123456789012345678901234567891|123456789012345678901234567890|\
         12.000|12|00012|1e2|0.5|0.05|.|-.|-|-.5|\t-1.2|-1.25|-9|-10|",
    );
}

/// Promise class: normative compatibility vector, recorded from GNU. The
/// lines of all files are one input. The first file's last line has no LF
/// and does not join the next file's first; the options stand apart, on both
/// sides of the operands, and repeat. `-u` keeps `09` and `zeta`, which are
/// first only because their file is.
#[test]
fn files_are_sorted_together() {
    let files: &[(&str, &[u8])] = &[("two", b"zeta\n09"), ("in", MEASURED)];
    assert_sorted(
        &run(files, &["-n", "two", "-u", "in", "-n"]),
        "-3|zeta|.5|1,000|1.25|1.5| 2|09|10|",
    );
    // After `--`, `-r` is a file.
    let dashed: &[(&str, &[u8])] = &[("-r", b"b\n"), ("in", b"a\nc")];
    assert_sorted(&run(dashed, &["--", "-r", "in"]), "a|b|c|");
}

/// Promise class: normative compatibility vector. With no operand, and for
/// `-`, the lines come from stdin. The input spans two of the tool's
/// 4096-octet reads, with the boundary inside a line.
#[test]
fn stdin_is_read_by_default_and_through_a_dash() {
    let long = "m".repeat(CHUNK);
    let stdin = format!("z\n{long}\nb");
    let expected = format!("b|{long}|z|");
    assert_sorted(
        &run_with(&[], &[], stdin.as_bytes(), None, Out::Kept),
        &expected,
    );
    let mixed = run_with(
        &[("in", b"c\na\n")],
        &["in", "-r", "-"],
        b"b\nd",
        None,
        Out::Kept,
    );
    assert_sorted(&mixed, "d|c|b|a|");
}

/// Promise class: normative compatibility vector; GNU's message and exit
/// code. No line of a readable file is printed. A file that cannot be opened
/// is reported before a directory that comes ahead of it. `IOError` does not
/// name the errno of a name of 256 octets, ENAMETOOLONG.
#[test]
fn unreadable_files_are_reported_as_gnu_does() {
    let long = "n".repeat(256);
    let too_long = format!("sort: cannot read: {long}: File name too long\n");
    let rows: [(&[&str], &str); 5] = [
        (
            &["in", "nope"],
            "sort: cannot read: nope: No such file or directory\n",
        ),
        (&["in", "d"], "sort: read failed: d: Is a directory\n"),
        (
            &["d", "d/noex"],
            "sort: cannot read: d/noex: No such file or directory\n",
        ),
        (
            &["a b", "nope"],
            "sort: cannot read: 'a b': No such file or directory\n",
        ),
        (&["in", &long], &too_long),
    ];
    for (args, stderr) in rows {
        let ran = run(&[("in", b"b\na\n")], args);
        assert_eq!(String::from_utf8_lossy(&ran.stderr), stderr, "{args:?}");
        assert_eq!(ran.code, 2, "{args:?}");
        assert!(ran.stdout.is_empty(), "{args:?}");
    }
}

/// Promise class: normative compatibility vector; the tool's own usage line.
/// An unknown letter refuses the cluster it is in.
#[test]
fn refused_options_print_the_usage_line() {
    for args in [&["-nx", "in"][..], &["--reverse", "in"][..]] {
        let usage = run(&[("in", b"b\na\n")], args);
        assert_eq!(usage.code, 2, "{args:?}");
        assert!(usage.stdout.is_empty());
        assert_eq!(usage.stderr, b"usage: sort [-nru] [FILE...]\n");
    }
}

/// Promise class: normative compatibility vector for the two lines, which are
/// GNU's for this input: its 4202 octets do not fit in GNU's output buffer of
/// 4096. For an output that fits, GNU says `fflush failed` and the tool still
/// says `write failed`, a divergence `sort.ken.md` states. Exit 3 is the
/// tool's own; GNU exits 2. So is the silence when the reader has gone, where
/// GNU is stopped by SIGPIPE.
#[test]
fn a_failed_write_says_why_unless_the_reader_has_gone() {
    let input = format!("{}\n{}\n", "b".repeat(2100), "a".repeat(2100));
    let full = "sort: write failed: 'standard output': No space left on device\n\
                sort: write error\n";
    for (to, stderr) in [(Out::Full, full), (Out::NoReader, "")] {
        let ran = run_with(&[("in", input.as_bytes())], &["in"], b"", None, to);
        assert_eq!(String::from_utf8_lossy(&ran.stderr), stderr, "{to:?}");
        assert_eq!(ran.code, 3, "{to:?}");
    }
}
