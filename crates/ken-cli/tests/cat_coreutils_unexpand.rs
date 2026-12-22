//! `examples/unexpand/unexpand.ken.md` on a real host, through `ken run`.
//!
//! Every expected output is a constant. Each was recorded from GNU
//! `unexpand` 9.7 with `LC_ALL=C` on the same bytes and arguments, except
//! where a test says it pins one of the tool's stated divergences. None is
//! computed from the Ken packages the tool calls.
#![cfg(target_os = "linux")]

use std::fs::{File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

// A run took 16 to 58 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The tool's buffer capacity, `chunk_capacity` in unexpand.ken.md.
const CHUNK: usize = 4096;

const USAGE: &str = "usage: unexpand [-a] [-t N] [--first-only] [FILE...]\n";

/// The frame's first input: eight SP, `a`, eight SP, `b`.
const LINE: &[u8] = b"        a        b\n";

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/unexpand/unexpand.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// What the host fails with EIO, and the file it does it to.
#[derive(Clone, Copy)]
enum Fault {
    SecondRead(&'static str),
    Close(&'static str),
}

/// Runs the tool in a fresh directory holding `files` and an empty directory
/// `d`, with nothing on stdin.
fn run(files: &[(&str, &[u8])], args: &[&str]) -> Ran {
    run_with(files, args, b"", None, false)
}

/// `run`, with `stdin` on standard input. `full_stdout` sends stdout to
/// `/dev/full`, so every write to it fails. A file named `locked` is made
/// unreadable.
fn run_with(
    files: &[(&str, &[u8])],
    args: &[&str],
    stdin: &[u8],
    fault: Option<Fault>,
    full_stdout: bool,
) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in files {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        if *name == "locked" {
            std::fs::set_permissions(&path, Permissions::from_mode(0)).unwrap();
            assert!(File::open(&path).is_err(), "this test cannot run as root");
        }
    }
    std::fs::create_dir(dir.path().join("d")).unwrap();
    std::fs::write(dir.path().join("stdin"), stdin).unwrap();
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
        .stdin(File::open(dir.path().join("stdin")).unwrap())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    if let Some(fault) = fault {
        let (kind, name) = match fault {
            Fault::SecondRead(name) => ("KEN_TEST_FAIL_READ", name),
            Fault::Close(name) => ("KEN_TEST_FAIL_CLOSE", name),
        };
        command
            .env("LD_PRELOAD", fault_preload(dir.path()))
            .env(kind, dir.path().join(name));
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
        "unexpand {args:?}: {:?} (watchdog {RUN:?})",
        started.elapsed()
    );
    Ran {
        code: status.code().expect("unexpand exited with a code"),
        stdout: if full_stdout {
            Vec::new()
        } else {
            std::fs::read(dir.path().join("stdout")).unwrap()
        },
        stderr: std::fs::read(dir.path().join("stderr")).unwrap(),
    }
}

// An LD_PRELOAD library with two faults, each on the file its variable names.
//
// KEN_TEST_FAIL_READ: the first positioned read that transfers octets
// succeeds, and every later one fails with EIO.
//
// KEN_TEST_FAIL_CLOSE: the release of the file fails with EIO. The host
// closes the file's own descriptor without going through libc, so `close`
// cannot be interposed. Instead, the first read of the file, which the host
// makes through libc `pread64` on a clone of that descriptor, finds the
// descriptor it was cloned from and installs a seccomp filter: from then on,
// close of that descriptor number fails with EIO and leaves it open. Clones
// are other numbers and close normally. The descriptor never closes, so its
// number is never reused.
fn fault_preload(dir: &Path) -> PathBuf {
    let source = dir.join("fault.c");
    let library = dir.join("libfault.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <linux/audit.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <stddef.h>
#include <stdlib.h>
#include <sys/prctl.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <sys/types.h>
#include <unistd.h>

static int same_file(int fd, const struct stat *target) {
  struct stat st;
  return fstat(fd, &st) == 0 && st.st_dev == target->st_dev &&
         st.st_ino == target->st_ino;
}

static int is_named(int fd, const char *variable, struct stat *target) {
  const char *path = getenv(variable);
  return path && stat(path, target) == 0 && same_file(fd, target);
}

/* The lowest other descriptor on the target: the file's own descriptor,
   of which `clone` is a copy. */
static int original_of(int clone, const struct stat *target) {
  DIR *dir = opendir("/proc/self/fd");
  if (!dir) return -1;
  int own = dirfd(dir), found = -1;
  struct dirent *entry;
  while ((entry = readdir(dir))) {
    if (entry->d_name[0] == '.') continue;
    int other = atoi(entry->d_name);
    if (other == clone || other == own) continue;
    if (same_file(other, target) && (found < 0 || other < found)) found = other;
  }
  closedir(dir);
  return found;
}

/* Every thread's close(fd) now fails with EIO and leaves fd open. */
static void fail_close_of(int fd) {
  struct sock_filter filter[] = {
    BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, arch)),
    BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, AUDIT_ARCH_X86_64, 0, 5),
    BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, nr)),
    BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, __NR_close, 0, 3),
    BPF_STMT(BPF_LD | BPF_W | BPF_ABS, offsetof(struct seccomp_data, args[0])),
    BPF_JUMP(BPF_JMP | BPF_JEQ | BPF_K, (unsigned)fd, 0, 1),
    BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ERRNO | EIO),
    BPF_STMT(BPF_RET | BPF_K, SECCOMP_RET_ALLOW),
  };
  struct sock_fprog prog = {sizeof filter / sizeof filter[0], filter};
  prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
  syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_TSYNC, &prog);
}

