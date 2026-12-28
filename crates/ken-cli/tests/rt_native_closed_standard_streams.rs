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
use std::fs::File;
use std::os::unix::process::{CommandExt, ExitStatusExt};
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

/// What a program does on its way to its first effect.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// It opens `/dev/null`.
    Null,
    /// It asks for its working folder.
    AsksFolder,
    /// It has opened its root folder, or a file in it.
    Opens(PathBuf),
}

/// Lets a program that asked to be traced run to its end, and tells what it did.
/// The system stops it at each system call, so an open is seen whatever function
/// made it: the C library's `fopen` does not pass through a preloaded `open`.
///
/// The steps are those of the program's first thread. `root` is a canonical path.
fn traced(running: Running, root: &Path) -> (ExitStatus, Vec<Step>) {
    let process = libc::pid_t::try_from(running.0.id()).unwrap();
    let null = std::ptr::null_mut::<libc::c_void>();
    let (mut steps, mut known) = (Vec::new(), BTreeMap::new());
    let (mut first, since) = (true, Instant::now());
    loop {
        let mut status = 0;
        // SAFETY: the call writes one number.
        let found = unsafe { libc::waitpid(process, &mut status, libc::WNOHANG) };
        if found == 0 {
            assert!(since.elapsed() < RUN_DEADLINE, "no end in {RUN_DEADLINE:?}");
            std::thread::sleep(Duration::from_micros(50));
            continue;
        }
        assert_eq!(found, process, "{}", std::io::Error::last_os_error());
        if !libc::WIFSTOPPED(status) {
            // It is gone, and its number may be another's: nothing is left to end.
            std::mem::forget(running);
            return (ExitStatus::from_raw(status), steps);
        }
        let mut signal = libc::WSTOPSIG(status);
        if first {
            // The stop at the start of the program.
            let options = libc::PTRACE_O_TRACESYSGOOD | libc::PTRACE_O_EXITKILL;
            // SAFETY: the process is stopped, and this thread is its tracer.
            let set = unsafe { libc::ptrace(libc::PTRACE_SETOPTIONS, process, null, options) };
            assert_eq!(set, 0, "{}", std::io::Error::last_os_error());
            (first, signal) = (false, 0);
        } else if signal == libc::SIGTRAP | 0x80 {
            signal = 0;
            steps.extend(step(process, root, &mut known));
        }
        // SAFETY: as above.
        let went = unsafe {
            libc::ptrace(
                libc::PTRACE_SYSCALL,
                process,
                null,
                libc::c_long::from(signal),
            )
        };
        assert_eq!(went, 0, "{}", std::io::Error::last_os_error());
    }
}

/// What the system call at which the process stopped means for a test. `known` has
/// the descriptors that were seen before.
fn step(process: libc::pid_t, root: &Path, known: &mut BTreeMap<i64, PathBuf>) -> Option<Step> {
    // SAFETY: the structure is plain numbers. The process is stopped at a system
    // call, this thread is its tracer, and the system writes no more than the size
    // it is given. It says which of the parts it wrote.
    let (entered, left) = unsafe {
        let mut call: libc::ptrace_syscall_info = std::mem::zeroed();
        let size = std::mem::size_of_val(&call);
        let written = libc::ptrace(
            libc::PTRACE_GET_SYSCALL_INFO,
            process,
            size,
            std::ptr::from_mut(&mut call),
        );
        assert!(written > 0, "{}", std::io::Error::last_os_error());
        match call.op {
            libc::PTRACE_SYSCALL_INFO_ENTRY => (Some(call.u.entry.nr), None),
            libc::PTRACE_SYSCALL_INFO_EXIT if call.u.exit.is_error == 0 => {
                (None, Some(call.u.exit.sval))
            }
            _ => (None, None),
        }
    };
    if entered == Some(libc::SYS_getcwd as u64) {
        return Some(Step::AsksFolder);
    }
    // An answer that is the number of an open file, and was not before.
    let number = left.filter(|answer| (0..1024).contains(answer))?;
    let path = std::fs::read_link(format!("/proc/{process}/fd/{number}")).ok()?;
    if known.insert(number, path.clone()).as_ref() == Some(&path) {
        return None;
    }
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
/// calls none asks for the working folder and none opens the root folder or a file in
/// it. For each way with nothing refused, that it runs as usual under the same
/// library, and that it asks for the folder and opens the root after the last closed
/// stream is `/dev/null`. CLAIMED: no program runs with a closed stream that could not
/// be opened, whether or not an earlier one could, and nothing is opened before. THE
/// GAP: one cause of failure, a refused open; an open that fails is not seen, nor one
/// by another thread.
#[test]
fn a_stream_that_cannot_be_opened_stops_the_start() {
    let refusal = "ken native: standard streams unavailable: Permission denied (os error 13)\n";
    let cells = ways().flat_map(|closed| {
        let refused = closed.clone().into_iter().map(Some);
        std::iter::once(None)
            .chain(refused)
            .map(move |refused| (closed.clone(), refused))
    });
    for (closed, refused) in cells {
        let what = format!("closed: {closed:?}, refused: {refused:?}");
        let place = Place::new();
        let mut command = Command::new(native());
        if let Some(stream) = refused {
            command.env("REFUSED_STREAM", stream.to_string());
        }
        // SAFETY: `ptrace` may be called between fork and exec. This thread starts
        // the program, and so becomes its tracer.
        unsafe {
            command.pre_exec(|| match libc::ptrace(libc::PTRACE_TRACEME, 0, 0, 0) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
        let root = std::fs::canonicalize(place.path("work")).unwrap();
        let (ended, steps) = traced(place.start(&closed, command), &root);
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
