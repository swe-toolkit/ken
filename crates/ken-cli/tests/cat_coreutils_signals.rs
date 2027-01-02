//! APP-COREUTILS-A-SIGNAL-REACHES-THE-COMMAND: what `examples/nice`, `examples/env` and
//! `examples/timeout` do if a signal comes while their command runs, through `ken run`. What they
//! do after a stop is asked of the native programs too.
//!
//! The answers are those of GNU coreutils 9.7 with `LC_ALL=C` for the same command, but for the
//! tests named `*_as_stated`, which pin the tools' own answers and say what GNU does. A tool ends
//! with 128 and the number of a signal, where GNU's ends by the signal; a shell shows the same.
//!
//! No test runs a tool of the machine. The command is a script of `/bin/sh`, which notes what it
//! sees and goes on for as long as a file is there. So it ends with its folder, even if the tool
//! has left it alone. Every signal goes to the tool that the test has started, by its number, or
//! to the process group that this tool leads. In one test the tool sends them to itself.
#![cfg(target_os = "linux")]

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use tempfile::TempDir;

/// For each step of a run. The first one has the check of the tool in it, which took 3 s here.
const PATIENCE: Duration = Duration::from_secs(150);

const START: &str = include_str!("fixtures/coreutils_signals/start.c");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":16777216,"native_int_limbs":65536}}"#;

const HUP: (&str, i32) = ("HUP", libc::SIGHUP);
const INT: (&str, i32) = ("INT", libc::SIGINT);
const USR1: (&str, i32) = ("USR1", libc::SIGUSR1);
const USR2: (&str, i32) = ("USR2", libc::SIGUSR2);
const TERM: (&str, i32) = ("TERM", libc::SIGTERM);

const ALL: [(&str, i32); 5] = [HUP, INT, USR1, USR2, TERM];

/// What the command does with a signal.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    /// Notes it, and ends with 7.
    Ends,
    /// Notes it, and goes on.
    GoesOn,
    /// It has left all signals as they were.
    Nothing,
    /// As `Nothing`, and it has stopped itself. It notes when it goes on.
    Stops,
    /// As `GoesOn`, and it notes CONT as well.
    SeesCont,
}

/// A tool with its command. The command ends with 3 once it may.
struct Run {
    tool: Child,
    dir: TempDir,
}

impl Run {
    /// Starts the tool, with `ignored` as `nohup` does with HUP, and waits until the command runs.
    fn new(tool: &[&str], then: Then, ignored: Option<i32>) -> Run {
        Run::running(|| Run::start(tool, then, ignored, None))
    }

