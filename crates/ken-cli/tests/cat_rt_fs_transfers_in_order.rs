//! RT-FS-TRANSFERS-IN-ORDER (spec 38 §1.3.1, §1.7.1, §1.18): a program reads and
//! writes an open file at its own position, so also a pipe and a terminal that it
//! opened by a name.
//!
//! Every row runs one Ken program as `ken run` and as a native artifact. It opens one
//! path and takes the steps that its arguments name, with a line for each.
//!
//! A pipe without its other end blocks, so the test never waits without a limit: each
//! line and each end of a run has [`LIMIT`], and a run that is dropped is killed. What
//! a program changes lies in the folder that the test made, which is also the root of
//! the program's files. The program with the root `/` only reads, and writes to a
//! terminal of the test's own.
#![cfg(target_os = "linux")]

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const KEN: &str = env!("CARGO_BIN_EXE_ken");
const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const STEPS: &str = include_str!("fixtures/rt_fs_transfers_in_order/steps.ken");

/// What one line or the end of a run may take. The slowest took under 5 s locally, the
/// check of the program included.
const LIMIT: Duration = Duration::from_secs(120);

/// How long a program that waits is watched. One that does not wait has answered by
/// then, so too short a time could only hide a fault, never invent one.
const WATCH: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Lane {
    Interpreted,
    Native,
}

const LANES: [Lane; 2] = [Lane::Interpreted, Lane::Native];

/// The program with one header, built for both lanes.
struct Program {
    _directory: tempfile::TempDir,
    source: PathBuf,
    artifact: PathBuf,
}

impl Program {
    /// `run` is how the program goes about it: `plain` or `claimed`.
    fn new(header: &str, run: &str) -> Self {
        // Inside the checkout, so the program resolves the catalog.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let steps = STEPS.replace("RUN", run);
        let source = directory.path().join("steps.ken");
        fs::write(&source, format!("program capabilities {header}\n\n{steps}")).unwrap();
        let profile = directory.path().join("profile.json");
        fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(KEN)
            .arg("native-build")
            .args([&source, &directory.path().join("native"), &profile])
            .output()
            .unwrap();
        assert!(
            built.status.success(),
            "{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        Self {
            _directory: directory,
            source,
            artifact,
        }
    }

    /// The program in one lane, to start in `start` with the words of `words`.
    fn command(&self, lane: Lane, start: &Path, words: &str) -> Command {
        let mut command = match lane {
            Lane::Interpreted => Command::new(KEN),
            Lane::Native => Command::new(&self.artifact),
        };
        if lane == Lane::Interpreted {
            command.arg("run").arg(&self.source).arg("--");
        }
        command
            .args(words.split(' '))
            .current_dir(start)
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null());
        command
    }

    /// What a run prints that needs nothing from the test, without its `start`.
    fn lines(&self, lane: Lane, start: &Path, words: &str) -> Vec<String> {
        Run::of(self.command(lane, start, words)).rest()
    }
}

/// A run that is going on.
struct Run {
    child: Child,
    lines: Receiver<String>,
}

