//! APP-COREUTILS-CAT and APP-COREUTILS-CAT-DROP-IN:
//! `examples/cat/cat.ken.md` on a real host, through `ken run`.
//!
//! Every expected stdout and stderr is what GNU coreutils 9.7 `cat` printed
//! with `LC_ALL=C` for the same argv, files and standard input, not computed
//! from the Ken package the tool calls. Exit codes are GNU's too. These rows
//! are normative compatibility vectors: GNU's bytes are the contract. A row
//! that GNU cannot run as such says where its expectation comes from.
//!
//! One more test builds the tool natively and compares that program with
//! `ken run`: a durable invariant.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// A run of this tool on these fixtures takes about 12 s of processor time,
// checking included. With the tests of this file in parallel on a busy
// machine the slowest run took 54 s; over four times that absorbs a shared CI
// runner.
const RUN: Duration = Duration::from_secs(240);

// The processor time that the native build may take. It took 87 s with a debug
// build of `ken`; almost seven times that absorbs a slower machine.
const BUILD_SECONDS: libc::rlim_t = 600;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

// The octets of one read, `piece_length` of `Capability.System.Operand`.
const CHUNK: usize = 4096;

fn tool() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/cat/cat.ken.md")
}

struct Ran {
    code: i32,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

/// Where standard output goes: a file the test reads, `/dev/full`, or a pipe
/// whose reader has gone.
#[derive(Default, PartialEq)]
enum Out {
    #[default]
    Kept,
    Full,
    NoReader,
}

/// One run, in a fresh directory that holds `files` and the empty directories
/// `dirs`. `fault` names a variable of `fault_preload` and the file it hits.
#[derive(Default)]
struct Case<'a> {
    files: &'a [(&'a str, &'a [u8])],
    dirs: &'a [&'a str],
    args: &'a [&'a str],
    stdin: &'a [u8],
    out: Out,
    fault: Option<(&'a str, &'a str)>,
}

fn run(case: Case) -> Ran {
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.arg("run").arg(tool()).arg("--");
    run_program(interpreter, case)
}