    /// Starts a run, and waits until its command runs. On a loaded machine a short limit can pass
    /// before the command is ready, or before this test has looked. That says nothing about the
    /// tool, so the run is then started again.
    fn running(start: impl Fn() -> Run) -> Run {
        for _ in 0..10 {
            let mut run = start();
            let started = Instant::now();
            loop {
                if run.tool.try_wait().unwrap().is_some() {
                    break;
                }
                if run.log().first().is_some_and(|first| first == "up") {
                    return run;
                }
                assert!(started.elapsed() < PATIENCE, "the command does not start");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        panic!("in ten runs the tool ended before its command was ready");
    }

    /// Starts the tool, with the library of `start.c` if that has something to do.
    fn start(
        tool: &[&str],
        then: Then,
        ignored: Option<i32>,
        library_does: Option<(&str, &str)>,
    ) -> Run {
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        ken.arg("run").arg(page(tool[0])).arg("--").args(&tool[1..]);
        Run::of(ken, then, ignored, library_does)
    }

    /// As `start`, for a tool that is there already.
    fn of(
        mut ken: Command,
        then: Then,
        ignored: Option<i32>,
        library_does: Option<(&str, &str)>,
    ) -> Run {
        let end = if then == Then::Ends { "; exit 7" } else { "" };
        let mut script = "echo $$ >pid\n".to_owned();
        let cont = [("CONT", libc::SIGCONT)];
        let caught = match then {
            Then::Ends | Then::GoesOn => &ALL[..],
            Then::Nothing | Then::Stops => &[],
            Then::SeesCont => &[TERM, cont[0]],
        };
        for (name, _) in caught {
            script += &format!("trap 'echo {name} >>log{end}' {name}\n");
        }
        script += "echo up >>log\n";
        if then == Then::Stops {
            script += "kill -STOP $$\necho on >>log\n";
        }
        script += "while [ -e stay ]; do :; done\necho end >>log\nexit 3\n";

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("stay"), "").unwrap();
        ken.args(["/bin/sh", "-c", &script]).current_dir(dir.path());
        ken.stdin(Stdio::null()).process_group(0);
        if let Some((what, file)) = library_does {
            ken.env("LD_PRELOAD", library(dir.path())).env(what, file);
        }
        // SAFETY: signal and setrlimit may be called between fork and exec.
        unsafe {
            ken.pre_exec(move || {
                for (_, signal) in ALL {
                    let ignore = ignored == Some(signal);
                    libc::signal(signal, if ignore { libc::SIG_IGN } else { libc::SIG_DFL });
                }
                let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                libc::setrlimit(libc::RLIMIT_CORE, &none);
                Ok(())
            });
        }
        Run { tool: ken.spawn().unwrap(), dir }
    }

    /// What the command has noted.
    fn log(&self) -> Vec<String> {
        let log = std::fs::read_to_string(self.dir.path().join("log")).unwrap_or_default();
        // The last line may still be on its way.
        let whole = log.rfind('\n').map_or("", |end| &log[..end]);
        whole.lines().map(str::to_owned).collect()
    }

    fn until(&self, what: &str, seen: impl Fn(&[String]) -> bool) {
        let started = Instant::now();
        loop {
            let log = self.log();
            if seen(&log) {
                return;
            }
            let last = &log[log.len().saturating_sub(5)..];
            assert!(started.elapsed() < PATIENCE, "{what}: the log ends with {last:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn send(&self, signal: i32) {
        // SAFETY: the number is that of a child that has not been waited for.
        assert_eq!(unsafe { libc::kill(self.tool.id() as i32, signal) }, 0);
    }

    /// Stops the tool alone while it waits for its command.
    fn stop(&self) {
        let tool = self.tool.id();
        eventually("the tool waits", || state(tool) == Some('S'));
        self.send(libc::SIGSTOP);
        // A tracer, as in CI, makes the letter a small one.
        eventually("the tool is stopped", || matches!(state(tool), Some('T' | 't')));
    }

    /// The command, once it has stopped itself.
    fn stopped_command(&self) -> u32 {
        let pid = std::fs::read_to_string(self.dir.path().join("pid")).unwrap();
        let command = pid.trim().parse().unwrap();
        // A tracer, as in CI, makes the letter a small one.
        eventually("the command is stopped", || matches!(state(command), Some('T' | 't')));
        command
    }

    /// Lets the command end by itself.
    fn may_end(&self) {
        std::fs::remove_file(self.dir.path().join("stay")).unwrap();
    }

    fn end(&mut self) -> ExitStatus {
        let started = Instant::now();
        loop {
            if let Some(status) = self.tool.try_wait().unwrap() {
                return status;
            }
            assert!(started.elapsed() < PATIENCE, "the tool goes on: {:?}", self.log());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The code of the tool, and what the command has noted after its start.
    fn told(&mut self) -> (Option<i32>, Vec<String>) {
        let code = self.end().code();
        (code, self.log().split_off(1))
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.dir.path().join("stay"));
        // A command that is still stopped after a failed row would stay for ever. Once the tool has
        // been waited for, its number may belong to another process.
        if matches!(self.tool.try_wait(), Ok(None)) {
            let pid = std::fs::read_to_string(self.dir.path().join("pid")).unwrap_or_default();
            let command = pid.trim().parse().ok();
            if let Some(command) = command.filter(|&command| is_below(command, self.tool.id())) {
                // SAFETY: the tool, which has not been waited for, is above this process.
                unsafe { libc::kill(command as i32, libc::SIGCONT) };
            }
        }
        let _ = self.tool.kill();
        let _ = self.tool.wait();
    }
}

fn eventually(what: &str, seen: impl Fn() -> bool) {
    let started = Instant::now();
    while !seen() {
        assert!(started.elapsed() < PATIENCE, "not seen: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The letter for the state of a process: `S` waits, `T` is stopped (`t` if it is traced), and
/// `Z` has ended.
fn state(process: u32) -> Option<char> {
    let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
    stat.rsplit_once(") ")?.1.chars().next()
}

/// Whether `process` was started by `above`, or by a process that is below it. `ken run` works in
/// a process of its own, so the command may be a child of a child.
fn is_below(process: u32, above: u32) -> bool {
    let parent = |process: u32| -> Option<u32> {
        let stat = std::fs::read_to_string(format!("/proc/{process}/stat")).ok()?;
        stat.rsplit_once(") ")?.1.split(' ').nth(1)?.parse().ok()
    };
    std::iter::successors(parent(process), |&next| parent(next)).any(|next| next == above)
}

/// The tool as a native program, in `dir`.
fn native(tool: &str, dir: &Path) -> PathBuf {
    let (profile, artifact) = (dir.join("profile.json"), dir.join("artifact"));
    std::fs::write(&profile, PROFILE).unwrap();
    std::fs::create_dir(&artifact).unwrap();
    let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
    build.arg("native-build").args([&page(tool), &artifact, &profile]);
    let built = build.output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    artifact.join("ken-starter")
}

/// Makes the library of `start.c` in `dir`.
fn library(dir: &Path) -> PathBuf {
    let source = dir.join("start.c");
    let library = source.with_extension("so");
    std::fs::write(&source, START).unwrap();
    let mut cc = Command::new("cc");
    cc.args(["-shared", "-fPIC", "-o"]).args([&library, &source]).arg("-ldl");
    assert!(cc.status().unwrap().success(), "compile start.c");
    library
}

fn page(tool: &str) -> PathBuf {
    let page = format!("../../examples/{tool}/{tool}.ken.md");
    Path::new(env!("CARGO_MANIFEST_DIR")).join(page)
}

fn noted(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// The signal goes to the tool alone. The command sees it, and the code of the tool is that of
/// the command: 7 if it ends at the signal, 3 if it goes on, and 128 and N if N ends it.
fn hands_on(tool: &[&str], signals: &[(&str, i32)]) {
    for &(name, signal) in signals {
        let mut run = Run::new(tool, Then::Ends, None);
        run.send(signal);
        assert_eq!(run.told(), (Some(7), noted(&[name])), "{tool:?} {name}");

        let mut run = Run::new(tool, Then::GoesOn, None);
        run.send(signal);
        run.until("the command sees the signal", |log| log.len() > 1);
        run.may_end();
        assert_eq!(run.told(), (Some(3), noted(&[name, "end"])), "{tool:?} {name}");

        let mut run = Run::new(tool, Then::Nothing, None);
        run.send(signal);
        assert_eq!(run.told(), (Some(128 + signal), noted(&[])), "{tool:?} {name}");
    }
}

/// AC-1, AC-3. Promise class: normative compatibility vector. MEASURED: what the command notes,
/// and the code of the tool, for each signal that Ken can claim. CLAIMED: a signal to `nice` alone
/// reaches the command once, and the command decides how the tool ends. THE GAP: the signal comes
/// when the command runs; the moments before that are in `a_signal_at_the_start_is_not_lost`.
#[test]
fn nice_hands_on_hup_and_int() {
    hands_on(&["nice"], &[HUP, INT]);
}

/// As `nice_hands_on_hup_and_int`.
#[test]
fn nice_hands_on_usr1_usr2_and_term() {
    hands_on(&["nice"], &[USR1, USR2, TERM]);
}

/// As `nice_hands_on_hup_and_int`, for `env`.
#[test]
fn env_hands_on_hup_and_int() {
    hands_on(&["env"], &[HUP, INT]);
}

/// As `nice_hands_on_hup_and_int`, for `env`.
#[test]
fn env_hands_on_usr1_usr2_and_term() {
    hands_on(&["env"], &[USR1, USR2, TERM]);
}

/// As `nice_hands_on_hup_and_int`, for `timeout`, which hands on these three.
#[test]
fn timeout_hands_on_hup_int_and_term() {
    hands_on(&["timeout", "600"], &[HUP, INT, TERM]);
}

/// AC-2. Promise class: normative compatibility vector. Without a limit the signal is handed on
/// too, and so is the signal of `-s`. Any other one ends the tool, and the command goes on.
#[test]
fn timeout_hands_on_its_own_signal() {
    hands_on(&["timeout", "0"], &[TERM]);
    hands_on(&["timeout", "-s", "USR1", "600"], &[USR1]);
    hands_on(&["timeout", "-s", "USR2", "600"], &[USR2]);
    let mut run = Run::new(&["timeout", "-s", "USR1", "600"], Then::GoesOn, None);
    run.send(libc::SIGUSR2);
    assert_eq!(run.end().signal(), Some(libc::SIGUSR2));
    run.may_end();
    run.until("the command ends", |log| log == ["up", "end"]);
}

/// AC-2. Promise class: normative compatibility vector. MEASURED: what the command notes if it
/// goes on after a signal, and nobody but the tool can send TERM. CLAIMED: a signal does not end
/// the limit, and the code is then 124. THE GAP: the limit is long enough for the signal to come
/// first, which took up to 0.8 s here under load; how exactly it is kept is not measured.
#[test]
fn a_command_that_goes_on_still_ends_at_its_limit() {
    for (name, signal) in [HUP, INT, TERM] {
        let mut run = Run::new(&["timeout", "20"], Then::GoesOn, None);
        run.send(signal);
        run.until("the limit passes", |log| log.len() > 2);
        run.may_end();
        assert_eq!(run.told(), (Some(124), noted(&[name, "TERM", "end"])), "{name}");
    }
}

/// AC-2. Promise class: normative compatibility vector. With `-k` a signal starts the time after
/// which KILL comes. It does not put off a limit that is nearer: then KILL comes at the limit.
/// A second signal is handed on, and starts nothing. GNU ends by KILL, which a shell shows as 137.
#[test]
fn a_signal_starts_the_time_until_kill() {
    for (name, signal) in [HUP, INT, TERM] {
        let mut run = Run::new(&["timeout", "-k", "0.3", "600"], Then::GoesOn, None);
        run.send(signal);
        assert_eq!(run.told(), (Some(137), noted(&[name])), "{name}");
    }
    let mut run = Run::new(&["timeout", "-k", "600", "8"], Then::GoesOn, None);
    run.send(libc::SIGTERM);
    run.until("the first signal", |log| log.len() > 1);
    run.send(libc::SIGINT);
    assert_eq!(run.told(), (Some(137), noted(&["TERM", "INT"])));
}

/// A command that has stopped itself, with what `start` makes of the options of `timeout`.
fn ends_a_stopped_command(start: impl Fn(&[&str], Then) -> Run) {
    let stopped = |options: &[&str]| {
        let run = Run::running(|| start(options, Then::Stops));
        run.stopped_command();
        run
    };
    // The signal of the limit ends it, also if KILL would come later.
    for options in [&["3"][..], &["-k", "600", "3"]] {
        assert_eq!(stopped(options).told(), (Some(124), noted(&[])), "{options:?}");
    }
    // So does a signal that the tool hands on.
    for (name, signal) in [HUP, INT, TERM] {
        let mut run = stopped(&["600"]);
        run.send(signal);
        assert_eq!(run.told(), (Some(128 + signal), noted(&[])), "{name}");
    }
    // CONT as the signal of the limit lets it go on to an end of its own.
    let mut run = stopped(&["-s", "CONT", "3"]);
    run.until("the command goes on", |log| log == ["up", "on"]);
    run.may_end();
    assert_eq!(run.told(), (Some(124), noted(&["on", "end"])));
}

/// APP-COREUTILS-TIMEOUT-WAKES-A-STOPPED-COMMAND, AC-1, AC-2. Promise class: normative
/// compatibility vector. MEASURED: the code of the tool, and what the command notes, if the
/// command is stopped when a signal comes for it. CLAIMED: a stopped command ends at its limit
/// and at a signal to the tool. A handed-on signal gives 128 and its number, where GNU's tool
/// ends by the signal. THE GAP: under `ken run`; the next row asks the native program.
#[test]
fn a_stopped_command_ends_at_its_limit() {
    ends_a_stopped_command(|options, then| {
        Run::start(&[&["timeout"], options].concat(), then, None, None)
    });
}

/// As `a_stopped_command_ends_at_its_limit`, for the native program.
#[test]
fn a_native_timeout_ends_a_stopped_command() {
    let dir = tempfile::tempdir().unwrap();
    let tool = native("timeout", dir.path());
    ends_a_stopped_command(|options, then| {
        let mut native = Command::new(&tool);
        native.args(options);
        Run::of(native, then, None, None)
    });
}

/// AC-3. Promise class: normative compatibility vector. MEASURED: what a command that runs and
/// catches TERM and CONT notes. CLAIMED: CONT comes after the signal, of the limit and of a
/// signal to the tool, and comes once if it is the signal itself. THE GAP: GNU signals the
/// group as well, so its command can note each twice. Two signals that wait at the same time
/// have no order of their own for a shell, so the row compares what has come, not when.
#[test]
fn a_running_command_gets_cont_after_the_signal() {
    let sorted = |mut log: Vec<String>| {
        log.sort();
        log
    };
    let mut run = Run::new(&["timeout", "3"], Then::SeesCont, None);
    run.until("both signals", |log| log.len() > 2);
    run.may_end();
    let (code, log) = run.told();
    assert_eq!((code, sorted(log)), (Some(124), noted(&["CONT", "TERM", "end"])));

    let mut run = Run::new(&["timeout", "600"], Then::SeesCont, None);
    run.send(libc::SIGTERM);
    run.until("both signals", |log| log.len() > 2);
    run.may_end();
    let (code, log) = run.told();
    assert_eq!((code, sorted(log)), (Some(3), noted(&["CONT", "TERM", "end"])));

    let mut run = Run::new(&["timeout", "-s", "CONT", "3"], Then::SeesCont, None);
    run.until("the signal", |log| log.len() > 1);
    std::thread::sleep(Duration::from_millis(500));
    run.may_end();
    assert_eq!(run.told(), (Some(124), noted(&["CONT", "end"])));
}

/// AC-2. Promise class: durable invariant. MEASURED: the limit, if the claim holds a signal at
/// each wait of the tool. A library sees to that: before each wait the tool gets a HUP from
/// itself. CLAIMED: the tool looks at the clock before it takes the next signal. THE GAP: under
/// `ken run`.
#[test]
fn a_stream_of_signals_does_not_hold_off_the_limit() {
    let stream = Some(("STREAM", "log"));
    let mut run = Run::start(&["timeout", "1"], Then::GoesOn, None, stream);
    run.until("a signal", |log| log.contains(&"HUP".to_owned()));
    run.until("the limit passes", |log| log.contains(&"TERM".to_owned()));
    run.may_end();
    assert_eq!(run.end().code(), Some(124));
}

/// AC-0. Promise class: durable invariant. MEASURED: a signal while the tool starts the command,
/// which a library holds up for that long. CLAIMED: the tool holds its claim before it starts
/// the command. So the signal does not end the tool alone, and ends the command as soon as that
/// runs. THE GAP: one moment of the start, under `ken run`.
#[test]
fn a_signal_at_the_start_is_not_lost() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::start(tool, Then::Nothing, None, Some(("HELD", "go")));
        let started = Instant::now();
        while !run.dir.path().join("seen").exists() {
            assert!(started.elapsed() < PATIENCE, "{tool:?}: no start");
            std::thread::sleep(Duration::from_millis(5));
        }
        run.send(libc::SIGTERM);
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(run.dir.path().join("go"), "").unwrap();
        assert_eq!(run.end().code(), Some(128 + libc::SIGTERM), "{tool:?}");
        assert!(!run.log().contains(&"end".to_owned()), "{tool:?}: {:?}", run.log());
    }
}

/// AC-0. Promise class: durable invariant. A tool that cannot get ready to wait starts nothing,
/// and says so with the code of its own failures.
#[test]
fn a_tool_that_cannot_wait_starts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let library = library(dir.path());
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
        ken.arg("run").arg(page(tool[0])).arg("--").args(&tool[1..]);
        ken.args(["/bin/sh", "-c", "echo ran"]).stdin(Stdio::null());
        let ran = ken.env("LD_PRELOAD", &library).env("NO_SET", "1").output().unwrap();
        let said = format!("{}: cannot wait for '/bin/sh': Too many open files\n", tool[0]);
        assert_eq!(String::from_utf8_lossy(&ran.stderr), said);
        assert_eq!((ran.status.code(), &ran.stdout[..]), (Some(125), &b""[..]), "{tool:?}");
    }
}

/// AC-3. Promise class: normative compatibility vector for `nice` and `env`, and transition
/// sentinel for `timeout`: GNU's gives its command the default action of HUP back, and HUP ends
/// that. MEASURED: a run that begins as under `nohup`. CLAIMED: neither the tool nor the command
/// ends at HUP. THE GAP: the shell cannot tell whether HUP was handed on.
#[test]
fn an_ignored_signal_stays_ignored() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::new(tool, Then::GoesOn, Some(libc::SIGHUP));
        run.send(libc::SIGHUP);
        std::thread::sleep(Duration::from_millis(300));
        run.send(libc::SIGINT);
        run.until("the second signal", |log| log.len() > 1);
        run.may_end();
        assert_eq!(run.told(), (Some(3), noted(&["INT", "end"])), "{tool:?}");
    }
}

/// AC-3, AC-4. Promise class: transition sentinel, until a child can be given the default action
/// of a signal. If the caller ignores TERM, the TERM of the limit does nothing, and the command
/// goes on. GNU's `timeout` ends it. With `-k` an ignored HUP starts the time until KILL, as with
/// GNU.
#[test]
fn a_limit_whose_signal_is_ignored_is_as_stated() {
    let mut run = Run::new(&["timeout", "0.2"], Then::GoesOn, Some(libc::SIGTERM));
    std::thread::sleep(Duration::from_secs(4));
    run.may_end();
    assert_eq!(run.told(), (Some(124), noted(&["end"])));

    let mut run = Run::new(&["timeout", "-k", "0.3", "600"], Then::GoesOn, Some(libc::SIGHUP));
    run.send(libc::SIGHUP);
    assert_eq!(run.told(), (Some(137), noted(&[])));
}

/// AC-4. Promise class: transition sentinel, until QUIT can be claimed. It ends the tool, and the
/// command goes on. GNU's `nice` and `env` are the command, and GNU's `timeout` hands QUIT on.
#[test]
fn quit_ends_the_tool_alone_as_stated() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::new(tool, Then::Nothing, None);
        run.send(libc::SIGQUIT);
        assert_eq!(run.end().signal(), Some(libc::SIGQUIT), "{tool:?}");
        run.may_end();
        run.until("the command ends", |log| log == ["up", "end"]);
    }
}

