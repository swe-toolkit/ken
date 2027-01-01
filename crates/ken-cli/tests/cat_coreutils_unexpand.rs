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

#[path = "support/stream_rows.rs"]
mod stream_rows;
use stream_rows::{check_rows, ken_run, of, row, Folder, Stdout};

const TOOL: &str = "unexpand";

/// The folder of the rows in tables. `in` holds what standard input gives.
fn fill(dir: &Path) {
    let files: [(&str, &[u8]); 6] = [
        ("p", b"ab"),
        ("s", b"        a        b\n"),
        ("t", b"    "),
        ("u", b"    x\n"),
        ("e", b""),
        ("-t4", b"\td\n"),
    ];
    for (name, contents) in files {
        std::fs::write(dir.join(name), contents).unwrap();
    }
    std::fs::create_dir(dir.join("d")).unwrap();
}

// A run took 16 to 58 s on a busy shared machine, checking included. The
// watchdog leaves room for a shared CI runner.
const RUN: Duration = Duration::from_secs(240);

// The tool's buffer capacity, `piece_length` of `Capability.System.Operand`.
const CHUNK: usize = 4096;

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
            .env("KEN_TEST_CLOSE_ARMED", dir.path().join("armed"))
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
    if let Some(Fault::Close(name)) = fault {
        assert!(
            dir.path().join("armed").exists(),
            "the close of {name} was never made to fail: no read of it armed the fault"
        );
    }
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
// KEN_TEST_FAIL_READ: the first read that transfers octets succeeds, and every
// later one fails with EIO.
//
// KEN_TEST_FAIL_CLOSE: the release of the file fails with EIO. The host
// closes the file's descriptor without going through libc, so `close` cannot
// be interposed. Instead, the first read of the file, which the host makes
// through libc `read` on that descriptor, installs a seccomp filter: from
// then on, close of that descriptor number fails with EIO and leaves it open,
// so its number is never reused. Once the filter is in place the library
// creates the file that KEN_TEST_CLOSE_ARMED names, and `run` checks for it.
fn fault_preload(dir: &Path) -> PathBuf {
    let source = dir.join("fault.c");
    let library = dir.join("libfault.so");
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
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

/* Every thread's close(fd) now fails with EIO and leaves fd open.
   Returns 0 once that holds. */
static long fail_close_of(int fd) {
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
  return syscall(SYS_seccomp, SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_TSYNC, &prog);
}

static void arm_close(int fd) {
  static int armed = 0;
  struct stat target;
  if (armed || !is_named(fd, "KEN_TEST_FAIL_CLOSE", &target)) return;
  armed = fail_close_of(fd) == 0;
  if (armed) close(creat(getenv("KEN_TEST_CLOSE_ARMED"), 0600));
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

ssize_t read(int fd, void *buf, size_t count) {
  static ssize_t (*next)(int, void *, size_t) = 0;
  if (!next) next = dlsym(RTLD_NEXT, "read");
  arm_close(fd);
  if (read_fails(fd)) return -1;
  return note(fd, next(fd, buf, count));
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
/// message is GNU's too, though `IOError` has no name for EIO. The first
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
        "unexpand: long: Input/output error\n",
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
    assert_ran(&ran, 1, b"\t", "unexpand: p: Input/output error\n");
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

/// Promise class: normative compatibility vector; GNU's message and exit code.
#[test]
fn a_failed_write_matches_gnu() {
    let full = run_with(&[("c", LINE)], &["c"], b"", None, true);
    let lost = "unexpand: write error: No space left on device\n";
    assert_ran(&full, 1, b"", lost);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code for the N of `-t`. CLAIMED: the tool reads N as GNU does. THE GAP: lists of
/// several tab stops, which it refuses.
#[test]
fn tab_sizes_match_gnu() {
    let rows = vec![
        row(&["-t", "4", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "04", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "+4", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "/4", "s"], "\t\ta\t\t b\n"),
        row(&["-t", ",", "s"], "\ta\t b\n"),
        row(&["-t", "4,", "s"], "\t\ta\t\t b\n"),
        row(&["-t", ",4,", "s"], "\t\ta\t\t b\n"),
        row(&["-t", " 4", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "4 ", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "4\t", "s"], "\t\ta\t\t b\n"),
        row(&["-t", "/0", "s"], "\ta\t b\n"),
        row(&["-t", "+0", "s"], "\ta\t b\n"),
        row(&["-t", "/", "s"], "\ta\t b\n"),
        row(&["-t", "+", "s"], "\ta\t b\n"),
        row(&["-t", "", "s"], "\ta\t b\n"),
        row(&["-t", "0", "s"], "").reports(&["tab size cannot be 0"]),
        row(&["-t", "000", "s"], "").reports(&["tab size cannot be 0"]),
        row(&["-t", "x", "s"], "").reports(&["tab size contains invalid character(s): 'x'"]),
        row(&["-t", "4x", "s"], "").reports(&["tab size contains invalid character(s): 'x'"]),
        row(&["-t", "4k", "s"], "").reports(&["tab size contains invalid character(s): 'k'"]),
        row(&["-t", "-4", "s"], "").reports(&["tab size contains invalid character(s): '-4'"]),
        row(&["-t", "2,x", "s"], "").reports(&["tab size contains invalid character(s): 'x'"]),
        row(&["-t", "x,2", "s"], "").reports(&["tab size contains invalid character(s): 'x,2'"]),
        row(&["-t", "3'x", "s"], "").reports(&["tab size contains invalid character(s): '\\'x'"]),
        row(&["-t", "4,4", "s"], "").reports(&["tab sizes must be ascending"]),
        row(&["-t", "5,2", "s"], "").reports(&["tab sizes must be ascending"]),
        row(&["-t", "0,4", "s"], "").reports(&["tab size cannot be 0"]),
        row(&["-t", "4,0", "s"], "").reports(&["tab size cannot be 0"]),
        row(&["-t", "4+", "s"], "").reports(&["'+' specifier not at start of number: '+'"]),
        row(&["-t", "4/", "s"], "").reports(&["'/' specifier not at start of number: '/'"]),
        row(&["-t", "4+2", "s"], "").reports(&["'+' specifier not at start of number: '+2'"]),
        row(&["-t", "2,+3,4", "s"], "")
            .reports(&["'+' specifier only allowed with the last value"]),
        row(&["-t", "2,/3,4", "s"], "")
            .reports(&["'/' specifier only allowed with the last value"]),
        row(&["-t", "+2/x", "s"], "").reports(&[
            "'/' specifier not at start of number: '/x'",
            "tab size contains invalid character(s): 'x'",
        ]),
        row(&["-t", "9223372036854775808", "s"], "")
            .reports(&["tab stop is too large '9223372036854775808'"]),
        row(&["-t", "009223372036854775808", "s"], "")
            .reports(&["tab stop is too large '009223372036854775808'"]),
        row(&["-t", "18446744073709551616,3", "s"], "")
            .reports(&["tab stop is too large '18446744073709551616'"]),
        row(&["-t", "2,99999999999999999999x", "s"], "").reports(&[
            "tab stop is too large '99999999999999999999'",
            "tab size contains invalid character(s): 'x'",
        ]),
        row(&["-t", "+9223372036854775808,12,", "s"], "").reports(&[
            "tab stop is too large '9223372036854775808'",
            "'+' specifier only allowed with the last value",
        ]),
        row(&["-t", "+2,+3", "s"], "").reports(&["'+' specifier only allowed with the last value"]),
        of("-t 4, -t, s", "\t\ta\t\t b\n"),
        of("-t +4 -t /4 s", "").reports(&["'/' specifier is mutually exclusive with '+'"]),
        of("-t /4 -t /5 s", "").reports(&["'/' specifier only allowed with the last value"]),
        of("-t 4 -t 4 s", "").reports(&["tab sizes must be ascending"]),
        of("-t 5 -t 2 s", "").reports(&["tab sizes must be ascending"]),
        of("-t2 -t x s", "").reports(&["tab size contains invalid character(s): 'x'"]),
        of("-t 0 -x", "").misuses("invalid option -- 'x'"),
        of("-t x --bad", "").reports(&["tab size contains invalid character(s): 'x'"]),
        of("-t 0 nope", "").reports(&["tab size cannot be 0"]),
    ];
    check_rows("tab_sizes_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: the same
/// for digits as options. CLAIMED and THE GAP: as above.
#[test]
fn digits_as_options_match_gnu() {
    let rows = vec![
        of("-4 s", "\t\ta        b\n"),
        of("-10 s", "        a        b\n"),
        of("-04 s", "\t\ta        b\n"),
        of("-1 -0 s", "        a        b\n"),
        of("-4, s", "\t\ta        b\n"),
        of("-,4 s", "\t\ta        b\n"),
        of("-, s", "\ta        b\n"),
        of("-4a s", "\t\ta\t\t b\n"),
        of("-a4 s", "\t\ta\t\t b\n"),
        of("-4 -a s", "\t\ta\t\t b\n"),
        of("-4 --first-only -a s", "\t\ta        b\n"),
        of("-4 -t, s", "\t\ta\t\t b\n"),
        of("-4x s", "").misuses("invalid option -- 'x'"),
        of("-0 s", "").reports(&["tab size cannot be 0"]),
        of("-00 s", "").reports(&["tab size cannot be 0"]),
        of("-0,4 s", "").reports(&["tab size cannot be 0"]),
        of("-4,2 s", "").reports(&["tab sizes must be ascending"]),
        of("-4, -t2 s", "").reports(&["tab sizes must be ascending"]),
        of("-t 4 -2 s", "").reports(&["tab sizes must be ascending"]),
        of("-t 0 -4 s", "").reports(&["tab size cannot be 0"]),
        of("-9223372036854775808 s", "").reports(&["tab stop value is too large"]),
        of("-99999999999999999999 -x", "").reports(&["tab stop value is too large"]),
        of("-x -99999999999999999999", "").misuses("invalid option -- 'x'"),
        of("-922337203685477580 -9 s", "").reports(&["tab stop value is too large"]),
        of("-t x -99999999999999999999", "")
            .reports(&["tab size contains invalid character(s): 'x'"]),
    ];
    check_rows("digits_as_options_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code for each way to write an option and an operand. CLAIMED: the tool reads its
/// arguments as GNU does. THE GAP: none known.
#[test]
fn options_match_gnu() {
    let rows = vec![
        of("-a s", "\ta\t b\n"),
        of("--all s", "\ta\t b\n"),
        of("--a s", "\ta\t b\n"),
        of("-aa s", "\ta\t b\n"),
        of("-at4 s", "\t\ta\t\t b\n"),
        of("-at 4 s", "\t\ta\t\t b\n"),
        of("s -a", "\ta\t b\n"),
        of("--tabs=4 s", "\t\ta\t\t b\n"),
        of("--tabs 4 s", "\t\ta\t\t b\n"),
        of("--t=4 s", "\t\ta\t\t b\n"),
        of("s -t", "").misuses("option requires an argument -- 't'"),
        of("--tabs", "").misuses("option '--tabs' requires an argument"),
        of("--tabs= s", "\ta\t b\n"),
        of("--first-only s", "\ta        b\n"),
        of("--f s", "\ta        b\n"),
        of("-a --first-only s", "\ta        b\n"),
        of("--first-only -a s", "\ta        b\n"),
        of("--all=3 s", "").misuses("option '--all' doesn't allow an argument"),
        of("--first-only=3 s", "").misuses("option '--first-only' doesn't allow an argument"),
        of("-q s", "").misuses("invalid option -- 'q'"),
        of("-i s", "").misuses("invalid option -- 'i'"),
        of("-aq s", "").misuses("invalid option -- 'q'"),
        of("--nope", "").misuses("unrecognized option '--nope'"),
        of("--tabs=4 --nopes", "").misuses("unrecognized option '--nopes'"),
        of("--=x", "").misuses("option '--=x' is ambiguous; possibilities: '--tabs' '--all' '--first-only' '--help' '--version'"),
        of("--help=3", "").misuses("option '--help' doesn't allow an argument"),
        of("--vers=", "").misuses("option '--version' doesn't allow an argument"),
        of("-- s", "\ta        b\n"),
        of("-- -t4", "\td\n"),
        of("s -- -a", "\ta        b\n").reports(&["-a: No such file or directory"]),
        of("--", ""),
        of("s -a", "\ta        b\n").posix().reports(&["-a: No such file or directory"]),
        of("-a s", "\ta\t b\n").posix(),
        of("-- s", "\ta        b\n").posix(),
    ];
    check_rows("options_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: normative compatibility vector. MEASURED: output,
/// message and exit code with standard input, several operands, and what cannot be read, written or
/// closed. CLAIMED: the tool takes its input and loses its output as GNU does. THE GAP: the order of
/// the two streams, which are kept apart.
#[test]
fn inputs_and_failures_match_gnu() {
    let mut unclosed =
        of("-a t u", "\tx\n").reports(&["t: Input/output error", "u: Input/output error"]);
    unclosed.closes_fail = true;
    let rows = vec![
        of("", "\tx").with_in("        x"),
        of("-", "\tx").with_in("        x"),
        of("t u", "\tx\n"),
        of("t nope u", "\tx\n").reports(&["nope: No such file or directory"]),
        of("nope s", "\ta        b\n").reports(&["nope: No such file or directory"]),
        of("s d nope s", "\ta        b\n\ta        b\n")
            .reports(&["d: Is a directory", "nope: No such file or directory"]),
        of("nope", "").reports(&["nope: No such file or directory"]),
        row(&[""], "").reports(&["'': No such file or directory"]),
        row(&["a b"], "").reports(&["'a b': No such file or directory"]),
        of("t -", "\tx").with_in("    x"),
        of("- - u", "\tx\n").with_in("    "),
        of("-a p -", "ab\tx").with_in("      x"),
        of("", "").reads(Folder).reports(&["-: Is a directory"]),
        of("t - u", "\tx\n")
            .reads(Folder)
            .reports(&["-: Is a directory"]),
        of("s", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
        of("e", "").into_full(),
        of("t", "")
            .into_full()
            .reports(&["write error: No space left on device"]),
        of("nope s nope", "").into_full().reports(&[
            "nope: No such file or directory",
            "nope: No such file or directory",
            "write error",
        ]),
        of("s nope", "")
            .into_full()
            .reports(&["nope: No such file or directory", "write error"]),
        of("nope t", "").into_full().reports(&[
            "nope: No such file or directory",
            "write error: No space left on device",
        ]),
        unclosed,
    ];
    check_rows("inputs_and_failures_match_gnu", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: transition sentinel for the divergences in the
/// tool's text. GNU takes a list of tab stops. A row retires when the tool does.
#[test]
fn a_list_of_tab_stops_is_refused_as_stated() {
    let lists = [
        "-t 2,4 s",
        "-t 2 -t 4 s",
        "-t 2,/4 s",
        "-t /4 -2 s",
        "-2,4 s",
        "-4 -t 2 s",
        "-t 2,4 nope",
    ];
    let refused = |args: &&str| of(args, "").reports(&["a list of tab stops is not supported"]);
    check_rows(
        "a_list_of_tab_stops_is_refused_as_stated",
        lists.iter().map(refused).collect(),
    );
}

/// Promise class: normative compatibility vector for the tool's own texts. GNU prints others.
#[test]
fn help_and_version_print_the_tools_own_text() {
    let help = "\
usage: unexpand [OPTION]... [FILE]...
Write each FILE with the blanks at the start of its lines converted to tabs.
With no FILE, or if FILE is -, read standard input.

  -t, --tabs=N      tab stops every N columns, not 8, and convert all blanks
  -a, --all         convert all blanks, not only those at the start of a line
      --first-only  convert only the blanks at the start of a line
      --help        print this text
      --version     print the tool's name

-N gives tab stops every N columns, and does not turn on -a.
";
    let rows = vec![
        of("--help", help),
        of("nope --he x", help),
        of("--version", "unexpand (Ken examples)\n"),
        of("--vers --nope", "unexpand (Ken examples)\n"),
    ];
    check_rows("help_and_version_print_the_tools_own_text", rows);
}

/// APP-COREUTILS-ONE-OPTION-READER. Promise class: transition sentinel for the divergences in the
/// tool's text. GNU ends by SIGPIPE when the reader has gone, and prints
/// `Bad file descriptor` for a closed stream. A row retires when `ken` leaves SIGPIPE alone or the
/// host reports a closed stream.
#[test]
fn closed_streams_end_as_stated() {
    let quiet = |output: &[u8]| (Some(0), output.to_vec(), String::new());
    std::thread::scope(|scope| {
        let input = scope.spawn(|| ken_run("", "<&-"));
        assert_eq!(ken_run("s", ">&-"), quiet(b""), "closed output");
        assert_eq!(input.join().unwrap(), quiet(b""), "closed input");
    });
    let mut gone = of("s", "").reports(&[]);
    gone.stdout_is = Stdout::Gone;
    check_rows("closed_streams_end_as_stated", vec![gone]);
}