/// `run`, with `command` as the program that takes the arguments.
fn run_program(mut command: Command, case: Case) -> Ran {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    for (name, bytes) in case.files {
        std::fs::write(dir.path().join(name), bytes).unwrap();
    }
    for name in case.dirs {
        std::fs::create_dir(dir.path().join(name)).unwrap();
    }
    let stdout: Stdio = match case.out {
        Out::Kept => File::create(dir.path().join("stdout")).unwrap().into(),
        Out::Full => File::options()
            .write(true)
            .open("/dev/full")
            .unwrap()
            .into(),
        Out::NoReader => std::io::pipe().unwrap().1.into(),
    };
    command
        .args(case.args)
        .current_dir(dir.path())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::piped())
        .stdout(stdout)
        .stderr(File::create(dir.path().join("stderr")).unwrap());
    if let Some((kind, name)) = case.fault {
        command
            .env("LD_PRELOAD", fault_preload(dir.path()))
            .env("KEN_TEST_CLOSE_ARMED", dir.path().join("armed"))
            .env(kind, dir.path().join(name));
    }
    let started = Instant::now();
    let mut child = command.spawn().expect("spawn cat");
    // Every input here fits in a pipe's buffer, so this cannot block. A run
    // that reads no standard input may be gone already; that is not an error.
    let _ = child.stdin.take().unwrap().write_all(case.stdin);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > RUN {
            let _ = child.kill();
            let _ = child.wait();
            panic!("cat exceeded {RUN:?}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "cat {:?}: {:?} (watchdog {RUN:?})",
        case.args,
        started.elapsed()
    );
    if let Some(("KEN_TEST_FAIL_CLOSE", name)) = case.fault {
        assert!(
            dir.path().join("armed").exists(),
            "the close of {name} was never made to fail: no read of it armed the fault"
        );
    }
    Ran {
        code: status.code().expect("cat exited with a code"),
        stdout: if case.out == Out::Kept {
            std::fs::read(dir.path().join("stdout")).unwrap()
        } else {
            Vec::new()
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

/// Asserts an exit code and exact stdout and stderr.
fn assert_ran(ran: &Ran, args: &[&str], code: i32, stdout: &[u8], stderr: &str) {
    assert_eq!(String::from_utf8_lossy(&ran.stderr), stderr, "{args:?}");
    assert_eq!(
        ran.stdout,
        stdout,
        "{args:?}: {:?}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert_eq!(ran.code, code, "{args:?}");
}

/// Runs one row that succeeds, and asserts exactly `expected` on stdout and
/// nothing on stderr.
fn prints(files: &[(&str, &[u8])], args: &[&str], expected: &[u8]) {
    prints_from(files, args, b"", expected);
}

/// `prints`, with `stdin` on a pipe as standard input.
fn prints_from(files: &[(&str, &[u8])], args: &[&str], stdin: &[u8], expected: &[u8]) {
    let ran = run(Case {
        files,
        args,
        stdin,
        ..Case::default()
    });
    assert_ran(&ran, args, 0, expected, "");
}

/// The options of each RENDERINGS constant, in order.
const MODES: [&[&str]; 7] = [&[], &["-v"], &["-T"], &["-E"], &["-A"], &["-e"], &["-t"]];

/// Runs `cat MODE input` for every MODES entry on a file holding `bytes`,
/// and compares stdout with the matching GNU constant.
fn renders_in_every_mode(bytes: &[u8], renderings: [&[u8]; 7]) {
    for (mode, expected) in MODES.iter().zip(renderings) {
        let mut args = mode.to_vec();
        args.push("input");
        prints(&[("input", bytes)], &args, expected);
    }
}

/// HT, a CRLF, a bare CR before a letter, and a CR before a CRLF.
const TEXT: &[u8] = b"a\tb\r\nbare\rcr\r\r\nend\n";

/// No final LF; the file ends in a CR, which -E holds until the end.
const NO_FINAL_LF: &[u8] = b"one\ntwo\r";

// GNU `cat` on each input, one constant per MODES entry.

const ALL_OCTETS_RENDERINGS: [&[u8]; 7] = [
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\t\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"^@^A^B^C^D^E^F^G^H\t\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08^I\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\t$\n\
      \x0b\x0c\r\x0e\x0f\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\
      \x1d\x1e\x1f !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWX\
      YZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~\x7f\x80\x81\x82\x83\x84\x85\
      \x86\x87\x88\x89\x8a\x8b\x8c\x8d\x8e\x8f\x90\x91\x92\x93\x94\x95\x96\
      \x97\x98\x99\x9a\x9b\x9c\x9d\x9e\x9f\xa0\xa1\xa2\xa3\xa4\xa5\xa6\xa7\
      \xa8\xa9\xaa\xab\xac\xad\xae\xaf\xb0\xb1\xb2\xb3\xb4\xb5\xb6\xb7\xb8\
      \xb9\xba\xbb\xbc\xbd\xbe\xbf\xc0\xc1\xc2\xc3\xc4\xc5\xc6\xc7\xc8\xc9\
      \xca\xcb\xcc\xcd\xce\xcf\xd0\xd1\xd2\xd3\xd4\xd5\xd6\xd7\xd8\xd9\xda\
      \xdb\xdc\xdd\xde\xdf\xe0\xe1\xe2\xe3\xe4\xe5\xe6\xe7\xe8\xe9\xea\xeb\
      \xec\xed\xee\xef\xf0\xf1\xf2\xf3\xf4\xf5\xf6\xf7\xf8\xf9\xfa\xfb\xfc\
      \xfd\xfe\xff",
    b"^@^A^B^C^D^E^F^G^H^I$\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"^@^A^B^C^D^E^F^G^H\t$\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
    b"^@^A^B^C^D^E^F^G^H^I\n^K^L^M^N^O^P^Q^R^S^T^U^V^W^X^Y^Z^[^\\^]^^^_ !\
      \"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcde\
      fghijklmnopqrstuvwxyz{|}~^?M-^@M-^AM-^BM-^CM-^DM-^EM-^FM-^GM-^HM-^IM-^\
      JM-^KM-^LM-^MM-^NM-^OM-^PM-^QM-^RM-^SM-^TM-^UM-^VM-^WM-^XM-^YM-^ZM-^[M\
      -^\\M-^]M-^^M-^_M- M-!M-\"M-#M-$M-%M-&M-'M-(M-)M-*M-+M-,M--M-.M-/M-0M-\
      1M-2M-3M-4M-5M-6M-7M-8M-9M-:M-;M-<M-=M->M-?M-@M-AM-BM-CM-DM-EM-FM-GM-H\
      M-IM-JM-KM-LM-MM-NM-OM-PM-QM-RM-SM-TM-UM-VM-WM-XM-YM-ZM-[M-\\M-]M-^M-_\
      M-`M-aM-bM-cM-dM-eM-fM-gM-hM-iM-jM-kM-lM-mM-nM-oM-pM-qM-rM-sM-tM-uM-vM\
      -wM-xM-yM-zM-{M-|M-}M-~M-^?",
];

const TEXT_RENDERINGS: [&[u8]; 7] = [
    b"a\tb\r\nbare\rcr\r\r\nend\n",
    b"a\tb^M\nbare^Mcr^M^M\nend\n",
    b"a^Ib\r\nbare\rcr\r\r\nend\n",
    b"a\tb^M$\nbare\rcr\r^M$\nend$\n\
      ",
    b"a^Ib^M$\nbare^Mcr^M^M$\nend$\n\
      ",
    b"a\tb^M$\nbare^Mcr^M^M$\nend$\n\
      ",
    b"a^Ib^M\nbare^Mcr^M^M\nend\n",
];

const EMPTY_RENDERINGS: [&[u8]; 7] = [b"", b"", b"", b"", b"", b"", b""];

const NO_FINAL_LF_RENDERINGS: [&[u8]; 7] = [
    b"one\ntwo\r",
    b"one\ntwo^M",
    b"one\ntwo\r",
    b"one$\ntwo\r",
    b"one$\ntwo^M",
    b"one$\ntwo^M",
    b"one\ntwo^M",
];
#[test]
fn all_256_octets_render_as_gnu_does() {
    let octets: Vec<u8> = (0..=255).collect();
    renders_in_every_mode(&octets, ALL_OCTETS_RENDERINGS);
}

#[test]
fn a_text_file_with_tab_crlf_and_bare_cr_renders_as_gnu_does() {
    renders_in_every_mode(TEXT, TEXT_RENDERINGS);
}

#[test]
fn an_empty_file_renders_as_gnu_does() {
    renders_in_every_mode(b"", EMPTY_RENDERINGS);
}

#[test]
fn a_file_without_a_final_lf_renders_as_gnu_does() {
    renders_in_every_mode(NO_FINAL_LF, NO_FINAL_LF_RENDERINGS);
}

/// §85 §3's example: a CR that ends one file and an LF that starts the next
/// are a CRLF, shown as `^M$` under -E.
#[test]
fn a_held_cr_crosses_a_file_boundary() {
    prints(
        &[("a", b"a\r"), ("b", b"\nb\n")],
        &["-E", "a", "b"],
        b"a^M$\nb$\n",
    );
}

/// A CR at octet 4096, the last of the first read, and an LF at octet 4097,
/// the first of the second, are a CRLF under -E.
#[test]
fn a_held_cr_crosses_a_chunk_boundary() {
    let mut bytes = vec![b'x'; CHUNK - 1];
    bytes.extend(b"\r\n");
    assert_eq!(bytes[CHUNK - 1], b'\r');
    let mut expected = vec![b'x'; CHUNK - 1];
    expected.extend(b"^M$\n");
    prints(&[("input", &bytes)], &["-E", "input"], &expected);
}

/// A CR that is the last octet of a file's first 4096-octet read, and of the
/// file, joins an LF that starts the next file: the state leaves readRange
/// at end of file, passes the close, and reaches the next file's first read.
#[test]
fn a_held_cr_at_a_chunk_end_crosses_into_the_next_file() {
    let mut first = vec![b'x'; CHUNK - 1];
    first.push(b'\r');
    let mut expected = vec![b'x'; CHUNK - 1];
    expected.extend(b"^M$\nb$\n");
    prints(
        &[("a", &first), ("b", b"\nb\n")],
        &["-E", "a", "b"],
        &expected,
    );
}

/// Grouped, repeated, permuted and ignored option spellings select the
/// same mode as their GNU equivalents.
#[test]
fn option_spellings_match_gnu() {
    let rows: [(&[&str], &[u8]); 7] = [
        (&["-vET", "input"], TEXT_RENDERINGS[4]),
        (&["-et", "input"], TEXT_RENDERINGS[4]),
        (&["-T", "-v", "input"], TEXT_RENDERINGS[6]),
        (&["-Eu", "input"], TEXT_RENDERINGS[3]),
        (&["input", "-E"], TEXT_RENDERINGS[3]),
        (&["-E", "--", "input"], TEXT_RENDERINGS[3]),
        (&["-u", "input"], TEXT_RENDERINGS[0]),
    ];
    for (args, expected) in rows {
        prints(&[("input", TEXT)], args, expected);
    }
}

/// Two files, one with blank runs, a line of only a CR and no final LF, so
/// the next file continues its last line and its numbering.
const ONE: &[u8] = b"a\n\n\n\nb\r\n\r\n\n\tc";
const TWO: &[u8] = b"d\n\n\n\ne\n";

#[test]
fn line_options_over_two_files_match_gnu() {
    let rows: [(&[&str], &[u8]); 12] = [
        (&["-n", "one", "two"], b"     1\ta\n     2\t\n     3\t\n     4\t\n     5\tb\r\n     6\t\r\n     7\t\n     8\t\tcd\n     9\t\n    10\t\n    11\t\n    12\te\n"),
        (&["-b", "one", "two"], b"     1\ta\n\n\n\n     2\tb\r\n     3\t\r\n\n     4\t\tcd\n\n\n\n     5\te\n"),
        (&["-s", "one", "two"], b"a\n\nb\r\n\r\n\n\tcd\n\ne\n"),
        (&["-bs", "one", "two"], b"     1\ta\n\n     2\tb\r\n     3\t\r\n\n     4\t\tcd\n\n     5\te\n"),
        (&["-ns", "-A", "one", "two"], b"     1\ta$\n     2\t$\n     3\tb^M$\n     4\t^M$\n     5\t$\n     6\t^Icd$\n     7\t$\n     8\te$\n"),
        (&["--number", "one", "two"], b"     1\ta\n     2\t\n     3\t\n     4\t\n     5\tb\r\n     6\t\r\n     7\t\n     8\t\tcd\n     9\t\n    10\t\n    11\t\n    12\te\n"),
        (&["--number-nonblank", "one", "two"], b"     1\ta\n\n\n\n     2\tb\r\n     3\t\r\n\n     4\t\tcd\n\n\n\n     5\te\n"),
        (&["--squeeze-blank", "one", "two"], b"a\n\nb\r\n\r\n\n\tcd\n\ne\n"),
        (&["--number", "--squeeze-blank", "--show-all", "one", "two"], b"     1\ta$\n     2\t$\n     3\tb^M$\n     4\t^M$\n     5\t$\n     6\t^Icd$\n     7\t$\n     8\te$\n"),
        (&["-nb", "one", "two"], b"     1\ta\n\n\n\n     2\tb\r\n     3\t\r\n\n     4\t\tcd\n\n\n\n     5\te\n"),
        (&["-bn", "one", "two"], b"     1\ta\n\n\n\n     2\tb\r\n     3\t\r\n\n     4\t\tcd\n\n\n\n     5\te\n"),
        (&["-bE", "one", "two"], b"     1\ta$\n$\n$\n$\n     2\tb^M$\n     3\t^M$\n$\n     4\t\tcd$\n$\n$\n$\n     5\te$\n"),
    ];
    for (args, expected) in rows {
        prints(&[("one", ONE), ("two", TWO)], args, expected);
    }
}

/// The long names that select a notation, and prefixes that fit one name.
#[test]
fn long_names_and_their_prefixes_match_gnu() {
    let rows: [(&[&str], &[u8]); 6] = [
        (&["--show-nonprinting", "one"], b"a\n\n\n\nb^M\n^M\n\n\tc"),
        (&["--show-ends", "one"], b"a$\n$\n$\n$\nb^M$\n^M$\n$\n\tc"),
        (&["--show-tabs", "one"], b"a\n\n\n\nb\r\n\r\n\n^Ic"),
        (&["--show-e", "one"], b"a$\n$\n$\n$\nb^M$\n^M$\n$\n\tc"),
        (&["--sq", "one"], b"a\n\nb\r\n\r\n\n\tc"),
        (
            &["--number-n", "one"],
            b"     1\ta\n\n\n\n     2\tb\r\n     3\t\r\n\n     4\t\tc",
        ),
    ];
    for (args, expected) in rows {
        prints(&[("one", ONE)], args, expected);
    }
}

/// A run of blank lines that ends one file and starts the next is one run.
#[test]
fn a_blank_run_is_squeezed_across_a_file_boundary() {
    let rows: [(&[&str], &[u8]); 3] = [
        (&["-s", "one", "two"], b"\na\n\nb\n"),
        (
            &["-ns", "one", "two"],
            b"     1\t\n     2\ta\n     3\t\n     4\tb\n",
        ),
        (&["-bs", "one", "two"], b"\n     1\ta\n\n     2\tb\n"),
    ];
    for (args, expected) in rows {
        prints(
            &[("one", b"\n\n\na\n\n"), ("two", b"\n\nb\n")],
            args,
            expected,
        );
    }
}

/// Octets 4095 and 4096 end the first read and are blank lines; two more
/// blank lines start the second. The run, the numbers and the count cross the
/// cut. The expected text is built here; GNU prints the same bytes for it.
#[test]
fn numbers_and_a_blank_run_cross_a_chunk_boundary() {
    let texts = CHUNK / 2 - 1;
    let mut input = b"l\n".repeat(texts);
    input.extend(b"\n\n");
    assert_eq!(input.len(), CHUNK);
    input.extend(b"\n\nz\n");
    let mut expected: Vec<u8> = Vec::new();
    for number in 1..=texts {
        expected.extend(format!("{number:6}\tl\n").bytes());
    }
    expected.extend(format!("{:6}\t\n{:6}\tz\n", texts + 1, texts + 2).bytes());
    prints(&[("input", &input)], &["-ns", "input"], &expected);
    prints_from(&[], &["-ns"], &input, &expected);
}

/// Standard input for `-`, for a second `-`, which finds it at its end, and
/// for no operand.
#[test]
fn standard_input_matches_gnu() {
    let rows: [(&[&str], &[u8], &[u8]); 5] = [
        (&["-b", "-", "f"], b"x\n", b"     1\tx\n     2\td\n\n\n\n     3\te\n"),
        (&[], b"p\n\n\nq", b"p\n\n\nq"),
        (&["-n", "f", "-", "f", "-"], b"x\n\n", b"     1\td\n     2\t\n     3\t\n     4\t\n     5\te\n     6\tx\n     7\t\n     8\td\n     9\t\n    10\t\n    11\t\n    12\te\n"),
        (&["-ns", "--", "-", "f"], b"\n\n", b"     1\t\n     2\td\n     3\t\n     4\te\n"),
        (&["-E", "-"], b"a\r\n", b"a^M$\n"),
    ];
    for (args, stdin, expected) in rows {
        prints_from(&[("f", TWO)], args, stdin, expected);
    }
}

/// Operands that cannot be opened or read are named with GNU's reason, the
/// others are still written and numbered as one stream, and the exit is 1.
#[test]
fn unreadable_operands_are_named_and_the_rest_written() {
    let long = "n".repeat(256);
    let args = ["-n", "a", "missing", "d", "", "a b", &long, "b"];
    let ran = run(Case {
        files: &[("a", b"1\n\n2"), ("b", b"3\n4\n")],
        dirs: &["d"],
        args: &args,
        ..Case::default()
    });
    let stderr = format!(
        "cat: missing: No such file or directory\n\
         cat: d: Is a directory\n\
         cat: '': No such file or directory\n\
         cat: 'a b': No such file or directory\n\
         cat: {long}: File name too long\n"
    );
    let stdout = b"     1\t1\n     2\t\n     3\t23\n     4\t4\n";
    assert_ran(&ran, &args, 1, stdout, &stderr);
}

/// A held CR passes over an operand that cannot be opened.
#[test]
fn a_held_cr_crosses_an_unreadable_operand() {
    let args = ["-E", "a", "missing", "b"];
    let ran = run(Case {
        files: &[("a", b"a\r"), ("b", b"\nb\n")],
        args: &args,
        ..Case::default()
    });
    let stderr = "cat: missing: No such file or directory\n";
    assert_ran(&ran, &args, 1, b"a^M$\nb$\n", stderr);
}

/// The second read of a file fails with EIO. What the first read gave is
/// written, and the next file continues from it: the number after the last
/// line written, and the held CR. GNU does the same when its second read
/// fails; it reads more at a time, so its rows were measured on shorter files.
#[test]
fn a_failed_read_keeps_the_cursor() {
    let mut first = b"l\n".repeat(CHUNK / 2 - 1);
    first.extend(b"m\r");
    assert_eq!(first.len(), CHUNK);
    let mut expected: Vec<u8> = Vec::new();
    for number in 1..CHUNK / 2 {
        expected.extend(format!("{number:6}\tl$\n").bytes());
    }
    expected.extend(format!("{:6}\tm^M$\n{:6}\tb$\n", CHUNK / 2, CHUNK / 2 + 1).bytes());
    first.extend(b"lost\n");
    let args = ["-nE", "a", "b"];
    let ran = run(Case {
        files: &[("a", &first), ("b", b"\nb\n")],
        args: &args,
        fault: Some(("KEN_TEST_FAIL_READ", "a")),
        ..Case::default()
    });
    assert_ran(&ran, &args, 1, &expected, "cat: a: Input/output error\n");
}

/// A file whose close fails after all of it was written is named, and the
/// next file continues from it. GNU prints the same when its close fails.
#[test]
fn a_failed_close_keeps_the_cursor() {
    let args = ["-nE", "a", "b"];
    let ran = run(Case {
        files: &[("a", b"x\r"), ("b", b"\ny")],
        args: &args,
        fault: Some(("KEN_TEST_FAIL_CLOSE", "a")),
        ..Case::default()
    });
    let stderr = "cat: a: Input/output error\n";
    assert_ran(&ran, &args, 1, b"     1\tx^M$\n     2\ty", stderr);
}

/// The first refused option is named with GNU's message and the `Try` line,
/// before any operand is written.
#[test]
fn refused_options_print_gnus_message() {
    let rows: [(&[&str], &str); 13] = [
        (&["-x", "f"], "invalid option -- 'x'"),
        (&["-nx", "f"], "invalid option -- 'x'"),
        (&["-n-", "f"], "invalid option -- '-'"),
        (&["f", "--nope"], "unrecognized option '--nope'"),
        (&["--nope=3"], "unrecognized option '--nope=3'"),
        (&["--num", "f"], "option '--num' is ambiguous; possibilities: '--number-nonblank' '--number'"),
        (&["--num=3"], "option '--num=3' is ambiguous; possibilities: '--number-nonblank' '--number'"),
        (&["--show"], "option '--show' is ambiguous; possibilities: '--show-nonprinting' '--show-ends' '--show-tabs' '--show-all'"),
        (&["--s"], "option '--s' is ambiguous; possibilities: '--squeeze-blank' '--show-nonprinting' '--show-ends' '--show-tabs' '--show-all'"),
        (&["--show-e=3"], "option '--show-ends' doesn't allow an argument"),
        (&["--number=3"], "option '--number' doesn't allow an argument"),
        (&["--help=1"], "option '--help' doesn't allow an argument"),
        (&["-x", "--help"], "invalid option -- 'x'"),
    ];
    for (args, problem) in rows {
        let ran = run(Case {
            files: &[("f", TWO)],
            args,
            ..Case::default()
        });
        let stderr = format!("cat: {problem}\nTry 'cat --help' for more information.\n");
        assert_ran(&ran, args, 1, b"", &stderr);
    }
}

/// After `--` an argument that looks like an option names a file.
#[test]
fn after_two_dashes_every_argument_is_an_operand() {
    let args = ["-n", "--", "-n"];
    let ran = run(Case {
        args: &args,
        ..Case::default()
    });
    let stderr = "cat: -n: No such file or directory\n";
    assert_ran(&ran, &args, 1, b"", stderr);
}

/// `--help` and `--version` print the tool's own text, the one place where
/// the text is not GNU's, and exit 0 without opening an operand. Each names
/// the tool; the help names every long option.
#[test]
fn help_and_version_print_and_exit_0() {
    let options = [
        "number",
        "number-nonblank",
        "squeeze-blank",
        "show-nonprinting",
        "show-ends",
        "show-tabs",
        "show-all",
        "help",
        "version",
    ];
    for args in [["missing", "--help"], ["missing", "--version"]] {
        let ran = run(Case {
            args: &args,
            ..Case::default()
        });
        assert_eq!(ran.code, 0, "{args:?}");
        assert!(ran.stderr.is_empty(), "{args:?}");
        let text = String::from_utf8(ran.stdout).unwrap();
        assert!(text.contains("cat"), "{args:?}: {text}");
        if args[1] == "--help" {
            for option in options {
                assert!(text.contains(&format!("--{option} ")), "{option}: {text}");
            }
        }
    }
}

/// A failed write is named and stops the run at once, so the missing operand
/// after it is not reported. An operand that fails first is.
#[test]
fn a_failed_write_stops_the_run() {
    let full = "cat: write error: No space left on device\n";
    let both = format!("cat: missing: No such file or directory\n{full}");
    let rows: [(&[&str], &str); 3] = [
        (&["f", "missing"], full),
        (&["-n", "missing", "f"], &both),
        (&["--help"], full),
    ];
    for (args, stderr) in rows {
        let ran = run(Case {
            files: &[("f", TWO)],
            args,
            out: Out::Full,
            ..Case::default()
        });
        assert_ran(&ran, args, 1, b"", stderr);
    }
}

/// When the reader of a pipe has gone, nothing is printed and the exit is 1.
/// GNU is ended by SIGPIPE, also in silence; `ken` ignores that signal.
#[test]
fn a_reader_that_has_gone_ends_the_run_in_silence() {
    let args = ["f", "missing"];
    let ran = run(Case {
        files: &[("f", TWO)],
        args: &args,
        out: Out::NoReader,
        ..Case::default()
    });
    assert_ran(&ran, &args, 1, b"", "");
}

/// Where nothing is to be written, no write can fail: an empty file goes to a full device and to a
/// pipe whose reader has gone, and the exit is 0, as with GNU.
#[test]
fn an_empty_output_goes_anywhere() {
    for ran in empty_outputs(run) {
        assert_ran(&ran, &["none"], 0, b"", "");
    }
}

fn empty_outputs(run: impl Fn(Case) -> Ran) -> [Ran; 2] {
    [Out::Full, Out::NoReader].map(|out| {
        run(Case {
            files: &[("none", b"")],
            args: &["none"],
            out,
            ..Case::default()
        })
    })
}

/// Scripts that run the tool as `"$@"` in a folder with the files `f` and `large`,
/// and what GNU `cat` leaves on standard output there.
const FROM_ELSEWHERE: &[(&str, &str)] = &[
    // A writer that pauses, and numbers that go on behind the pipe.
    (
        "mkfifo p; { printf 'a\\n'; sleep 0.3; printf 'b'; } > p & \"$@\" -n p f",
        "     1\ta\n     2\tb1\n     3\t2\n",
    ),
    ("\"$@\" <(printf x; sleep 0.3; printf y) <(printf z)", "xyz"),
    (
        "{ printf in; sleep 0.3; printf put; } | \"$@\" /dev/stdin - f",
        "input1\n2\n",
    ),
    // More than a pipe holds.
    ("\"$@\" <(cat large) | cmp - large && echo same", "same\n"),
    (
        "\"$@\" large < f | cmp - large && \"$@\" /dev/stdin < f",
        "1\n2\n",
    ),
    (
        "mkdir d; cd d; ln -s \"$OLDPWD/f\" out; \"$@\" \"$OLDPWD/f\" ../f out",
        "1\n2\n1\n2\n1\n2\n",
    ),
];

/// Pipes, and names that lead out of the folder, with `tool` as the words that run it.
/// A pipe without a writer blocks, so `timeout` ends each script.
fn reads_from_elsewhere(tool: &[&std::ffi::OsStr], large: &[u8]) {
    let limit = RUN.as_secs().to_string();
    for (script, expected) in FROM_ELSEWHERE {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        std::fs::write(dir.path().join("f"), "1\n2\n").unwrap();
        std::fs::write(dir.path().join("large"), large).unwrap();
        let ran = Command::new("timeout")
            .args([&limit, "bash", "-c", script, "bash"])
            .args(tool)
            .current_dir(dir.path())
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&ran.stdout),
            *expected,
            "{tool:?}: {script}: {ran:?}"
        );
        assert!(
            ran.status.success() && ran.stderr.is_empty(),
            "{tool:?}: {script}: {ran:?}"
        );
    }

    // A terminal by its name: one line, and its end.
    let (mut controller, _device, name) = terminal();
    controller.write_all(b"line\n\x04").unwrap();
    let ran = Command::new("timeout")
        .arg(&limit)
        .args(tool)
        .arg(&name)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&ran.stdout),
        "line\n",
        "{tool:?}: {ran:?}"
    );
    assert!(
        ran.status.success() && ran.stderr.is_empty(),
        "{tool:?}: {ran:?}"
    );
}