/// AC-4. Promise class: transition sentinel. A signal to the whole group, as from a terminal,
/// reaches the command itself and comes from the tool once more. With GNU that is so for
/// `timeout`; its `nice` and `env` are the command, which sees it once. Two that wait at the same
/// time are one, so a signal is sent until the command has noted more than were sent.
#[test]
fn a_signal_to_the_group_can_come_twice_as_stated() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::new(tool, Then::GoesOn, None);
        let mut sent = 0;
        while run.log().len() <= sent + 1 {
            assert!(sent < 20, "{tool:?}: {:?}", run.log());
            // SAFETY: the tool leads a group of its own, and has not been waited for.
            assert_eq!(unsafe { libc::kill(-(run.tool.id() as i32), libc::SIGINT) }, 0);
            sent += 1;
            run.until("the command sees the signal", |log| log.len() > sent);
            std::thread::sleep(Duration::from_millis(500));
        }
        run.may_end();
        let (code, log) = run.told();
        assert_eq!(code, Some(3), "{tool:?}");
        assert!(log[..log.len() - 1].iter().all(|line| line == "INT"), "{tool:?}: {log:?}");
    }
}

/// AC-4. Promise class: transition sentinel for the descriptor, which GNU's tools hand on.
#[test]
fn a_descriptor_above_two_does_not_arrive_as_stated() {
    let look = "[ -e /proc/$$/fd/3 ] && echo open || echo closed";
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Command::new("/bin/sh");
        run.args(["-c", "exec \"$0\" \"$@\" 3</dev/null"]).arg(env!("CARGO_BIN_EXE_ken"));
        run.arg("run").arg(page(tool[0])).arg("--").args(&tool[1..]);
        let ran = run.args(["/bin/sh", "-c", look]).stdin(Stdio::null()).output().unwrap();
        assert_eq!((ran.status.code(), &ran.stdout[..]), (Some(0), &b"closed\n"[..]), "{tool:?}");
    }
}

