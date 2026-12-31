//! RT-HOST-NICENESS: a program reads its niceness, adds a number to it, and starts children that
//! have the new one (spec 38 §1.11.5 and §1.17), through `Capability.System.Host` and
//! `Capability.Process.Child`.
//!
//! One program reads and changes as its arguments say, and another one starts children beside its
//! changes. `ken run` and the native executable run them, and both must answer alike. Each run
//! starts at the niceness of this test plus 4, cut to 19, so that a number that is set can be told
//! from one that is added, and without the privilege to go lower. What only a privileged user can
//! do, and answers that no system gives twice, come from a library that stands before the C
//! library. The rows change this test's own processes and their children, never another process.
//!
//! Linux keeps the niceness per thread, and `ken run` runs a program on a thread of its own. So
//! the program says its own niceness, and a child says its own; `/proc` is not asked about `ken`.
//!
//! Seeds: `conformance/surface/ffi-io/seed-host-niceness.md`.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ken_elaborator::ElabEnv;

const KEN: &str = env!("CARGO_BIN_EXE_ken");
/// Its arguments are readings and changes.
const WORDS: &str = "host_niceness.ken";
/// Its arguments are the names of children.
const CHILDREN: &str = "host_niceness_children.ken";
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// The deadlines in seconds. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: u64 = 600;
const RUN_DEADLINE: u64 = 120;

const DENIED: &str = "permission denied";

/// The niceness of this thread, as the kernel shows it.
fn niceness() -> i64 {
    let stat = std::fs::read_to_string("/proc/thread-self/stat").unwrap();
    // The name in the second field can hold anything. The niceness is the 19th field.
    let (_, fields) = stat.rsplit_once(") ").unwrap();
    fields.split(' ').nth(16).unwrap().parse().unwrap()
}

/// Not a row by itself: the program under test starts it as its child. It waits for the end of its
/// input and then notes the niceness that it has.
#[test]
fn the_child_notes_its_niceness() {
    let Some(record) = std::env::var_os("NICENESS_RECORD") else {
        return;
    };
    let name = std::env::var("NICENESS_CHILD").unwrap();
    std::io::stdin().read_to_end(&mut Vec::new()).unwrap();
    let mut record = std::fs::OpenOptions::new().append(true).create(true).open(record).unwrap();
    record.write_all(format!("{name} {}\n", niceness()).as_bytes()).unwrap();
}

fn bounded(program: &Path, seconds: u64) -> Command {
    let mut command = Command::new("timeout");
    command
        .arg("--kill-after=5s")
        .arg(format!("{seconds}s"))
        .arg(program)
        .env_remove("RUST_MIN_STACK");
    command
}

/// A program in both lanes. The native one is built once.
struct Lanes {
    work: tempfile::TempDir,
    source: PathBuf,
    native: PathBuf,
}

impl Lanes {
    fn new(program: &str) -> Self {
        let work = tempfile::tempdir().unwrap();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(program);
        let (artifact, profile) = (work.path().join("artifact"), work.path().join("profile.json"));
        std::fs::write(&profile, PROFILE).unwrap();
        std::fs::create_dir(&artifact).unwrap();
        let built = bounded(Path::new(KEN), BUILD_DEADLINE)
            .arg("native-build")
            .args([&source, &artifact, &profile])
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        let native = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        Self { work, source, native }
    }

    /// Runs both lanes with these arguments, each in a process that `prepare` has changed before
    /// it starts, and holds every line of the program, and then of the record, against `expected`.
    /// `%` stands for two arguments, the executable of a child and the record.
    fn answer(&self, arguments: &str, prepare: impl Fn(&mut Command), expected: &[String]) {
        let record = self.work.path().join("record");
        let mut interpreter = bounded(Path::new(KEN), RUN_DEADLINE);
        interpreter.arg("run").arg(&self.source).arg("--");
        let native = bounded(&self.native, RUN_DEADLINE);
        for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
            std::fs::write(&record, "").unwrap();
            for argument in arguments.split(' ') {
                match argument {
                    "%" => command.arg(std::env::current_exe().unwrap()).arg(&record),
                    word => command.arg(word),
                };
            }
            prepare(&mut command);
            let output = command.output().unwrap();
            assert_eq!(output.status.code(), Some(0), "{lane}, {arguments}: {output:?}");
            assert!(output.stderr.is_empty(), "{lane}, {arguments}: {output:?}");
            let said = String::from_utf8(output.stdout).unwrap();
            let noted = std::fs::read_to_string(&record).unwrap();
            let found: Vec<_> = said.lines().chain(noted.lines()).collect();
            assert_eq!(found, expected, "{lane}, {arguments}");
        }
    }
}

/// Starts the program at this niceness, as a user who may not lower it: with the limit for that at
/// zero, and for root without the privilege.
fn at(command: &mut Command, niceness: i64) {
    const CAP_SYS_NICE: libc::c_ulong = 23;
    let failed = || Err(std::io::Error::last_os_error());
    // SAFETY: the closure makes system calls for its own process and allocates nothing.
    unsafe {
        command.pre_exec(move || {
            let limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
            if libc::setpriority(libc::PRIO_PROCESS, 0, niceness as libc::c_int) != 0
                || libc::setrlimit(libc::RLIMIT_NICE, &limit) != 0
            {
                return failed();
            }
            if libc::geteuid() == 0 && libc::prctl(libc::PR_CAPBSET_DROP, CAP_SYS_NICE) != 0 {
                return failed();
            }
            Ok(())
        });
    }
}