/// The two ends of a new terminal, and the name of the one that a program opens.
fn terminal() -> (File, File, PathBuf) {
    let mut ends = [0; 2];
    let none = std::ptr::null_mut();
    // SAFETY: `ends` has room for the two descriptors, and the call may be told nothing
    // else. Each descriptor then has one owner.
    let [controller, device] = unsafe {
        let made = libc::openpty(&mut ends[0], &mut ends[1], none, none.cast(), none.cast());
        assert_eq!(made, 0, "openpty: {}", std::io::Error::last_os_error());
        ends.map(|end| File::from(OwnedFd::from_raw_fd(end)))
    };
    let name = std::fs::read_link(format!("/proc/self/fd/{}", device.as_raw_fd())).unwrap();
    (controller, device, name)
}

/// The native program ends as `ken run` does, and both read pipes and a terminal by
/// their names. The large file holds every octet
/// value, in an order that differs from chunk to chunk.
#[test]
fn the_native_program_equals_the_interpreter() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let artifact = directory.path().join("artifact");
    let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
    // SAFETY: `setrlimit` may be called between fork and exec.
    unsafe {
        build.pre_exec(|| {
            let limit = libc::rlimit {
                rlim_cur: BUILD_SECONDS,
                rlim_max: BUILD_SECONDS,
            };
            if libc::setrlimit(libc::RLIMIT_CPU, &limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let built = build
        .arg("native-build")
        .arg(tool())
        .arg(&artifact)
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(built.status.success(), "native build: {built:?}");

    let large: Vec<u8> = (0..300_000_usize)
        .map(|at| (at % 256 + at / 1_000) as u8)
        .collect();
    let files: [(&str, &[u8]); 3] = [("large", &large), ("some", &large[..5_000]), ("f", TWO)];
    let rows: [(&[&str], &[u8], i32); 5] = [
        (&["-ns", "f"], b"", 0),
        (&["f", "-"], b"p\n\nq", 0),
        (&["missing", "f"], b"", 1),
        (&["large"], b"", 0),
        // More than one chunk, each octet rendered by itself.
        (&["-A", "some"], b"", 0),
    ];
    for (args, stdin, code) in rows {
        let case = || Case {
            files: &files,
            args,
            stdin,
            ..Case::default()
        };
        let interpreted = run(case());
        let native = run_program(Command::new(artifact.join("ken-starter")), case());
        assert!(
            native.stdout == interpreted.stdout,
            "{args:?}: standard output"
        );
        assert_eq!(
            String::from_utf8_lossy(&native.stderr),
            String::from_utf8_lossy(&interpreted.stderr),
            "{args:?}"
        );
        assert_eq!([interpreted.code, native.code], [code, code], "{args:?}");
        if args == ["large"] {
            assert!(native.stdout == large, "the large file is written whole");
        }
    }

    let (tool, native) = (tool(), artifact.join("ken-starter"));
    for ran in empty_outputs(|case| run_program(Command::new(&native), case)) {
        assert_ran(&ran, &["none"], 0, b"", "");
    }
    let ken = env!("CARGO_BIN_EXE_ken");
    reads_from_elsewhere(
        &[ken.as_ref(), "run".as_ref(), tool.as_ref(), "--".as_ref()],
        &large,
    );
    reads_from_elsewhere(&[native.as_ref()], &large);
}

/// The program, and the proofs that are the rest of its source.
fn page_and_proofs() -> (String, String) {
    let blocks = |path: PathBuf| -> String {
        let text = std::fs::read_to_string(path).unwrap();
        let after_marks = text.split("\n```ken\n").skip(1);
        let blocks = after_marks.map(|rest| rest.split_once("\n```\n").unwrap().0);
        blocks.collect::<Vec<_>>().join("\n\n") + "\n"
    };
    (
        blocks(tool()),
        blocks(tool().with_file_name("cat_proof.ken.md")),
    )
}

/// Checks the program with one piece of text replaced, and the proofs as they are. The answer is
/// what `ken` says against it.
fn refusal_of(changes: &[(&str, &str)]) -> Vec<Option<String>> {
    let (page, proofs) = page_and_proofs();
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    std::os::unix::fs::symlink(catalog.canonicalize().unwrap(), dir.path().join("catalog"))
        .unwrap();
    let check = |(right, wrong): &(&str, &str)| {
        if !right.is_empty() {
            assert_eq!(page.matches(right).count(), 1, "the page has {right:?}");
        }
        let joined = dir.path().join("joined.ken");
        let changed = page.replacen(right, wrong, 1);
        std::fs::write(&joined, format!("{changed}\n{proofs}")).unwrap();
        let checked = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("check")
            .arg(&joined)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&checked.stderr).into_owned();
        (!checked.status.success()).then_some(said)
    };
    changes.iter().map(check).collect()
}

fn each_breaks_a_proof(faults: &[(&str, &str)]) {
    for (said, (_, fault)) in refusal_of(faults).iter().zip(faults) {
        let said = said.as_deref().unwrap_or("accepted");
        let is_mismatch = ["error[K0004]", "error[E0038]"]
            .iter()
            .any(|code| said.starts_with(code));
        assert!(is_mismatch, "{fault:?}: {said}");
    }
}

/// APP-COREUTILS-CAT-IS-PROVED. Promise class: durable invariant. MEASURED: `ken check` on the page
/// joined with its proofs. CLAIMED: the program of the page does what the nine theorems say, in the
/// host model and for every input. THE GAP: that Linux answers as the model does, which the rows
/// above sample.
#[test]
fn the_theorems_are_proved() {
    assert_eq!(refusal_of(&[("", "")]), [None]);
}

/// APP-COREUTILS-CAT-IS-PROVED. Promise class: durable invariant. MEASURED: the same with one fault
/// in the numbers: one for blank lines under `-b`, and numbers that go up by two. CLAIMED: the
/// theorems are about the program that runs. THE GAP: as for the next test.
#[test]
fn a_fault_in_the_numbers_breaks_a_proof() {
    each_breaks_a_proof(&[
        ("    NonblankLines ↦ False\n", "    NonblankLines ↦ True\n"),
        (
            "(add_int number (1 : Int)) MidLine held x",
            "(add_int number (2 : Int)) MidLine held x",
        ),
    ]);
}

/// APP-COREUTILS-CAT-IS-PROVED. Promise class: durable invariant. MEASURED: the same with one fault
/// in what is printed: blank lines that are forgotten, a cursor that is lost at the end of a piece,
/// and a number that ends with NUL. CLAIMED: the theorems are about the program that runs. THE GAP:
/// a fault in `label` that keeps its octets visible, which only the rows above see.
#[test]
fn a_fault_in_what_is_printed_breaks_a_proof() {
    each_breaks_a_proof(&[
        (
            "False ↦ shown mode number (LineStart True) held x",
            "False ↦ shown mode number (LineStart False) held x",
        ),
        (
            "MkRendered (list_to_bytes emitted) next\n          };",
            "MkRendered (list_to_bytes emitted) cursor\n          };",
        ),
        ("const tab : UInt8 = 9", "const tab : UInt8 = 0"),
    ]);
}

/// APP-COREUTILS-CAT-IS-PROVED. Promise class: durable invariant. MEASURED: the same with one fault
/// in the run over the operands: it stops at a failed operand, it forgets the failure in the exit
/// code, and numbers begin again at each operand. CLAIMED: the theorems are about `main`, and not
/// only about what it prints. THE GAP: as for the next test.
#[test]
fn a_fault_in_the_run_breaks_a_proof() {
    let after_failure = "(λ_. cat_each cap options next (ExitCode.Failure 1) rest)";
    each_breaks_a_proof(&[
        (after_failure, "(λ_. cat_end next (ExitCode.Failure 1))"),
        (after_failure, "(λ_. cat_each cap options next code rest)"),
        (
            "None ↦ cat_each cap options next code rest;",
            "None ↦ cat_each cap options beginning code rest;",
        ),
    ]);
}

/// APP-COREUTILS-CAT-IS-PROVED. Promise class: durable invariant. MEASURED: the same with one fault
/// in a write: a failed one goes unnoticed, and messages go to standard output. CLAIMED: the
/// theorems are about `main`, and not only about what it prints. THE GAP: how a message reads, which
/// stands on both sides.
#[test]
fn a_fault_in_a_write_breaks_a_proof() {
    each_breaks_a_proof(&[
        (
            "Err cause ↦ Done Cursor IOError cause;",
            "Err _ ↦ Again Cursor IOError next;",
        ),
        (
            "(write ConsoleStream.Stderr (message_line message))",
            "(write ConsoleStream.Stdout (message_line message))",
        ),
    ]);
}