static void arm_close(int fd) {
  static int armed = 0;
  struct stat target;
  if (armed || !is_named(fd, "KEN_TEST_FAIL_CLOSE", &target)) return;
  int original = original_of(fd, &target);
  if (original < 0) return;
  armed = 1;
  fail_close_of(original);
}

static int transferred = 0;

static int read_fails(int fd) {
  struct stat target;
  if (!transferred || !is_named(fd, "KEN_TEST_FAIL_READ", &target)) return 0;
  errno = EIO;
  return 1;
}

static ssize_t note(int fd, ssize_t result) {
  struct stat target;
  if (result > 0 && is_named(fd, "KEN_TEST_FAIL_READ", &target)) transferred = 1;
  return result;
}

ssize_t pread(int fd, void *buf, size_t count, off_t offset) {
  static ssize_t (*next)(int, void *, size_t, off_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread");
  arm_close(fd);
  if (read_fails(fd)) return -1;
  return note(fd, next(fd, buf, count, offset));
}

ssize_t pread64(int fd, void *buf, size_t count, off64_t offset) {
  static ssize_t (*next)(int, void *, size_t, off64_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "pread64");
  arm_close(fd);
  if (read_fails(fd)) return -1;
  return note(fd, next(fd, buf, count, offset));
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
        .expect("compile the fault preload");
    assert!(status.success(), "fault preload compilation failed");
    library
}

/// Asserts the whole observable result of a run.
fn assert_ran(ran: &Ran, code: i32, stdout: &[u8], stderr: &str) {
    assert_eq!(String::from_utf8_lossy(&ran.stderr), stderr);
    assert!(
        ran.stdout == stdout,
        "stdout: {:?}\nexpected: {:?}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(stdout)
    );
    assert_eq!(ran.code, code);
}

/// Promise class: normative compatibility vector. Only the blanks at the
/// start of a line are converted. The second line is seven SP and an HT,
/// which absorbs them.
#[test]
fn leading_blanks_are_converted_by_default() {
    let input = [LINE, b"       \ta\n"].concat();
    assert_ran(
        &run(&[("c", &input)], &["c"]),
        0,
        b"\ta        b\n\ta\n",
        "",
    );
}

/// The frame's `-a` rows, one line each: a run of SP to a stop; a single SP
/// at a stop, kept; two SP across a stop; an SP before an HT, converted; a
/// BS, which moves the column back one; and SPs that end the input on a
/// stop, with no LF.
const ALL_INPUT: &[u8] = b"        a        b\n1234567 x\n1234567  x\n1234567 \tx\n\
    a  \x08       x\nab      ";
const ALL_OUTPUT: &[u8] = b"\ta\t b\n1234567 x\n1234567\t x\n1234567\t\tx\n\
    a  \x08\t x\nab\t";

/// Promise class: normative compatibility vector.
#[test]
fn all_blanks_are_converted_in_a_file() {
    assert_ran(&run(&[("c", ALL_INPUT)], &["-a", "c"]), 0, ALL_OUTPUT, "");
}

/// Promise class: normative compatibility vector. The same rows from
/// standard input, which no operand names.
#[test]
fn all_blanks_are_converted_in_stdin() {
    assert_ran(
        &run_with(&[], &["-a"], ALL_INPUT, None, false),
        0,
        ALL_OUTPUT,
        "",
    );
}

/// Promise class: normative compatibility vector. `-t` converts every run
/// without `-a`. The 256 octets after the line come out as they are, except
/// that the HT absorbs nothing and the one SP is not at a stop.
#[test]
fn a_tab_size_converts_all_blanks() {
    let octets: Vec<u8> = (0..=255).collect();
    let input = [LINE, &octets].concat();
    let expected = [b"\t\ta\t\t b\n", &octets[..]].concat();
    assert_ran(&run(&[("c", &input)], &["-t", "4", "c"]), 0, &expected, "");
}

/// Promise class: normative compatibility vector. `--first-only` turns off
/// what `-t` turned on, on either side of it.
#[test]
fn first_only_wins_wherever_it_stands() {
    for args in [
        ["-t", "4", "--first-only", "c"],
        ["--first-only", "-t", "4", "c"],
    ] {
        assert_ran(&run(&[("c", LINE)], &args), 0, b"\t\ta        b\n", "");
    }
}

/// Promise class: normative compatibility vector. The other spellings: a
/// cluster that ends in a size, a long option after the operand, `--` before
/// a file named `-a`, and a leading zero.
#[test]
fn options_have_gnu_spellings() {
    let files = &[("c", LINE), ("-a", LINE)];
    let every_four: &[u8] = b"\t\ta\t\t b\n";
    let rows: [(&[&str], &[u8]); 4] = [
        (&["-at4", "c"], every_four),
        (&["c", "--tabs=4"], every_four),
        (&["--all", "--", "-a"], b"\ta\t b\n"),
        (&["--first-only", "-at", "04", "c"], b"\t\ta        b\n"),
    ];
    for (args, expected) in rows {
        assert_ran(&run(files, args), 0, expected, "");
    }
}

/// Promise class: normative compatibility vector. The operands are one
/// input: a run of SP that starts in one and ends in the next becomes one
/// HT. That is red if a file starts from a fresh state, and if
/// `unexpand_finish` runs after each file.
#[test]
fn operands_are_one_stream() {
    let split = run(&[("p", b"x   "), ("q", b"     y\n")], &["-a", "p", "q"]);
    assert_ran(&split, 0, b"x\t y\n", "");
    let twice = run(&[("p", b"    ")], &["p", "p"]);
    assert_ran(&twice, 0, b"\t", "");
    let mixed = run_with(&[("p", b"    ")], &["p", "-"], b"    x", None, false);
    assert_ran(&mixed, 0, b"\tx", "");
}

/// Promise class: normative compatibility vector. MEASURED: stdout for a
/// line longer than the buffer, from a file and from standard input.
/// CLAIMED: the state carried from one read to the next makes the boundary
/// invisible. Nine SP start at column 2, four octets before the boundary, so
/// the boundary is at column 6, which is not a stop: a state reset there
/// would misplace the HT, and a finish there would write four SP. Each `x`
/// before them is taken back by a BS. That keeps the columns small, because
/// the package's time for one octet grows with its column. THE GAP: the host
/// is assumed to transfer the whole 4096-octet request, which a regular file
/// does.
#[test]
fn a_run_across_the_read_boundary_is_one_run() {
    let before = format!("{}ab", "x\x08".repeat(CHUNK / 2 - 3));
    assert_eq!(before.len(), CHUNK - 4);
    let input = format!("{before}         y\n");
    let expected = format!("{before}\t   y\n");
    let file = run(&[("c", input.as_bytes())], &["-a", "c"]);
    assert_ran(&file, 0, expected.as_bytes(), "");
    let stdin = run_with(&[], &["-a", "-"], input.as_bytes(), None, false);
    assert_ran(&stdin, 0, expected.as_bytes(), "");
}

/// Promise class: normative compatibility vector. Each input that cannot be
/// read is named, the others are converted, and the exit is 1. In the second
/// row the run of SP continues past the missing file.
#[test]
fn unreadable_operands_are_named_and_skipped() {
    let missing = run(&[("c", LINE)], &["c", "nope", "c"]);
    assert_ran(
        &missing,
        1,
        b"\ta        b\n\ta        b\n",
        "unexpand: nope: No such file or directory\n",
    );
    let between = run(&[("p", b"    ")], &["p", "nope", "p"]);
    assert_ran(
        &between,
        1,
        b"\t",
        "unexpand: nope: No such file or directory\n",
    );
    let others = run(
        &[("locked", b"x"), ("c", LINE)],
        &["d", "locked", "a b", "c"],
    );
    assert_ran(
        &others,
        1,
        b"\ta        b\n",
        "unexpand: d: Is a directory\n\
         unexpand: locked: Permission denied\n\
         unexpand: 'a b': No such file or directory\n",
    );
}

/// Promise class: normative compatibility vector for stdout and the exit
/// code, recorded from GNU with the same fault injected by `strace`. The
/// message is GNU's up to the reason, where GNU says `Input/output error`:
/// `IOError` has no name for EIO, a stated divergence. The first
/// read of `long` ends in `ab` and three SP, and the second fails. The next
/// file's five SP complete that run, so its line is red if the tool goes on
/// from the state it had before `long`.
#[test]
fn a_failed_read_keeps_the_state_of_the_octets_before_it() {
    let lines = format!("{}xx\n", "xxxxxxx\n".repeat(CHUNK / 8 - 1));
    let head = format!("{lines}ab   ");
    assert_eq!(head.len(), CHUNK);
    let long = format!("{head}zzzz\n");
    let ran = run_with(
        &[("long", long.as_bytes()), ("next", b"     y\n")],
        &["-a", "long", "next"],
        b"",
        Some(Fault::SecondRead("long")),
        false,
    );
    let expected = format!("{lines}ab\t  y\n");
    assert_ran(
        &ran,
        1,
        expected.as_bytes(),
        "unexpand: long: Unrecognized error\n",
    );
}

/// Promise class: as the test above, with the fault on the close of the
/// first file. Its four SP are still part of the run.
#[test]
fn a_failed_close_keeps_the_state() {
    let ran = run_with(
        &[("p", b"    "), ("q", b"    ")],
        &["p", "q"],
        b"",
        Some(Fault::Close("p")),
        false,
    );
    assert_ran(&ran, 1, b"\t", "unexpand: p: Unrecognized error\n");
}

/// Promise class: normative compatibility vector; GNU's messages and exit
/// code. The quoted text starts at the first bad character. A size that is
/// too large and holds a bad character gets both messages.
#[test]
fn a_bad_tab_size_is_named() {
    for (size, message) in [
        ("0", "unexpand: tab size cannot be 0\n"),
        (
            "4x",
            "unexpand: tab size contains invalid character(s): 'x'\n",
        ),
        (
            "9223372036854775808",
            "unexpand: tab stop is too large '9223372036854775808'\n",
        ),
        (
            "99999999999999999999x'",
            "unexpand: tab stop is too large '99999999999999999999'\n\
             unexpand: tab size contains invalid character(s): 'x\\''\n",
        ),
    ] {
        let ran = run(&[("c", LINE)], &["-t", size, "c"]);
        assert_ran(&ran, 1, b"", message);
    }
}

/// Promise class: normative compatibility vector; the tool's own usage line
/// for what it does not support, a stated divergence.
#[test]
fn unsupported_option_forms_print_the_usage_line() {
    for args in [
        &["-t", "2,4", "c"][..],
        &["-t", "4", "-t", "4", "c"],
        &["-t", "", "c"],
        &["-4", "c"],
        &["-ax", "c"],
    ] {
        assert_ran(&run(&[("c", LINE)], args), 1, b"", USAGE);
    }
}

/// Promise class: the first two rows are as the test above. In the third
/// the write to stdout fails, and the tool exits 3 without a message.
#[test]
fn incomplete_options_and_failed_writes() {
    for args in [&["c", "-t"][..], &["--tabs", "4", "c"]] {
        assert_ran(&run(&[("c", LINE)], args), 1, b"", USAGE);
    }
    let full = run_with(&[("c", LINE)], &["c"], b"", None, true);
    assert_ran(&full, 3, b"", "");
}