/// AC-4. Promise class: transition sentinel for `nice` and `env`, whose GNU programs are the
/// command, and normative compatibility vector for `timeout`. MEASURED: the end of a tool if TERM
/// comes when the command has ended and the tool has not collected it, which a library sees to.
/// CLAIMED: while the claim is open, such a signal changes nothing. THE GAP: under `ken run`; in
/// which order the tool sees the two makes no difference to its end.
#[test]
fn a_signal_after_the_end_is_dropped_as_stated() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::start(tool, Then::Nothing, None, Some(("LATE", "yes")));
        run.until("the command runs", |log| log == ["up"]);
        let command = std::fs::read_to_string(run.dir.path().join("pid")).unwrap();
        let command = command.trim().parse().unwrap();
        run.may_end();
        eventually("the command has ended", || state(command) == Some('Z'));
        run.send(libc::SIGTERM);
        assert_eq!(run.told(), (Some(3), noted(&["end"])), "{tool:?}");
    }
}

/// AC-4. Promise class: transition sentinel, as above. MEASURED: the end of a tool if TERM comes
/// just after it has given its claim back, which a library sees to. CLAIMED: from then on a
/// signal can end the tool. THE GAP: under `ken run`, and one moment of that time.
#[test]
fn a_signal_after_the_claim_ends_the_tool_as_stated() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::start(tool, Then::Nothing, None, Some(("AFTER", "go")));
        run.until("the command runs", |log| log == ["up"]);
        run.may_end();
        let seen = run.dir.path().join("seen");
        eventually("the claim is closed", || seen.exists());
        run.send(libc::SIGTERM);
        assert_eq!(run.end().signal(), Some(libc::SIGTERM), "{tool:?}");
        assert_eq!(run.log(), ["up", "end"], "{tool:?}");
    }
}

