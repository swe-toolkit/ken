//! RT-CONSOLE-WRITE-LOST-UNFINISHED-LINE: a write to standard output that says
//! `Ok` has been taken by the system, also when its text ends in no newline.
//!
//! `spec/30-surface/36-effects.md` section 2.1 states the rule, and the cases of
//! `conformance/surface/ffi-io/seed-console-write.md` are the first four tests.
//! One Ken program performs them, as `ken run` and as a native artifact. The
//! last test runs the tools that lost an unfinished line.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

// An interpreted run took a few seconds here, checking included. The limit
// leaves room for a shared CI runner; it only ends a run that waits for ever.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Writes each argument to standard output, or flushes it for an empty one.
/// After each it says on standard error what the host answered, and waits for
/// an octet of standard input or its end.
const PROGRAM: &str = r#"program capabilities FS AFull

import Capability.Console.Text (flush, read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

fn answer_text (answer : Result IOError Unit) : Bytes =
  match answer {
    Ok _ ↦ bytes_encode "ok\n";
    Err _ ↦ bytes_encode "error\n"
  }

proc act (text : Bytes) : HostIO AFull (Result IOError Unit) visits [Console] =
  match eq_int (bytes_length text) (0 : Int) {
    True ↦ host_console AFull (Result IOError Unit) (flush ConsoleStream.Stdout);
    False ↦ host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)
  }

proc writes (arguments : List Bytes) : HostIO AFull ExitCode visits [Console] =
  match arguments {
    Nil ↦ host_pure AFull ExitCode ExitCode.Success;
    Cons text rest ↦
      host_bind AFull (Result IOError Unit) ExitCode
        (act text)
        (λanswer.
          host_bind AFull (Result IOError Unit) ExitCode
            (host_console AFull (Result IOError Unit)
              (write ConsoleStream.Stderr (answer_text answer)))
            (λ_.
              host_bind AFull (Result IOError ReadResult) ExitCode
                (host_console AFull (Result IOError ReadResult)
                  (read ConsoleStream.Stdin (1 : Int)))
                (λ_. writes rest)))
  }

proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
  : HostIO AFull ExitCode visits [Console] =
  match input { MkProcessInput arguments _ _ ↦ writes arguments }
"#;

