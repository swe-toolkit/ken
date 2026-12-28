//! RT-NATIVE-CLOSED-STANDARD-STREAMS: a program that starts with a closed standard
//! stream finds `/dev/null` there, natively as in `ken run`. Without that, the
//! next file it opens takes the free number, and console output goes into it.
//!
//! The program opens the file `kept` for writing, never writes to it, writes one
//! line to each output stream, and ends with 10 if standard input was at its end
//! or 11 if it had octets. With an argument it holds `kept` and sleeps instead.
//!
//! Nothing stands between a test and the program: a `timeout` or `env` that is
//! written in Rust would open the closed streams itself, and the program would
//! start with all three open. So each test keeps the deadline itself, and sees
//! which program started and with which streams closed.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::FileExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const KEPT: &str = "octets that the program never writes over\n";
const OUTPUT: &str = "text for output\n";
const ERRORS: &str = "text for errors\n";

/// `timeout` ends a build that waits for ever.
const BUILD_DEADLINE: &str = "600s";
/// A test ends a run that takes longer.
const RUN_DEADLINE: Duration = Duration::from_secs(120);
/// Until a program that holds `kept` has opened it.
const HELD_DEADLINE: Duration = Duration::from_secs(60);

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/closed_standard_streams.ken")
}

/// The native program, built once.
fn native() -> &'static Path {
    static BUILT: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    let (_, program) = BUILT.get_or_init(|| {
        let work = tempfile::tempdir().unwrap();
        let (artifact, profile) = (
            work.path().join("artifact"),
            work.path().join("profile.json"),
        );
        std::fs::write(&profile, PROFILE).unwrap();
        std::fs::create_dir(&artifact).unwrap();
        let built = Command::new("timeout")
            .args(["--kill-after=5s", BUILD_DEADLINE, KEN, "native-build"])
            .args([&fixture(), &artifact, &profile])
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        let program = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        (work, program)
    });
    program
}

/// A library that stands before the C library in the program under test, built
/// once. Before `main` it writes which program this is and which of the three
/// streams are closed. Only the first program that has it does so, since a process
/// that the program starts has it too. It refuses the open that would give the
/// stream `REFUSED_STREAM` to `/dev/null`, if there is one.
fn library() -> &'static Path {
    static BUILT: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    let (_, library) = BUILT.get_or_init(|| {
        let work = tempfile::tempdir().unwrap();
        let (source, library) = (work.path().join("start.c"), work.path().join("libstart.so"));
        std::fs::write(&source, LIBRARY).unwrap();
        let compiled = Command::new("cc")
            .args(["-shared", "-fPIC", "-o"])
            .args([&library, &source])
            .status()
            .expect("compile the library");
        assert!(compiled.success(), "the library did not compile");
        (work, library)
    });
    library
}

const LIBRARY: &str = r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
__attribute__((constructor)) static void started(void) {
  char line[4096 + 4];
  ssize_t length = readlink("/proc/self/exe", line, 4096);
  if (length < 0) _exit(99);
  line[length++] = '\n';
  for (int stream = 0; stream < 3; stream++)
    if (fcntl(stream, F_GETFD) == -1) line[length++] = '0' + stream;
  int file = open(getenv("STARTED"), O_WRONLY | O_CREAT | O_EXCL, 0600);
  if (file == -1 && errno == EEXIST) return;
  if (file == -1 || write(file, line, length) != length || close(file)) _exit(99);
}
/* The caller passes a mode only with a flag that can make a file. */
static int has_mode(int flags) {
  return (flags & O_CREAT) || (flags & O_TMPFILE) == O_TMPFILE;
}
static int refuse(int opened) {
  const char *stream = getenv("REFUSED_STREAM");
  if (!stream || opened != atoi(stream)) return opened;
  close(opened);
  return errno = EACCES, -1;
}
#define REFUSING(name) int name(const char *path, int flags, ...) { \
  int (*next)(const char *, int, ...) = dlsym(RTLD_NEXT, #name); \
  if (!strcmp(path, "/dev/null")) return refuse(next(path, flags)); \
  if (!has_mode(flags)) return next(path, flags); \
  va_list rest; va_start(rest, flags); mode_t mode = va_arg(rest, mode_t); va_end(rest); \
  return next(path, flags, mode); }
REFUSING(open)
REFUSING(open64)
"#;

/// A program under test. It does not outlive the test, whatever that finds.
struct Running(Child);