/// Promise class: normative compatibility vector. MEASURED: the code of the tool if it and its
/// command are stopped and go on, as with Ctrl-Z and `fg`. CLAIMED: a stop does not lose the
/// command. THE GAP: under `ken run`; the native programs have tests of their own.
#[test]
fn a_stopped_job_goes_on_to_its_end() {
    for tool in [&["nice"][..], &["env"], &["timeout", "600"]] {
        let mut run = Run::new(tool, Then::Nothing, None);
        std::thread::sleep(Duration::from_millis(300));
        for signal in [libc::SIGSTOP, libc::SIGCONT] {
            // SAFETY: the tool leads a group of its own, and has not been waited for.
            assert_eq!(unsafe { libc::kill(-(run.tool.id() as i32), signal) }, 0);
            std::thread::sleep(Duration::from_millis(300));
        }
        run.may_end();
        assert_eq!(run.told(), (Some(3), noted(&["end"])), "{tool:?}");
    }
}

/// The native tool is stopped while it waits, and goes on. Then the command ends by itself, or a
/// TERM to the tool reaches it.
fn waits_on_after_a_stop(tool: &Path, options: &[&str]) {
    let start = |then| {
        let mut native = Command::new(tool);
        native.args(options);
        let run = Run::of(native, then, None, None);
        run.until("the command runs", |log| log == ["up"]);
        run.stop();
        run.send(libc::SIGCONT);
        run
    };
    let mut run = start(Then::Nothing);
    run.may_end();
    assert_eq!(run.told(), (Some(3), noted(&["end"])), "{tool:?}");

    let mut run = start(Then::Ends);
    run.send(libc::SIGTERM);
    assert_eq!(run.told(), (Some(7), noted(&["TERM"])), "{tool:?}");
}