/// Makes `call` fail with `errno` in the program and in all that it starts.
fn refuse(command: &mut Command, call: libc::c_long, errno: i32) {
    let step = |code: u32, jt, jf, k| libc::sock_filter { code: code as u16, jt, jf, k };
    let answer = libc::BPF_RET | libc::BPF_K;
    let number = std::mem::offset_of!(libc::seccomp_data, nr) as u32;
    let mut filter = [
        step(libc::BPF_LD | libc::BPF_W | libc::BPF_ABS, 0, 0, number),
        step(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 0, 1, call as u32),
        step(answer, 0, 0, libc::SECCOMP_RET_ERRNO | errno as u32),
        step(answer, 0, 0, libc::SECCOMP_RET_ALLOW),
    ];
    // SAFETY: the closure makes two system calls and allocates nothing. The kernel copies the
    // filter, which the closure owns, before the call returns.
    unsafe {
        command.pre_exec(move || {
            let program =
                libc::sock_fprog { len: filter.len() as u16, filter: filter.as_mut_ptr() };
            let done = libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
                && libc::prctl(libc::PR_SET_SECCOMP, libc::SECCOMP_MODE_FILTER, &program) == 0;
            if done { Ok(()) } else { Err(std::io::Error::last_os_error()) }
        });
    }
}

/// Where the runs start.
fn start() -> i64 {
    (niceness() + 4).min(19)
}

fn lines(lines: &[&dyn std::fmt::Display]) -> Vec<String> {
    lines.iter().map(|line| line.to_string()).collect()
}

/// Durable host-behavior invariant (spec 38 §1.11.5).
///
/// MEASURED: in both lanes the niceness that the program reads, and reads again after each of two
/// changes of 3; at the end, what a child has that was started before the changes, and one that
/// was started after them. CLAIMED: each change is added to the niceness of the thread that starts
/// the children, and a child that runs already keeps its own. THE GAP: with a start at 14 or more
/// the second change is cut, with 17 or more the first one is, and at 19 no row here can tell a
/// change from none. The test starts there if its own niceness is 10, 13 or 15.
#[test]
fn a_change_is_added_and_a_later_child_has_it() {
    let start = start();
    let [once, twice] = [3, 6].map(|more| (start + more).min(19));
    let (held, later) = (format!("held {start}"), format!("later {twice}"));
    Lanes::new(CHILDREN).answer(
        "% held later",
        |command| at(command, start),
        &lines(&[&start, &"changed", &once, &"changed", &twice, &held, &later]),
    );
}

/// Durable host-behavior invariant (spec 38 §1.11.5).
///
/// MEASURED: in both lanes the answers to changes far beyond the range, of either sign, and to -1,
/// from a user who may not lower the niceness, with a reading after each. CLAIMED: every `Int` is
/// taken, the sum is cut and not refused, a change keeps its sign whatever its length, and a
/// refusal is the system's and leaves the niceness. THE GAP: at a start of 19 the changes upwards
/// show nothing; the stated rows below do not depend on the start.
#[test]
fn a_change_beyond_the_range_is_cut_and_a_lower_number_is_refused() {
    let lanes = Lanes::new(WORDS);
    let start = start();
    let kept: [&dyn std::fmt::Display; 2] = [&DENIED, &start];
    let up: [&dyn std::fmt::Display; 2] = [&"changed", &19];
    lanes.answer(
        "-1 read -100 read -2^200 read 2^200 read",
        |command| at(command, start),
        &lines(&[kept, kept, kept, up].concat()),
    );
    let down: [&dyn std::fmt::Display; 2] = [&DENIED, &19];
    lanes.answer("100 read -1 read", |command| at(command, start), &lines(&[up, down].concat()));
}

/// Durable host-error invariant (spec 38 §1.8, §1.11.5 and §1.17).
///
/// MEASURED: in both lanes the answers when a filter refuses one of the two system calls, with
/// `EACCES` and with `EPERM`. CLAIMED: a change of 0 asks the system too, and a call that fails is
/// an error of its own kind, also when a change reads the niceness first. THE GAP: if the reading
/// is refused, no reading can show that nothing was changed.
#[test]
fn a_refused_call_is_an_error_also_for_a_change_of_zero() {
    let lanes = Lanes::new(WORDS);
    let start = start();
    for (errno, error) in [(libc::EACCES, DENIED), (libc::EPERM, "other 1")] {
        lanes.answer(
            "read 0 read 3 read",
            |command| {
                at(command, start);
                refuse(command, libc::SYS_setpriority, errno);
            },
            &lines(&[&start, &error, &start, &error, &start]),
        );
        lanes.answer(
            "read 3 read",
            |command| {
                at(command, start);
                refuse(command, libc::SYS_getpriority, errno);
            },
            &lines(&[&error, &error, &error]),
        );
    }
}

