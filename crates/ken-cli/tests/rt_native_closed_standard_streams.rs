//! RT-NATIVE-CLOSED-STANDARD-STREAMS: a program that starts with a closed standard
//! stream finds `/dev/null` there, natively as in `ken run`. Without that, the
//! next file it opens takes the free number, and console output goes into it.
//!
//! The program opens the file `kept` for writing, never writes to it, writes one
//! line to each output stream, and ends with 10 if standard input was at its end
//! or 11 if it had octets. With an argument it holds `kept` and sleeps instead.
#![cfg(target_os = "linux")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const KEPT: &str = "octets that the program never writes over\n";
const OUTPUT: &str = "text for output\n";
const ERRORS: &str = "text for errors\n";

/// The deadlines in seconds. `timeout` ends a run that waits for ever.
const BUILD_DEADLINE: &str = "600s";
const RUN_DEADLINE: &str = "120s";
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

    /// `command`, started by a shell that first closes the streams `closed`. The
    /// shell becomes the command, which keeps its process number.
    fn start(&self, closed: &[u8], command: &[&str], alter: impl Fn(&mut Command)) -> Child {
        let closes: String = closed
            .iter()
            .map(|stream| format!(" {stream}>&-"))
            .collect();
        let mut shell = Command::new("sh");
        shell
            .args(["-c", &format!("exec \"$@\"{closes}"), "sh"])
            .args(command)
            .current_dir(self.path("work"))
            .env_remove("RUST_MIN_STACK")
            .stdin(File::open(self.path("0")).unwrap())
            .stdout(File::create(self.path("1")).unwrap())
            .stderr(File::create(self.path("2")).unwrap());
        alter(&mut shell);
        shell.spawn().unwrap()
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
/// lanes, the octets of `kept`, what reached each stream that was open, and the
/// exit code, which says what the read found. CLAIMED: console output never goes
/// into a file that the program opened, and an open stream stays what it was. THE
/// GAP: one program with one file; the next test looks at the numbers themselves.
#[test]
fn a_closed_stream_takes_no_file_of_the_program() {
    let (source, native) = (fixture(), native());
    let interpreted = [KEN, "run", source.to_str().unwrap()];
    for (lane, program) in [
        ("run", &interpreted[..]),
        ("native", &[native.to_str().unwrap()]),
    ] {
        for closed in ways() {
            let place = Place::new();
            let command = [&["timeout", "--kill-after=5s", RUN_DEADLINE], program].concat();
            let ended = place.start(&closed, &command, |_| {}).wait().unwrap();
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

/// Ends the program, whatever the test finds.
struct Held(Child);

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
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
/// Promise class: durable invariant. MEASURED: for each of the eight ways, what the
/// descriptors of the native program stand for while it holds `kept`. CLAIMED: a
/// closed stream is `/dev/null`, an open one is not replaced, and beside them the
/// program holds only its root folder and `kept`. THE GAP: it is seen once, after
/// the start; a descriptor that was opened and closed again before does not show.
#[test]
fn the_start_opens_the_closed_streams_and_nothing_else() {
    let null = Path::new("/dev/null");
    for closed in ways() {
        let place = Place::new();
        let child = place.start(&closed, &[native().to_str().unwrap(), "hold"], |_| {});
        let mut held = Held(child);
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
/// first effect. A library that stands before the C library refuses that name once
/// it would get the number of the stream.
///
/// Promise class: durable invariant. MEASURED: for each of the eight ways and each
/// stream closed in it, the exit code, the message where standard error was open,
/// and that nothing else was written. With no stream closed the program runs as
/// usual under the same library. CLAIMED: no program runs with a closed stream that
/// could not be opened, whether or not an earlier one could. THE GAP: one cause of
/// failure, a refused open.
#[test]
fn a_stream_that_cannot_be_opened_stops_the_start() {
    let place = Place::new();
    let (source, library) = (place.path("refuse.c"), place.path("librefuse.so"));
    std::fs::write(
        &source,
        r#"#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
/* The caller passes a mode only with a flag that can make a file. */
static int has_mode(int flags) {
  return (flags & O_CREAT) || (flags & O_TMPFILE) == O_TMPFILE;
}
static int refuse(int opened) {
  if (opened != atoi(getenv("REFUSED_STREAM"))) return opened;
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
"#,
    )
    .unwrap();
    let compiled = Command::new("cc")
        .args(["-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .status()
        .expect("compile the refusing library");
    assert!(compiled.success(), "the refusing library did not compile");
    let refused = "ken native: standard streams unavailable: Permission denied (os error 13)\n";
    let cells = ways().flat_map(|closed| match closed[..] {
        [] => vec![(closed, 0)],
        _ => closed
            .iter()
            .map(|stream| (closed.clone(), *stream))
            .collect(),
    });
    for (closed, stream) in cells {
        let place = Place::new();
        let (text, errors, code) = match closed[..] {
            [] => (OUTPUT, ERRORS, 11),
            _ => ("", unless(closed.contains(&2), refused), 1),
        };
        let command = [
            "timeout",
            "--kill-after=5s",
            RUN_DEADLINE,
            native().to_str().unwrap(),
        ];
        let ended = place
            .start(&closed, &command, |shell| {
                shell.env("LD_PRELOAD", &library);
                shell.env("REFUSED_STREAM", stream.to_string());
            })
            .wait()
            .unwrap();
        assert_eq!(
            (
                place.text("1").as_str(),
                place.text("2").as_str(),
                ended.code()
            ),
            (text, errors, Some(code)),
            "closed: {closed:?}, refused: {stream}"
        );
        assert_eq!(
            place.text("work/kept"),
            KEPT,
            "closed: {closed:?}, refused: {stream}"
        );
    }
}