/// The program, checked and built once.
fn lanes() -> [(&'static str, Command); 2] {
    static BUILT: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();
    let (source, artifact) = BUILT.get_or_init(|| {
        // Inside the checkout, so the program resolves the catalog.
        let build = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR"))
            .unwrap()
            .keep();
        let source = build.join("writes.ken");
        std::fs::write(&source, PROGRAM).unwrap();
        let profile = build.join("profile.json");
        std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
        let built = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .args([&source, &build.join("native"), &profile])
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let artifact = String::from_utf8(built.stdout).unwrap();
        (source, PathBuf::from(artifact.trim()))
    });
    let mut interpreted = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreted.arg("run").arg(source).arg("--");
    [
        ("interpreted", interpreted),
        ("native", Command::new(artifact)),
    ]
}

/// What both lanes say about one write of `x` to the standard output that
/// `prepare` sets.
fn one_write(prepare: impl Fn(&mut Command)) -> [(&'static str, Option<i32>, String); 2] {
    lanes().map(|(lane, mut command)| {
        command.arg("x").stdin(Stdio::null());
        prepare(&mut command);
        let output = command.stderr(Stdio::piped()).spawn().unwrap();
        let output = output.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        (lane, output.status.code(), said)
    })
}

/// Promise class: durable invariant.
///
/// MEASURED: in both lanes, the answer to a write of `x` into `/dev/full`.
/// CLAIMED: the write itself reports a line that cannot be delivered, although
/// no newline ends it. THE GAP: one kind of error, and one octet.
#[test]
fn an_unfinished_line_that_is_lost_answers_an_error() {
    assert_eq!(
        one_write(|command| {
            command.stdout(File::options().write(true).open("/dev/full").unwrap());
        }),
        ["interpreted", "native"].map(|lane| (lane, Some(0), "error\n".to_owned()))
    );
}

/// Promise class: durable invariant (the exception in section 2.1).
///
/// MEASURED: in both lanes, the answer when descriptor 1 is open for reading
/// only, and when it is closed. CLAIMED: such a write answers `Ok`. THE GAP:
/// `ken run` opens `/dev/null` in place of a closed descriptor when it starts,
/// so only the native lane writes to a closed one.
#[test]
fn a_standard_output_that_is_closed_or_not_open_for_writing_answers_ok() {
    let ok = ["interpreted", "native"].map(|lane| (lane, Some(0), "ok\n".to_owned()));
    let read_only = one_write(|command| {
        command.stdout(File::open("/dev/null").unwrap());
    });
    assert_eq!(read_only, ok, "open for reading only");
    let closed = one_write(|command| {
        // SAFETY: `close` may be called between fork and exec.
        unsafe {
            command.pre_exec(|| match libc::close(1) {
                0 => Ok(()),
                _ => Err(std::io::Error::last_os_error()),
            });
        }
    });
    assert_eq!(closed, ok, "closed");
}

/// A pipe whose two ends do not wait, filled to its last octet.
struct FullPipe {
    reader: File,
    writer: File,
    held: usize,
}

const PAGE: usize = 4096;

impl FullPipe {
    fn new() -> Self {
        let (reader, writer) = std::io::pipe().unwrap();
        let reader = File::from(OwnedFd::from(reader));
        let mut writer = File::from(OwnedFd::from(writer));
        for end in [&reader, &writer] {
            // SAFETY: the descriptor is open, and F_SETFL takes an int.
            let set = unsafe { libc::fcntl(end.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK) };
            assert_eq!(set, 0);
        }
        let mut held = 0;
        loop {
            match writer.write(&[b'.'; PAGE]) {
                Ok(PAGE) => held += PAGE,
                Ok(count) => panic!("a page was split at {count}"),
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) => panic!("{error}"),
            }
        }
        FullPipe {
            reader,
            writer,
            held,
        }
    }

    /// Everything the pipe holds now.
    fn drain(&mut self) -> Vec<u8> {
        let mut found = Vec::new();
        let mut piece = [0; PAGE];
        loop {
            match self.reader.read(&mut piece) {
                Ok(0) => return found,
                Ok(count) => found.extend(&piece[..count]),
                Err(error) if error.kind() == ErrorKind::WouldBlock => return found,
                Err(error) => panic!("{error}"),
            }
        }
    }
}

fn lines_of(child: &mut Child) -> Receiver<String> {
    let (send, lines) = mpsc::channel();
    let stderr = BufReader::new(child.stderr.take().unwrap());
    std::thread::spawn(move || {
        for line in stderr.lines() {
            if send.send(line.unwrap()).is_err() {
                return;
            }
        }
    });
    lines
}

/// What the program put into the pipe and what the host answered, for a write
/// before the pipe is emptied, and for a flush and a write after it.
#[derive(Debug, PartialEq)]
struct Recovered {
    lane: &'static str,
    answer: String,
    delivered: String,
    later_answers: [String; 2],
    later_delivered: String,
}

/// Writes `first` into a full pipe with `room` octets free, empties the pipe,
/// and lets the program flush and then write `y` and a newline.
fn write_then_recover(first: &str, room: usize) -> Vec<Recovered> {
    let mut found = Vec::new();
    for (lane, mut command) in lanes() {
        let mut pipe = FullPipe::new();
        pipe.reader.read_exact(&mut vec![0; room]).unwrap();
        let mut child = command
            .args([first, "", "y\n"])
            .stdin(Stdio::piped())
            .stdout(pipe.writer.try_clone().unwrap())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let lines = lines_of(&mut child);
        let mut answer = || {
            lines.recv_timeout(LIMIT).unwrap_or_else(|error| {
                let _ = child.kill();
                panic!("{lane}: no answer: {error}")
            })
        };
        let first_answer = answer();
        let mut before = pipe.drain();
        let delivered = before.split_off(pipe.held - room);
        assert!(before.iter().all(|octet| *octet == b'.'), "{lane}");
        // One octet for each wait: after the first write and after the flush.
        stdin.write_all(b"..").unwrap();
        let later_answers = [answer(), answer()];
        drop(stdin);
        assert!(child.wait().unwrap().success(), "{lane}");
        found.push(Recovered {
            lane,
            answer: first_answer,
            delivered: String::from_utf8(delivered).unwrap(),
            later_answers,
            later_delivered: String::from_utf8(pipe.drain()).unwrap(),
        });
    }
    found
}

/// The first write fails after `delivered`, and nothing else of it follows.
fn lost_after(delivered: &str) -> Vec<Recovered> {
    ["interpreted", "native"]
        .map(|lane| Recovered {
            lane,
            answer: "error".to_owned(),
            delivered: delivered.to_owned(),
            later_answers: ["ok".to_owned(), "ok".to_owned()],
            later_delivered: "y\n".to_owned(),
        })
        .into()
}

/// Promise class: durable invariant.
///
/// MEASURED: in both lanes, a write of `x` into a full pipe that does not
/// wait, and what the reader gets once the pipe is empty and a flush and a
/// write of `y` and a newline follow. CLAIMED: neither a later flush nor a
/// later write delivers text that was reported as lost. THE GAP: the pipe is
/// emptied once, so no row has two lost writes.
#[test]
fn lost_text_does_not_arrive_with_a_later_operation() {
    assert_eq!(write_then_recover("x", 0), lost_after(""));
}

/// Promise class: durable invariant.
///
/// MEASURED: as above, with one page of `x` and 4,904 octets of `z`, and room
/// for one page. CLAIMED: a write of which the system takes only a first part
/// goes on with the rest, answers an error if that is refused, and drops it.
/// THE GAP: the page is what Linux takes here and no promise; no row interrupts
/// a write with a signal, and none has the system take nothing without an
/// error.
#[test]
fn a_write_that_is_taken_in_part_answers_an_error() {
    let page = "x".repeat(PAGE);
    let first = format!("{page}{}", "z".repeat(9000 - PAGE));
    assert_eq!(write_then_recover(&first, PAGE), lost_after(&page));
}

/// A tool's source, options that end its output in a newline, and options that do not.
type Tool = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const TOOLS: [Tool; 10] = [
    ("examples/cat/cat.ken.md", &["line"], &["piece"]),
    ("examples/head/head.ken", &["line"], &["piece"]),
    ("examples/tail/tail.ken", &["line"], &["piece"]),
    ("examples/tac/tac.ken", &["line"], &["piece"]),
    ("examples/expand/expand.ken.md", &["line"], &["piece"]),
    ("examples/unexpand/unexpand.ken.md", &["line"], &["piece"]),
    ("examples/basename/basename.ken", &["x"], &["-z", "x"]),
    ("examples/dirname/dirname.ken", &["x"], &["-z", "x"]),
    ("examples/base64/base64.ken.md", &["line"], &["-w0", "line"]),
    ("examples/base32/base32.ken.md", &["line"], &["-w0", "line"]),
];

fn into_full(tool: &str, arguments: &[&str], directory: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(tool),
        )
        .arg("--")
        .args(arguments)
        .current_dir(directory)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::options().write(true).open("/dev/full").unwrap())
        .output()
        .unwrap()
}

/// Promise class: durable invariant.
///
/// MEASURED: under `ken run`, each tool's exit code and standard error for an
/// output that ends in no newline, beside those for one that does, both into
/// `/dev/full`. CLAIMED: a tool ends the same way whichever it loses, and never
/// with exit 0. THE GAP: the messages themselves are pinned by each tool's own
/// rows; other tools that can end their output without a newline have no row.
#[test]
fn a_tool_that_loses_an_unfinished_line_fails_as_with_a_finished_one() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("line"), "x\n").unwrap();
    std::fs::write(directory.path().join("piece"), "x").unwrap();
    let left = Mutex::new(TOOLS.to_vec());
    let wrong = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| loop {
                let Some((tool, line, piece)) = left.lock().unwrap().pop() else {
                    return;
                };
                let [line, piece] = [line, piece].map(|arguments| {
                    let output = into_full(tool, arguments, directory.path());
                    let said = String::from_utf8_lossy(&output.stderr).into_owned();
                    (output.status.code(), said)
                });
                if piece != line || !piece.0.is_some_and(|code| code != 0) {
                    let row = format!("{tool}: {piece:?} beside {line:?}");
                    wrong.lock().unwrap().push(row);
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