/// Promise class: normative compatibility vector. MEASURED: the code of the native tool, and what
/// the command notes, if the tool alone was stopped. CLAIMED: the system interrupts the wait, and
/// the tool waits again. THE GAP: one stop.
#[test]
fn a_native_nice_waits_on_after_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    waits_on_after_a_stop(&native("nice", dir.path()), &[]);
}

/// As `a_native_nice_waits_on_after_a_stop`.
#[test]
fn a_native_env_waits_on_after_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    waits_on_after_a_stop(&native("env", dir.path()), &[]);
}

/// As `a_native_nice_waits_on_after_a_stop`. A limit that has passed during the stop is over at
/// once when the tool goes on. One that began again would take 20 s from there.
#[test]
fn a_native_timeout_waits_on_and_keeps_its_limit_after_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    let tool = native("timeout", dir.path());
    waits_on_after_a_stop(&tool, &["600"]);

    let mut timeout = Command::new(&tool);
    timeout.arg("20");
    let mut run = Run::of(timeout, Then::GoesOn, None, None);
    run.until("the command runs", |log| log == ["up"]);
    run.stop();
    std::thread::sleep(Duration::from_secs(21));
    assert_eq!(run.log(), ["up"]);
    let goes_on = Instant::now();
    run.send(libc::SIGCONT);
    run.until("the limit passes", |log| log.len() > 1);
    let took = goes_on.elapsed();
    run.may_end();
    assert_eq!(run.told(), (Some(124), noted(&["TERM", "end"])));
    assert!(took < Duration::from_secs(15), "the limit began again: {took:?}");
}