impl Run {
    /// Started, and past its first line, so what follows is the first operation.
    fn of(mut command: Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in output.lines() {
                if send.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let run = Self { child, lines };
        assert_eq!(run.line(), "start");
        run
    }

    fn line(&self) -> String {
        self.lines
            .recv_timeout(LIMIT)
            .expect("a line of the program")
    }

    /// Panics if the program prints a line or ends while it is watched.
    fn waits(&mut self) {
        let said = self.lines.recv_timeout(WATCH);
        assert_eq!(
            said,
            Err(RecvTimeoutError::Timeout),
            "the program did not wait"
        );
        assert_eq!(self.child.try_wait().unwrap(), None);
    }

    fn end(&mut self) -> ExitStatus {
        let begun = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(begun.elapsed() < LIMIT, "the program did not end");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// The lines up to the end of a run that succeeds.
    fn rest(mut self) -> Vec<String> {
        let mut found = Vec::new();
        loop {
            match self.lines.recv_timeout(LIMIT) {
                Ok(line) => found.push(line),
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => panic!("the program did not end: {found:?}"),
            }
        }
        assert!(self.end().success(), "{found:?}");
        found
    }

    /// Ends a program that waits by `signal`, which it does not handle.
    fn ends_by(mut self, signal: i32) {
        self.waits();
        self.gets(signal);
        assert_eq!(self.end().signal(), Some(signal));
    }

    fn gets(&self, signal: i32) {
        // SAFETY: the child is not reaped yet, so the number is still its own.
        assert_eq!(unsafe { libc::kill(self.child.id() as i32, signal) }, 0);
    }

    /// The program waits, and a signal that it has claimed does not change that.
    fn waits_through_a_signal(&mut self) {
        self.waits();
        self.gets(libc::SIGTERM);
        self.waits();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A folder with a file `f` of ten octets and a named pipe `p`.
struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        fs::write(folder.at("f"), "0123456789").unwrap();
        let made = Command::new("mkfifo").arg(folder.at("p")).status().unwrap();
        assert!(made.success());
        folder
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn at(&self, name: &str) -> PathBuf {
        self.path().join(name)
    }

    /// The end of the pipe that reads. This open never waits.
    fn reader(&self) -> File {
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(self.at("p"))
            .unwrap()
    }

    /// The end that writes, as soon as the pipe has a reader, or `None` after
    /// [`LIMIT`]. A program that only waits in its open is a reader already.
    fn writer(&self) -> File {
        let begun = Instant::now();
        loop {
            let opened = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(self.at("p"));
            match opened {
                Ok(writer) => return writer,
                Err(error) => {
                    assert_eq!(error.raw_os_error(), Some(libc::ENXIO));
                    assert!(begun.elapsed() < LIMIT, "nothing opened the pipe to read");
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }
}

/// Fills the pipe behind `writer`, which must not wait. The answer is what it holds then.
fn fill(mut writer: &File) -> Vec<u8> {
    let mut filled = Vec::new();
    loop {
        match writer.write(&[b'.'; 4096]) {
            Ok(count) => filled.extend(vec![b'.'; count]),
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::WouldBlock);
                return filled;
            }
        }
    }
}

/// Everything that is in the pipe behind `reader` now.
fn drained(mut reader: &File) -> Vec<u8> {
    let mut found = Vec::new();
    match reader.read_to_end(&mut found) {
        Ok(_) => {}
        Err(error) => assert_eq!(error.kind(), ErrorKind::WouldBlock),
    }
    found
}

/// Lets a program go on that reads standard input for its step `console`.
fn go_on(input: &mut ChildStdin) {
    input.write_all(b"go!").unwrap();
}

/// Promise class: durable invariant (spec 38 §1.7.1, §1.18).
///
/// MEASURED: in both lanes, transfers in order and at an offset on one regular file, a
/// second opening in between, each window that `readNext` refuses or answers without
/// the host, each wrong right, and held standard input read by both of its operations.
/// CLAIMED: an opening has one position, which only transfers in order move, and only by
/// what they transferred; a held stream shares the position of the stream. THE GAP: a
/// second process that shares the stream is the test itself.
#[test]
fn a_regular_file_has_one_position_for_each_opening() {
    let program = Program::new("FS FullAccess", "plain");
    for lane in LANES {
        let folder = Folder::new();
        let lines = |words: &str| program.lines(lane, folder.path(), words).join(" ");
        assert_eq!(
            lines("read f next3 at next3 again at next next at"),
            "open 012 012 345 012 closed 012 6789 end 012 closed",
            "{lane:?}"
        );
        assert_eq!(
            lines("read f next3 beyond nothing tail next"),
            "open 012 InvalidBounds end 34 56789 closed",
            "{lane:?}"
        );
        for (mode, step) in [("read", "write"), ("over", "next"), ("describe", "next")] {
            assert_eq!(
                lines(&format!("{mode} f {step}")),
                "open RightNotHeld closed",
                "{lane:?}: {mode} {step}"
            );
        }
        assert_eq!(fs::read(folder.at("f")).unwrap(), b"0123456789", "{lane:?}");

        // The third write in order goes to offset 2, whatever came in between.
        assert_eq!(
            lines("over f write write write-at cut write"),
            "open wrote wrote wrote done wrote closed",
            "{lane:?}"
        );
        assert_eq!(fs::read(folder.at("f")).unwrap(), b"x\0x", "{lane:?}");

        fs::write(folder.at("f"), "0123456789").unwrap();
        let mut shared = File::open(folder.at("f")).unwrap();
        let mut command = program.command(lane, folder.path(), "held - next3 console at next3");
        command.stdin(shared.try_clone().unwrap());
        assert_eq!(
            Run::of(command).rest().join(" "),
            "open 012 345 012 678 closed",
            "{lane:?}"
        );
        let mut left = String::new();
        shared.read_to_string(&mut left).unwrap();
        assert_eq!(left, "9", "{lane:?}: what the program did not read");
    }
}

/// Promise class: normative compatibility vector for the Linux host (spec 38 §1.3.1,
/// §1.7.1).
///
/// MEASURED: in both lanes, on a named pipe: a read past the buffer to its end, refused
/// transfers at an offset in between, a write, one to a full pipe and one after the
/// reader has gone; each open and each transfer that waits, with what lets it go on and
/// with a signal; and each open that does not wait. CLAIMED: a pipe opened by its name
/// is read and written in order, and a program waits exactly where the text says so.
/// THE GAP: that a program waits is seen for 0.4 s.
#[test]
fn a_named_pipe_is_read_and_written_in_order() {
    let program = Program::new("FS FullAccess", "plain");
    for lane in LANES {
        let folder = Folder::new();
        let start = |words: &str| Run::of(program.command(lane, folder.path(), words));

        // A read waits in its open for a writer, and then for octets.
        let mut run = start("read p at next at next next");
        run.waits();
        let mut writer = folder.writer();
        assert_eq!(
            [run.line(), run.line()],
            ["open", "Illegal seek"],
            "{lane:?}"
        );
        run.waits();
        writer.write_all(b"0123456789012").unwrap();
        assert_eq!(
            [run.line(), run.line()],
            ["01234567", "Illegal seek"],
            "{lane:?}"
        );
        assert_eq!(run.line(), "89012", "{lane:?}");
        run.waits();
        drop(writer);
        assert_eq!(run.rest(), ["end", "closed"], "{lane:?}");

        // So does `readFile`, and it reads until the writer has gone.
        let mut run = start("whole p");
        run.waits();
        let mut writer = folder.writer();
        writer.write_all(b"whole").unwrap();
        run.waits();
        drop(writer);
        assert_eq!(run.rest(), ["whole"], "{lane:?}");

        // An open that may create waits for a reader.
        let mut run = start("make p write-at write");
        run.waits();
        let reader = folder.reader();
        assert_eq!(
            run.rest(),
            ["open", "Illegal seek", "wrote", "closed"],
            "{lane:?}"
        );
        assert_eq!(drained(&reader), b"x", "{lane:?}");

        // One of an existing file does not, but its write to a full pipe does.
        let mut written = fill(&folder.writer());
        let mut run = start("over p write");
        assert_eq!(run.line(), "open", "{lane:?}");
        run.waits();
        // The write can go through as soon as there is room, so before all is drained.
        let mut found = drained(&reader);
        assert_eq!(run.rest(), ["wrote", "closed"], "{lane:?}");
        found.extend(drained(&reader));
        written.push(b'x');
        assert!(found == written, "{lane:?}: {} octets", found.len());

        let mut command = program.command(lane, folder.path(), "over p console write");
        command.stdin(Stdio::piped());
        let mut run = Run::of(command);
        assert_eq!(run.line(), "open", "{lane:?}");
        drop(reader);
        go_on(run.child.stdin.as_mut().unwrap());
        assert_eq!(run.rest(), ["go!", "Broken pipe", "closed"], "{lane:?}");

        // Nothing holds the pipe now.
        for (words, answer) in [
            ("over p", "No such device or address"),
            ("new p", "File exists"),
            ("describe p", "open closed"),
            ("replace p", "Invalid argument"),
            ("append p", "Illegal seek"),
        ] {
            assert_eq!(start(words).rest().join(" "), answer, "{lane:?}: {words}");
        }

        start("read p").ends_by(libc::SIGINT);
        start("whole p").ends_by(libc::SIGTERM);
        start("make p").ends_by(libc::SIGTERM);
        let reader = folder.reader();
        let writer = folder.writer();
        let run = start("read p next");
        assert_eq!(run.line(), "open", "{lane:?}");
        run.ends_by(libc::SIGTERM);
        fill(&writer);
        let run = start("over p write");
        assert_eq!(run.line(), "open", "{lane:?}");
        run.ends_by(libc::SIGINT);
        drop(reader);
    }
}

/// Promise class: normative compatibility vector for the Linux host (spec 38 §1.3.1).
///
/// MEASURED: in both lanes, a program that has claimed SIGTERM and waits in a write to a
/// full pipe, in each open that waits, in `readFile` and in a read: it waits on when the
/// signal comes, does what it was asked as soon as it can, and then takes the signal.
/// CLAIMED: a claimed signal ends none of these waits and is not lost. THE GAP: that a
/// program waits is seen for 0.4 s.
#[test]
fn a_claimed_signal_ends_no_wait() {
    let program = Program::new("FS FullAccess", "claimed");
    for lane in LANES {
        let folder = Folder::new();
        let start = |words: &str| Run::of(program.command(lane, folder.path(), words));
        let reader = folder.reader();
        let writer = folder.writer();
        let mut written = fill(&writer);
        let mut run = start("over p write");
        assert_eq!(run.line(), "open", "{lane:?}");
        run.waits_through_a_signal();
        // The write can go through as soon as there is room, so before all is drained.
        let mut found = drained(&reader);
        assert_eq!(run.rest(), ["wrote", "closed", "signal"], "{lane:?}");
        found.extend(drained(&reader));
        written.push(b'x');
        assert!(found == written, "{lane:?}: {} octets", found.len());
        drop((reader, writer));
        let mut run = start("read p next");
        run.waits_through_a_signal();
        let mut writer = folder.writer();
        assert_eq!(run.line(), "open", "{lane:?}");
        run.waits_through_a_signal();
        writer.write_all(b"late").unwrap();
        assert_eq!(run.rest(), ["late", "closed", "signal"], "{lane:?}");
        drop(writer);
        let mut run = start("whole p");
        run.waits_through_a_signal();
        let mut writer = folder.writer();
        writer.write_all(b"late").unwrap();
        drop(writer);
        assert_eq!(run.rest(), ["late", "signal"], "{lane:?}");
        let mut run = start("make p");
        run.waits_through_a_signal();
        let reader = folder.reader();
        assert_eq!(run.rest(), ["open", "closed", "signal"], "{lane:?}");
        drop(reader);
    }
}

/// The two ends of a new terminal, and the name of the one that a program opens.
fn terminal() -> (File, File, String) {
    let mut ends = [0; 2];
    let none = std::ptr::null_mut();
    // SAFETY: `ends` has room for the two descriptors, and the call may be told nothing
    // else. Each descriptor then has one owner.
    let [controller, device] = unsafe {
        let made = libc::openpty(&mut ends[0], &mut ends[1], none, none.cast(), none.cast());
        assert_eq!(made, 0, "openpty: {}", std::io::Error::last_os_error());
        ends.map(|end| {
            assert_ne!(libc::fcntl(end, libc::F_SETFD, libc::FD_CLOEXEC), -1);
            File::from(OwnedFd::from_raw_fd(end))
        })
    };
    let name = fs::read_link(format!("/proc/self/fd/{}", device.as_raw_fd())).unwrap();
    let name = name.to_str().unwrap().to_owned();
    assert!(name.starts_with("/dev/pts/"), "{name}");
    (controller, device, name)
}

/// Promise class: normative compatibility vector for the Linux host (spec 38 §1.3.1,
/// §1.7.1, §1.12.1).
///
/// MEASURED: in both lanes, a pipe read by the names `/dev/stdin` and `/dev/fd/N`, by
/// `readNext` and by `readFile`; and a terminal read, found at its end, read again and
/// written by its own name. Natively, the controlling terminal of a session leader that
/// has opened one. CLAIMED: what a link on proc or a device name leads to is transferred
/// in order, and an open never gives a program a controlling terminal. THE GAP: `ken
/// run` is not the leader of its session, so it cannot show the last point.
#[test]
fn links_on_proc_and_terminals_are_read_and_written_in_order() {
    let program = Program::new(r#"FS FullAccess "/" FollowWithinScope"#, "plain");
    let folder = Folder::new();
    let long = "0123456789".repeat(20_000);
    for lane in LANES {
        // More than a pipe holds, through a second opening of the pipe.
        for by_number in [false, true] {
            for (words, whole) in [("read NAME at next next3", false), ("whole NAME", true)] {
                let (given, mut writer) = std::io::pipe().unwrap();
                let number = given.as_raw_fd();
                let name = if by_number {
                    format!("/dev/fd/{number}")
                } else {
                    "/dev/stdin".into()
                };
                let mut command =
                    program.command(lane, folder.path(), &words.replace("NAME", &name));
                if by_number {
                    // SAFETY: `fcntl` may be called between fork and exec, and the
                    // descriptor is open there, because `given` outlives the start.
                    unsafe {
                        command.pre_exec(move || match libc::fcntl(number, libc::F_SETFD, 0) {
                            -1 => Err(std::io::Error::last_os_error()),
                            _ => Ok(()),
                        });
                    }
                } else {
                    command.stdin(given.try_clone().unwrap());
                }
                let text = if whole {
                    long.clone()
                } else {
                    long[..11].to_owned()
                };
                let expected = if whole {
                    text.clone()
                } else {
                    "open Illegal seek 01234567 890 closed".into()
                };
                let writing = std::thread::spawn(move || writer.write_all(text.as_bytes()));
                let found = Run::of(command).rest().join(" ");
                assert!(
                    found == expected,
                    "{lane:?}, {name}: {} octets",
                    found.len()
                );
                drop(given);
                writing.join().unwrap().unwrap();
            }
        }

        let (mut controller, _device, name) = terminal();
        let words = format!("read {name} at next next next3");
        let mut run = Run::of(program.command(lane, folder.path(), &words));
        assert_eq!(
            [run.line(), run.line()],
            ["open", "Illegal seek"],
            "{lane:?}"
        );
        run.waits();
        controller.write_all(b"line\n").unwrap();
        // The line has its own end of line, and the program adds one.
        assert_eq!([run.line(), run.line()], ["line", ""], "{lane:?}");
        controller.write_all(b"\x04").unwrap();
        assert_eq!(run.line(), "end", "{lane:?}");
        controller.write_all(b"more\n").unwrap();
        assert_eq!(run.rest(), ["mor", "closed"], "{lane:?}");

        let (mut controller, _device, name) = terminal();
        let words = format!("over {name} write-at write");
        assert_eq!(
            program.lines(lane, folder.path(), &words),
            ["open", "Illegal seek", "wrote", "closed"],
            "{lane:?}"
        );
        let mut shown = [0; 1];
        controller.read_exact(&mut shown).unwrap();
        assert_eq!(&shown, b"x", "{lane:?}");
    }

    let (_controller, _device, name) = terminal();
    let mut command = program.command(Lane::Native, folder.path(), &format!("read {name} console"));
    command.stdin(Stdio::piped());
    // SAFETY: `setsid` may be called between fork and exec.
    unsafe {
        command.pre_exec(|| match libc::setsid() {
            -1 => Err(std::io::Error::last_os_error()),
            _ => Ok(()),
        });
    }
    let mut run = Run::of(command);
    assert_eq!(run.line(), "open");
    let process = run.child.id();
    let stat = fs::read_to_string(format!("/proc/{process}/stat")).unwrap();
    // After the name in brackets: state, parent, group, session, controlling terminal.
    let fields: Vec<_> = stat[stat.rfind(')').unwrap() + 2..].split(' ').collect();
    assert_eq!(
        fields[3],
        process.to_string(),
        "the program leads its session"
    );
    assert_eq!(fields[4], "0", "the program has a controlling terminal");
    go_on(run.child.stdin.as_mut().unwrap());
    assert_eq!(run.rest(), ["go!", "closed"]);
}
