//! RT-HOST-FACTS-OF-THE-SYSTEM: what the system says about itself and about the
//! process (spec 38 §1.17), through `Capability.System.Host`.
//!
//! One program writes every fact; `ken run` and the native executable run it, and
//! both answers are held against what the system's own tools and `/proc` say on
//! the same machine at the same time. What a machine does not show by itself, such
//! as a real user that is not the effective one, comes from a library that stands
//! before the C library and states what the system calls read.
//!
//! Seeds: `conformance/surface/ffi-io/seed-system-host-facts.md`.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ken_elaborator::ElabEnv;

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const REPORT: &str = "every_host_operation/system.ken";
const ASKED_AGAIN: &str = "system_facts_asked_again.ken";

/// The deadlines in seconds. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: u64 = 600;
const RUN_DEADLINE: u64 = 120;

fn bounded(program: &Path, seconds: u64) -> Command {
    let mut command = Command::new("timeout");
    command
        .arg("--kill-after=5s")
        .arg(format!("{seconds}s"))
        .arg(program)
        .env_remove("RUST_MIN_STACK");
    command
}

/// What a tool of the system prints, without the last newline.
fn told(program: &str, argument: &str) -> String {
    let output = Command::new(program)
        .arg(argument)
        .env("LC_ALL", "C")
        // `nproc` follows them, and they say nothing about the system.
        .env_remove("OMP_NUM_THREADS")
        .env_remove("OMP_THREAD_LIMIT")
        .output()
        .unwrap();
    assert!(output.status.success(), "{program} {argument}: {output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    text.strip_suffix('\n').unwrap().to_string()
}

/// The processors that this thread may use, by number, as the kernel lists them.
/// A child starts with the same ones.
fn usable_processors() -> Vec<usize> {
    let status = std::fs::read_to_string("/proc/thread-self/status").unwrap();
    let list = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
        .expect("the kernel lists the processors");
    list.trim()
        .split(',')
        .flat_map(|range| {
            let (first, last) = range.split_once('-').unwrap_or((range, range));
            first.parse::<usize>().unwrap()..=last.parse().unwrap()
        })
        .collect()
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
        let source =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(program);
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

    /// Runs both lanes with `prepare` applied to each process before it starts,
    /// and gives the one answer of both.
    fn agree(&self, prepare: impl Fn(&mut Command)) -> Output {
        let mut interpreter = bounded(Path::new(KEN), RUN_DEADLINE);
        interpreter.arg("run").arg(&self.source);
        let mut native = bounded(&self.native, RUN_DEADLINE);
        prepare(&mut interpreter);
        prepare(&mut native);
        let (interpreter, native) = (interpreter.output().unwrap(), native.output().unwrap());
        assert_eq!(interpreter, native, "`ken run` and the native program differ");
        native
    }
}

/// The report of a run in which every call is answered.
fn lines(output: Output) -> Vec<String> {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    text.lines().map(str::to_string).collect()
}

/// `id -G` puts the effective group first and leaves out repeats.
fn as_id_lists(effective: &str, further: &str) -> String {
    let mut seen = BTreeSet::new();
    std::iter::once(effective)
        .chain(further.split_whitespace())
        .filter(|group| seen.insert(group.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Durable invariant. MEASURED: the report of both lanes beside `uname`, `nproc`,
/// `id` and `/proc/thread-self/status`, with the processors that this test has and
/// again with one of them. CLAIMED: each fact is the system's, in its own place,
/// and the first number of processors is that of the process. THE GAP: this
/// process has equal real and effective numbers, so an exchange of those shows
/// in the row with stated readings and not here.
#[test]
fn both_lanes_report_what_the_tools_of_the_system_say() {
    let lanes = Lanes::new(REPORT);
    let usable = usable_processors();
    let installed = told("nproc", "--all");
    // On a machine with one processor the two numbers could change places.
    assert!(
        usable.len() > 1 && installed.parse::<usize>().unwrap() > 1,
        "this row needs a machine with more than one processor: {usable:?} of {installed}"
    );

    let report = lines(lanes.agree(|_| {}));
    let names = ["-s", "-n", "-r", "-v", "-m"].map(|option| told("uname", option));
    let distinct: BTreeSet<_> = names.iter().collect();
    assert_eq!(distinct.len(), names.len(), "equal names could change places: {names:?}");
    assert_eq!(report[..5], names);
    assert_eq!(report[5..7], [usable.len().to_string(), installed.clone()]);
    let identity = ["-ru", "-u", "-rg", "-g"].map(|option| told("id", option));
    assert_eq!(report[7..11], identity);
    assert_eq!(as_id_lists(&report[10], &report[11]), told("id", "-G"));
    // One line for each name, processor count and identity, and one for the groups.
    assert_eq!(report.len(), names.len() + 2 + identity.len() + 1);

    let one = *usable.last().unwrap();
    let restricted = lines(lanes.agree(|command| on_processor(command, one)));
    assert_eq!(restricted[5..7], ["1".to_string(), installed]);
    assert_eq!(restricted[..5], report[..5]);
    assert_eq!(restricted[7..], report[7..]);
}

/// Lets the program run on this processor alone.
fn on_processor(command: &mut Command, processor: usize) {
    // SAFETY: the closure makes one system call and allocates nothing.
    unsafe {
        command.pre_exec(move || {
            let mut set: libc::cpu_set_t = std::mem::zeroed();
            libc::CPU_SET(processor, &mut set);
            match libc::sched_setaffinity(0, std::mem::size_of_val(&set), &set) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            }
        });
    }
}

/// Makes `call` fail with `errno` in the program and in all that it starts.
fn refuse(command: &mut Command, call: libc::c_long, errno: i32) {
    let step = |code: u32, jt, jf, k| libc::sock_filter { code: code as u16, jt, jf, k };
    let answer = libc::BPF_RET | libc::BPF_K;
    let mut filter = [
        step(
            libc::BPF_LD | libc::BPF_W | libc::BPF_ABS,
            0,
            0,
            std::mem::offset_of!(libc::seccomp_data, nr) as u32,
        ),
        step(libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K, 0, 1, call as u32),
        step(answer, 0, 0, libc::SECCOMP_RET_ERRNO | errno as u32),
        step(answer, 0, 0, libc::SECCOMP_RET_ALLOW),
    ];
    // SAFETY: the closure makes two system calls and allocates nothing. The
    // kernel copies the filter, which the closure owns, before the call returns.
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

/// Durable invariant. MEASURED: the report of both lanes with one system call at
/// a time refused by a filter. CLAIMED: the program gets the error of the system,
/// `EPERM` as `Other 1` and `EACCES` as `PermissionDenied`, for that fact alone,
/// and never a made-up answer. The user row is red if the reading is `getuid`,
/// which cannot fail. THE GAP: the number of installed processors comes from
/// files, and its missing answer is a unit row in `ken-host`.
#[test]
fn a_refused_call_is_an_error_and_not_an_answer() {
    let lanes = Lanes::new(REPORT);
    let all = lines(lanes.agree(|_| {}));
    // The lines that the error stands for, by the call that is refused.
    let rows = [
        ("uname", libc::SYS_uname, libc::EPERM, "other 1", 0..5),
        ("uname", libc::SYS_uname, libc::EACCES, "permission denied", 0..5),
        ("sched_getaffinity", libc::SYS_sched_getaffinity, libc::EPERM, "other 1", 5..7),
        ("getresuid", libc::SYS_getresuid, libc::EPERM, "other 1", 7..12),
        ("getresgid", libc::SYS_getresgid, libc::EPERM, "other 1", 7..12),
        ("getgroups", libc::SYS_getgroups, libc::EPERM, "other 1", 7..12),
    ];
    let mut wrong = Vec::new();
    for (name, call, errno, error, replaced) in rows {
        let output = lanes.agree(|command| refuse(command, call, errno));
        let mut expected = all.clone();
        expected.splice(replaced, [error.to_string()]);
        let found = String::from_utf8(output.stdout).unwrap();
        if output.status.code() != Some(1) || !found.lines().eq(expected.iter()) {
            wrong.push(format!("{name} {errno}: {:?} {found:?}, not {expected:?}", output.status));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Stands before the C library in both lanes, and notes each reading in the file
/// `FACTS_RECORD`: `n` for the names, `c` for the number of installed processors,
/// `u`, `g` and `l` for the user, the group and the list of further groups.
///
/// With `FACTS=stated` the readings are the ones below. With `FACTS=live` they are
/// the system's, and the reading of the names also leaves the thread that asks
/// with only the last of its processors.
const READINGS: &str = r#"
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <stdlib.h>
#include <string.h>
#include <sys/utsname.h>
#include <unistd.h>

static int is(const char *mode) {
  const char *chosen = getenv("FACTS");
  return chosen && !strcmp(chosen, mode);
}

static void note(const char *what) {
  int file = open(getenv("FACTS_RECORD"), O_WRONLY | O_APPEND | O_CREAT, 0600);
  if (file < 0 || write(file, what, 1) != 1 || close(file)) _exit(99);
}

int uname(struct utsname *names) {
  int (*real)(struct utsname *) = dlsym(RTLD_NEXT, "uname");
  int status = real(names);
  if (is("stated")) memcpy(names->nodename, "n\xff\n\0x", 6);
  if (is("live")) {
    cpu_set_t set;
    if (sched_getaffinity(0, sizeof set, &set)) _exit(98);
    int last = CPU_SETSIZE - 1;
    while (!CPU_ISSET(last, &set)) last--;
    CPU_ZERO(&set);
    CPU_SET(last, &set);
    if (sched_setaffinity(0, sizeof set, &set)) _exit(97);
  }
  note("n");
  return status;
}

long sysconf(int name) {
  static const long stated[] = {2, 3, 0, -1};
  static unsigned call;
  long (*real)(int) = dlsym(RTLD_NEXT, "sysconf");
  if (name != _SC_NPROCESSORS_CONF) return real(name);
  note("c");
  return is("stated") ? stated[call++ % 4] : real(name);
}

int getresuid(uid_t *one, uid_t *two, uid_t *three) {
  static uid_t call;
  int (*real)(uid_t *, uid_t *, uid_t *) = dlsym(RTLD_NEXT, "getresuid");
  note("u");
  if (!is("stated")) return real(one, two, three);
  *one = 101, *two = 202 + call++, *three = 303;
  return 0;
}

int getresgid(gid_t *one, gid_t *two, gid_t *three) {
  int (*real)(gid_t *, gid_t *, gid_t *) = dlsym(RTLD_NEXT, "getresgid");
  note("g");
  if (!is("stated")) return real(one, two, three);
  *one = 404, *two = 505, *three = 606;
  return 0;
}

int getgroups(int size, gid_t *list) {
  int (*real)(int, gid_t *) = dlsym(RTLD_NEXT, "getgroups");
  note("l");
  if (!is("stated")) return real(size, list);
  if (size && size < 2) return errno = EINVAL, -1;
  if (size) list[0] = 808, list[1] = 707;
  return 2;
}
"#;

/// Durable invariant. MEASURED: seven questions in one process, by both lanes:
/// the processors, the names, the processors three times more, the identity twice.
/// Once with the system's readings, where the thread loses its processors but one
/// after the first question; once with stated readings, which change from one
/// question to the next. CLAIMED: each question reads the system again and nothing
/// is kept; a name ends at its first zero and is not decoded; a number of
/// installed processors below one is `Unsupported`; the real, the effective and
/// the saved number are told apart, and the further groups keep their order. THE
/// GAP: the names of a real system do not change here.
#[test]
fn every_question_reads_the_system_again() {
    let lanes = Lanes::new(ASKED_AGAIN);
    let library = lanes.work.path().join("readings.so");
    let source = library.with_extension("c");
    std::fs::write(&source, READINGS).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"]).args([&library, &source]).arg("-ldl");
    assert!(cc.status().unwrap().success(), "compile readings.c");

    let record = lanes.work.path().join("record");
    let ask = |mode: &str, processor: Option<usize>| {
        std::fs::write(&record, "").unwrap();
        let output = lanes.agree(|command| {
            command.env("LD_PRELOAD", &library).env("FACTS", mode).env("FACTS_RECORD", &record);
            if let Some(processor) = processor {
                on_processor(command, processor);
            }
        });
        assert_eq!(output.status.code(), Some(0), "{mode}: {output:?}");
        // One reading for each question, in the order of the questions, by one
        // lane after the other. The list is asked for its length and then read.
        let readings = "cncccugllugll".repeat(2);
        assert_eq!(std::fs::read_to_string(&record).unwrap(), readings, "{mode}");
        output.stdout
    };

    let usable = usable_processors();
    let installed = told("nproc", "--all");
    assert!(usable.len() > 1, "this row needs more than one processor: {usable:?}");
    let live = String::from_utf8(ask("live", None)).unwrap();
    let one = format!("1 {installed} ");
    let expected = [&format!("{} {installed} ", usable.len()), &told("uname", "-n"), &one, &one, &one];
    let live: Vec<_> = live.lines().collect();
    assert_eq!(live[..5], expected);
    assert_eq!(live[5], live[6]);

    let mut expected = b"1 2 \nn\xff\n\n1 3 \nunsupported\nunsupported\n".to_vec();
    expected.extend(b"101 202 404 505 808 707 \n101 203 404 505 808 707 \n");
    let stated = ask("stated", usable.last().copied());
    assert_eq!(stated, expected, "{}", String::from_utf8_lossy(&stated));
}

/// Durable invariant. MEASURED: three functions that ask, each with the label and
/// without it. CLAIMED: a function cannot ask the system without showing `System`
/// in its row.
#[test]
fn a_function_that_asks_shows_the_label() {
    let asks = [
        ("system_names", "SystemNames"),
        ("system_processors", "SystemProcessors"),
        ("process_identity", "ProcessIdentity"),
    ];
    for (operation, answer) in asks {
        let check = |row: &str| {
            let mut env = ElabEnv::new().unwrap();
            env.set_catalog_roots_v1(&[
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
            ])
            .unwrap();
            let source = format!(
                "import Capability.System.Host ({operation})\n\
                 proc asks : HostIO ANone (Result IOError {answer}) visits [{row}] =\n  \
                 {operation} ANone\n"
            );
            env.elaborate_file(&source).map(|_| ()).map_err(|error| format!("{error:?}"))
        };
        assert_eq!(check("System"), Ok(()), "{operation} with the label");
        let refused = check("").expect_err("a hidden question is refused");
        assert!(
            refused.contains("EffectEscapes") && refused.contains("System"),
            "{operation}: {refused}"
        );
    }
}