impl Running {
    fn ended(mut self) -> ExitStatus {
        let since = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(since.elapsed() < RUN_DEADLINE, "no end in {RUN_DEADLINE:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What a program asks for on its way to its first effect.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// It opens `/dev/null`.
    Null,
    /// It asks for its working folder.
    AsksFolder,
    /// It opens its root folder, or an entry in it.
    Opens(PathBuf),
}

/// The system calls that open a file by its name, each with the places of its
/// folder, if it takes one, and of the name among its operands.
const OPENS: [(libc::c_long, Option<usize>, usize); 4] = [
    (libc::SYS_open, None, 0),
    (libc::SYS_creat, None, 0),
    (libc::SYS_openat, Some(0), 1),
    (libc::SYS_openat2, Some(0), 1),
];

/// Makes each open by this thread, and each question for the working folder, wait
/// for an answer on the returned descriptor. The same holds for every process that
/// the thread starts. No tracer is needed: CI runs the tests under one already, and
/// a process has at most one.
fn hold_opens() -> OwnedFd {
    let step = |code: u32, k: u32, jt: u8| libc::sock_filter {
        code: code as u16,
        jt,
        jf: 0,
        k,
    };
    let answer = libc::BPF_RET | libc::BPF_K;
    let calls = OPENS.map(|(call, ..)| call);
    let calls = calls.iter().chain([&libc::SYS_getcwd]);
    let mut filter = vec![step(
        libc::BPF_LD | libc::BPF_W | libc::BPF_ABS,
        std::mem::offset_of!(libc::seccomp_data, nr) as u32,
        0,
    )];
    for call in calls {
        // The next step is for another call, and the one after it for this one.
        let equal = libc::BPF_JMP | libc::BPF_JEQ | libc::BPF_K;
        let other = libc::sock_filter {
            jf: 1,
            ..step(equal, *call as u32, 0)
        };
        filter.extend([other, step(answer, libc::SECCOMP_RET_USER_NOTIF, 0)]);
    }
    filter.push(step(answer, libc::SECCOMP_RET_ALLOW, 0));
    let program = libc::sock_fprog {
        len: filter.len() as u16,
        filter: filter.as_mut_ptr(),
    };
    let (none, one): (libc::c_ulong, libc::c_ulong) = (0, 1);
    // SAFETY: the kernel copies the filter, which outlives the call, and gives a
    // new descriptor, which nothing else owns.
    unsafe {
        let set = libc::prctl(libc::PR_SET_NO_NEW_PRIVS, one, none, none, none);
        assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
        let listener = libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_SET_MODE_FILTER,
            libc::SECCOMP_FILTER_FLAG_NEW_LISTENER,
            &raw const program,
        );
        assert!(listener >= 0, "{}", std::io::Error::last_os_error());
        OwnedFd::from_raw_fd(listener as i32)
    }
}

/// Lets every held call go on, and tells what they asked for, in their order, once
/// no process is left that could make one. `root` is a canonical path.
fn steps(listener: OwnedFd, root: &Path) -> Vec<Step> {
    let receive = libc::_IOWR::<libc::seccomp_notif>(u32::from(b'!'), 0);
    let send = libc::_IOWR::<libc::seccomp_notif_resp>(u32::from(b'!'), 1);
    let mut steps = Vec::new();
    loop {
        let mut ready = libc::pollfd {
            fd: listener.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `ready` is one valid entry.
        unsafe { libc::poll(&mut ready, 1, -1) };
        if ready.revents & libc::POLLIN == 0 {
            if ready.revents == 0 {
                continue; // interrupted
            }
            return steps;
        }
        // SAFETY: the kernel requires a zeroed record and fills it.
        let mut call: libc::seccomp_notif = unsafe { std::mem::zeroed() };
        if unsafe { libc::ioctl(ready.fd, receive, &mut call) } != 0 {
            continue; // the caller died first
        }
        steps.extend(step(&call, root));
        let mut response = libc::seccomp_notif_resp {
            id: call.id,
            val: 0,
            error: 0,
            flags: libc::SECCOMP_USER_NOTIF_FLAG_CONTINUE as u32,
        };
        // SAFETY: `response` answers the call just received.
        unsafe { libc::ioctl(ready.fd, send, &mut response) };
    }
}

/// What a held call means for a test. The caller waits, so its memory stays as it is.
fn step(call: &libc::seccomp_notif, root: &Path) -> Option<Step> {
    let number = libc::c_long::from(call.data.nr);
    if number == libc::SYS_getcwd {
        return Some(Step::AsksFolder);
    }
    let (_, folder, name) = OPENS.into_iter().find(|(open, ..)| *open == number)?;
    let process = PathBuf::from(format!("/proc/{}", call.pid));
    let mut octets = [0; libc::PATH_MAX as usize];
    let read = File::open(process.join("mem"))
        .and_then(|memory| memory.read_at(&mut octets, call.data.args[name]))
        .unwrap();
    let end = octets[..read].iter().position(|octet| *octet == 0).unwrap();
    let name = Path::new(OsStr::from_bytes(&octets[..end]));
    let base = match folder.map(|folder| call.data.args[folder] as i32) {
        None | Some(libc::AT_FDCWD) => process.join("cwd"),
        Some(folder) => process.join(format!("fd/{folder}")),
    };
    // An absolute name replaces the folder. One of no entry stays as it is.
    let asked = std::fs::read_link(base).unwrap_or_default().join(name);
    let path = std::fs::canonicalize(&asked).unwrap_or(asked);
    if path == Path::new("/dev/null") {
        return Some(Step::Null);
    }
    path.starts_with(root).then_some(Step::Opens(path))
}

/// A folder with `kept`, and a file for each of the standard streams.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        std::fs::create_dir(place.path("work")).unwrap();
        std::fs::write(place.path("work/kept"), KEPT).unwrap();
        std::fs::write(place.path("0"), "octets for input\n").unwrap();
        place
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn text(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }

    /// Starts `command` with the streams `closed`.
    fn start(&self, closed: &[u8], mut command: Command) -> Running {
        command
            .current_dir(self.path("work"))
            .env_remove("RUST_MIN_STACK")
            .env("LD_PRELOAD", library())
            .env("STARTED", self.path("started"))
            .stdin(File::open(self.path("0")).unwrap())
            .stdout(File::create(self.path("1")).unwrap())
            .stderr(File::create(self.path("2")).unwrap());
        let closed = closed.to_vec();
        // SAFETY: `close` may be called between fork and exec, and nothing in the
        // child uses its standard streams before the program does.
        unsafe {
            command.pre_exec(move || {
                for stream in &closed {
                    if libc::close((*stream).into()) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        Running(command.spawn().unwrap())
    }

    /// The first program that `start` started was `program`, with these streams
    /// closed and the others open.
    fn assert_started(&self, program: &Path, closed: &[u8]) {
        let program = std::fs::canonicalize(program).unwrap();
        let closed: String = closed.iter().map(u8::to_string).collect();
        let expected = format!("{}\n{closed}", program.display());
        assert_eq!(self.text("started"), expected, "what started");
    }
}

fn unless(closed: bool, text: &str) -> &str {
    if closed {
        ""
    } else {
        text
    }
}

/// Every way to close some of the three streams, and none.
fn ways() -> impl Iterator<Item = Vec<u8>> {
    (0..8u8).map(|way| (0..3).filter(|stream| way >> stream & 1 == 1).collect())
}

/// AC-1 and the read of AC-2.
///
/// Promise class: durable invariant. MEASURED: for each of the eight ways, in both
/// lanes, that the program started with just those streams closed, the octets of
/// `kept`, what reached each stream that was open, and the exit code, which says
/// what the read found. CLAIMED: console output never goes
/// into a file that the program opened, and an open stream stays what it was. THE
/// GAP: one program with one file; the next test looks at the numbers themselves.
#[test]
fn a_closed_stream_takes_no_file_of_the_program() {
    let (source, native) = (fixture(), native());
    for (lane, program) in [("run", Path::new(KEN)), ("native", native)] {
        for closed in ways() {
            let place = Place::new();
            let mut command = Command::new(program);
            if lane == "run" {
                command.arg("run").arg(&source);
            }
            let ended = place.start(&closed, command).ended();
            place.assert_started(program, &closed);
            assert_eq!(
                (
                    place.text("work/kept").as_str(),
                    place.text("1").as_str(),
                    place.text("2").as_str(),
                    ended.code(),
                ),
                (
                    KEPT,
                    unless(closed.contains(&1), OUTPUT),
                    unless(closed.contains(&2), ERRORS),
                    Some(if closed.contains(&0) { 10 } else { 11 }),
                ),
                "{lane}, closed: {closed:?}"
            );
        }
    }
}

/// What each descriptor of the process stands for.
fn descriptors(process: u32) -> BTreeMap<u32, PathBuf> {
    std::fs::read_dir(format!("/proc/{process}/fd"))
        .unwrap()
        .filter_map(|entry| {
            let entry = entry.unwrap();
            let number = entry.file_name().into_string().unwrap().parse().unwrap();
            // One that is closed in between is not listed.
            Some((number, std::fs::read_link(entry.path()).ok()?))
        })
        .collect()
}

/// AC-2 and AC-3.
///
/// Promise class: durable invariant. MEASURED: for each of the eight ways, that the
/// native program started so, and what its descriptors stand for while it holds
/// `kept`. CLAIMED: a closed stream is `/dev/null`, an open one is not replaced, and
/// beside them the program holds only its root folder and `kept`. THE GAP: it is
/// seen once, after the start; a descriptor that was opened and closed again before
/// does not show.
#[test]
fn the_start_opens_the_closed_streams_and_nothing_else() {
    let null = Path::new("/dev/null");
    for closed in ways() {
        let place = Place::new();
        let mut command = Command::new(native());
        command.arg("hold");
        let mut held = place.start(&closed, command);
        let [work, kept] =
            ["work", "work/kept"].map(|name| std::fs::canonicalize(place.path(name)).unwrap());
        let since = Instant::now();
        let found = loop {
            let found = descriptors(held.0.id());
            if found.values().any(|path| *path == kept) {
                break found;
            }
            assert_eq!(held.0.try_wait().unwrap(), None, "closed: {closed:?}");
            assert!(
                since.elapsed() < HELD_DEADLINE,
                "closed: {closed:?}: {found:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        place.assert_started(native(), &closed);
        for stream in 0..3u8 {
            let own = std::fs::canonicalize(place.path(&stream.to_string())).unwrap();
            let expected = if closed.contains(&stream) { null } else { &own };
            assert_eq!(
                found[&stream.into()],
                expected,
                "closed: {closed:?}: {found:?}"
            );
        }
        // A set, since the host holds `kept` twice while it opens it.
        let others: BTreeSet<&PathBuf> = found.range(3..).map(|(_, path)| path).collect();
        assert_eq!(
            others,
            BTreeSet::from([&work, &kept]),
            "closed: {closed:?}: {found:?}"
        );
    }
}

/// The host cannot open `/dev/null` for one stream: the program ends before its
/// first effect. The library refuses that name once it would get the number of the
/// stream.
///
/// Promise class: durable invariant. MEASURED: for each of the eight ways and each
/// stream closed in it, that the program started so, the exit code, the message where
/// standard error was open, that nothing else was written, and that among its system
/// calls none asks for the working folder and none opens the root folder or an entry
/// in it, whether or not the open succeeds. For each way with nothing refused,
/// that it runs as usual under the same library, and that it asks for the folder and
/// opens the root after the last closed stream is `/dev/null`. CLAIMED: no program
/// runs with a closed stream that could not be opened, whether or not an earlier one
/// could, and nothing is opened before. THE GAP: one cause of failure, a refused
/// open; a folder outside the root that is opened early is not looked for.
#[test]
fn a_stream_that_cannot_be_opened_stops_the_start() {
    let refusal = "ken native: standard streams unavailable: Permission denied (os error 13)\n";
    let cells = ways().flat_map(|closed| {
        let refused = closed.clone().into_iter().map(Some);
        std::iter::once(None)
            .chain(refused)
            .map(move |refused| (closed.clone(), refused))
    });
    // Built before a filter is set, which would hold the opens of the build too.
    let _ = (native(), library());
    for (closed, refused) in cells {
        let what = format!("closed: {closed:?}, refused: {refused:?}");
        let place = Place::new();
        let mut command = Command::new(native());
        if let Some(stream) = refused {
            command.env("REFUSED_STREAM", stream.to_string());
        }
        let root = std::fs::canonicalize(place.path("work")).unwrap();
        let (ended, steps) = std::thread::scope(|threads| {
            let (give, take) = std::sync::mpsc::channel();
            // The filter stays with this thread and the program it starts.
            let run = threads.spawn(|| {
                let give = give;
                give.send(hold_opens()).unwrap();
                place.start(&closed, command).ended()
            });
            let steps = steps(take.recv().unwrap(), &root);
            (run.join().unwrap(), steps)
        });
        place.assert_started(native(), &closed);
        let (output, errors, code) = match refused {
            None => {
                let input_ends = closed.contains(&0);
                (OUTPUT, ERRORS, if input_ends { 10 } else { 11 })
            }
            Some(_) => ("", refusal, 1),
        };
        assert_eq!(
            (
                place.text("1").as_str(),
                place.text("2").as_str(),
                place.text("work/kept").as_str(),
                ended.code()
            ),
            (
                unless(closed.contains(&1), output),
                unless(closed.contains(&2), errors),
                KEPT,
                Some(code)
            ),
            "{what}: {steps:?}"
        );
        let after = steps.iter().position(|step| *step != Step::Null);
        if refused.is_some() {
            assert_eq!(after, None, "{what}: {steps:?}");
            continue;
        }
        assert_eq!(after, Some(closed.len()), "{what}: {steps:?}");
        let after = &steps[closed.len()..];
        for expected in [Step::AsksFolder, Step::Opens(root)] {
            assert!(after.contains(&expected), "{what}: {steps:?}");
        }
        assert!(!after.contains(&Step::Null), "{what}: {steps:?}");
    }
}