/// Stands before the C library in both lanes. With `NICENESS_ANSWERS` each reading gets the next
/// word, a number with or without an `errno` after a colon. With `NICENESS_START` the library keeps
/// a niceness that anyone may lower, begins with this one, and writes each change to the record as
/// `set`, the kind, the number of the process, and the niceness.
const PRIORITIES: &str = r#"
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <unistd.h>

static int kept, begun;

static int stated(void) {
  static const char *rest;
  if (!rest) rest = getenv("NICENESS_ANSWERS");
  char *end;
  int number = strtol(rest, &end, 10);
  if (end == rest) _exit(99);
  if (*end == ':') errno = strtol(end + 1, &end, 10);
  rest = end;
  return number;
}

int getpriority(__priority_which_t which, id_t who) {
  if (which != PRIO_PROCESS || who) _exit(98);
  if (getenv("NICENESS_ANSWERS")) return stated();
  if (!begun++) kept = atoi(getenv("NICENESS_START"));
  return kept;
}

int setpriority(__priority_which_t which, id_t who, int niceness) {
  char line[64];
  int length = snprintf(line, sizeof line, "set %d %d %d\n", (int)which, (int)who, niceness);
  int file = open(getenv("NICENESS_CHANGES"), O_WRONLY | O_APPEND);
  if (file < 0 || write(file, line, length) != length || close(file)) _exit(97);
  kept = niceness;
  return 0;
}
"#;

/// Durable host-behavior invariant (spec 38 §1.11.5 and §1.17).
///
/// MEASURED: in both lanes eight readings whose answers and errors are stated, one after the other;
/// and changes of a niceness that a library keeps and anyone may lower, with every number that the
/// system is asked to set. CLAIMED: -1 is an answer unless the call failed, whatever error came
/// before it; a number outside the range is `Unsupported`; no answer is kept; a niceness below zero
/// keeps its sign; the sum is cut at -20 too; and the system is asked for the program itself alone,
/// each time. THE GAP: the numbers are the library's; that a real system takes them is seen above.
#[test]
fn stated_answers_and_a_niceness_that_may_go_down() {
    let lanes = Lanes::new(WORDS);
    let library = lanes.work.path().join("priorities.so");
    let source = library.with_extension("c");
    std::fs::write(&source, PRIORITIES).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"]).args([&library, &source]);
    assert!(cc.status().unwrap().success(), "compile priorities.c");
    let before = |command: &mut Command, name: &str, value: &str| {
        command
            .env("LD_PRELOAD", &library)
            .env(name, value)
            .env("NICENESS_CHANGES", lanes.work.path().join("record"));
    };
    lanes.answer(
        "read read read read read read read read",
        |command| before(command, "NICENESS_ANSWERS", "-1:13 -1 6 -1:1 -20 19 -21 20"),
        &lines(&[&DENIED, &-1, &6, &"other 1", &-20, &19, &"unsupported", &"unsupported"]),
    );
    lanes.answer(
        "read -1 read -100 read 0 read 2^200 read -2^200 read",
        |command| before(command, "NICENESS_START", "0"),
        &lines(&[
            &0, &"changed", &-1, &"changed", &-20, &"changed", &-20, &"changed", &19, &"changed",
            &-20, &"set 0 0 -1", &"set 0 0 -20", &"set 0 0 -20", &"set 0 0 19", &"set 0 0 -20",
        ]),
    );
}

/// Durable authority invariant (spec 38 §1.11.5, 62 §1).
///
/// MEASURED: a function that changes the niceness, with the label, without it, and without the
/// import. CLAIMED: a function cannot change it without showing `Process` in its row, and the
/// operation comes only by its import and takes a capability. THE GAP: what a capability without
/// the right answers is a unit row in `ken-host` and in `ken-interp`, since every program that
/// declares `Process` has the right.
#[test]
fn a_function_that_changes_the_niceness_shows_the_label() {
    let import = "import Capability.Process.Child (change_niceness)\n\n";
    let check = |import: &str, row: &str, operands: &str| {
        let mut env = ElabEnv::new().unwrap();
        env.set_catalog_roots_v1(&[
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
        ])
        .unwrap();
        let source = format!(
            "{import}proc slower (cap : Cap FullAccess) : HostIO FullAccess (Result ResourceError Unit) \
             visits [{row}] =\n  change_niceness FullAccess {operands}\n"
        );
        env.elaborate_file(&source).map(|_| ()).map_err(|error| format!("{error:?}"))
    };
    assert_eq!(check(import, "Process", "cap (1 : Int)"), Ok(()));
    let hidden = check(import, "System", "cap (1 : Int)").unwrap_err();
    assert!(hidden.contains("EffectEscapes") && hidden.contains("Process"), "{hidden}");
    let unknown = check("", "Process", "cap (1 : Int)").unwrap_err();
    assert!(unknown.contains("UnboundName") && unknown.contains("change_niceness"), "{unknown}");
    assert!(check(import, "Process", "(1 : Int)").is_err(), "without a capability");
}
