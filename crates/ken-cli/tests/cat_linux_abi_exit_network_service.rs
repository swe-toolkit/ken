//! NETWORK-SERVICE acceptance; spec 38 §§1.7, 1.10, 1.13 and 1.16.
#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[path = "support/stopped_program.rs"]
mod stopped_program;
#[path = "support/waiting_service.rs"]
mod waiting_service;

// Watchdogs fail the row; a timeout is never an EOF, reset, or reply.
const START: Duration = Duration::from_secs(120);
const IO: Duration = Duration::from_secs(20);
// The native build took 601 s locally on a loaded machine.
const BUILD: Duration = Duration::from_secs(2400);
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/line_service/line_service.ken")
}

/// What executes line_service: `ken run`, or a built native executable.
#[derive(Clone, Copy)]
enum Executor<'a> {
    Interpreter,
    Native(&'a Path),
}

struct Run {
    cli: Child,
    root: TempDir,
    status: Option<ExitStatus>,
}

impl Run {
    fn spawn(root: TempDir, args: &[&Path]) -> Self {
        Self::spawn_program(root, Path::new(env!("CARGO_BIN_EXE_ken")), args)
    }

    fn spawn_program(root: TempDir, executable: &Path, args: &[&Path]) -> Self {
        let mut command = Command::new(executable);
        command
            .args(args)
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(File::create(root.path().join("stdout")).unwrap())
            .stderr(File::create(root.path().join("stderr")).unwrap());
        // SAFETY: Only the forked CLI's launch posture is changed, using
        // async-signal-safe calls before it execs. The test runner is untouched.
        unsafe {
            command.pre_exec(|| {
                for signal in [libc::SIGTERM, libc::SIGINT] {
                    if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                        return Err(io::Error::last_os_error());
                    }
                }
                let mut mask = std::mem::zeroed();
                if libc::sigemptyset(&mut mask) != 0
                    || libc::sigprocmask(libc::SIG_SETMASK, &mask, std::ptr::null_mut()) != 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Self {
            cli: command.spawn().expect("spawn ken"),
            root,
            status: None,
        }
    }

    fn socket(&self) -> PathBuf {
        self.root.path().join("service.sock")
    }

    fn log(&self, file: &str) -> String {
        fs::read_to_string(self.root.path().join(file)).unwrap()
    }

    fn try_wait(&mut self) -> Option<ExitStatus> {
        if self.status.is_some() {
            return self.status;
        }
        // Observe the child without reaping it. Drop kills the process group
        // before reaping so the group leader's pid cannot be recycled first.
        // SAFETY: info is writable and the pid is our own child.
        let info = unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let rc = libc::waitid(
                libc::P_PID,
                self.cli.id(),
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            );
            if rc != 0 {
                let error = io::Error::last_os_error();
                if error.kind() == io::ErrorKind::Interrupted {
                    return None;
                }
                panic!("waitid for ken: {error}");
            }
            if info.si_pid() == 0 {
                return None;
            }
            (info.si_code, info.si_status())
        };
        let raw = match info {
            (libc::CLD_EXITED, code) => code << 8,
            (libc::CLD_KILLED, signal) => signal,
            (libc::CLD_DUMPED, signal) => signal | 0x80,
            (kind, _) => panic!("unexpected waitid status kind {kind}"),
        };
        self.status = Some(ExitStatus::from_raw(raw));
        self.status
    }

    fn wait(&mut self, limit: Duration) -> ExitStatus {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(status) = self.try_wait() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "service did not exit: {}",
                self.log("stderr")
            );
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// line_service on `args`, in `root`.
    fn line_service(executor: Executor<'_>, root: TempDir, args: &[&Path]) -> Self {
        match executor {
            Executor::Interpreter => {
                let source = example();
                let mut argv = vec![Path::new("run"), &source, Path::new("--")];
                argv.extend(args);
                Self::spawn(root, &argv)
            }
            Executor::Native(executable) => Self::spawn_program(root, executable, args),
        }
    }

    fn start(budget: &str) -> Self {
        Self::start_on(Executor::Interpreter, budget)
    }

    fn start_on(executor: Executor<'_>, budget: &str) -> Self {
        // With no explicit FS root the CLI's execution-start cwd is the
        // authority root. Use a private, short, absolute path beneath it.
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let socket = root.path().join("service.sock");
        let mut run = Self::line_service(executor, root, &[&socket, Path::new(budget)]);
        let deadline = Instant::now() + START;
        while !run.log("stdout").lines().any(|line| line == "serving") {
            assert!(
                run.try_wait().is_none() && Instant::now() < deadline,
                "no serving handshake: {:?}; {}",
                run.status,
                run.log("stderr")
            );
            thread::sleep(Duration::from_millis(20));
        }
        run
    }

    fn client(&self) -> Peer {
        let stream = UnixStream::connect(self.socket()).expect("connect to ready service");
        stream.set_read_timeout(Some(IO)).unwrap();
        stream.set_write_timeout(Some(IO)).unwrap();
        Peer(BufReader::new(stream))
    }

    fn stop(&mut self, signal: libc::c_int) {
        assert!(
            self.try_wait().is_none(),
            "premature exit: {:?}; {}",
            self.status,
            self.log("stderr")
        );
        // SAFETY: This pid is our unreaped direct child, not the test group.
        assert_eq!(unsafe { libc::kill(self.cli.id() as i32, signal) }, 0);
        let status = self.wait(IO);
        assert_eq!(
            status.code(),
            Some(0),
            "shutdown by signal {signal}: {status:?}; {}",
            self.log("stderr")
        );
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // SAFETY: The unreaped CLI was launched into its own process group.
        // Kill it before reaping the leader, in case a worker survived.
        unsafe { libc::kill(-(self.cli.id() as i32), libc::SIGKILL) };
        let _ = self.cli.wait();
    }
}

struct Peer(BufReader<UnixStream>);

impl Peer {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.0.get_mut().write_all(bytes)
    }

    fn reply(&mut self, expected: &[u8], step: &str) {
        let mut line = Vec::new();
        self.0
            .read_until(b'\n', &mut line)
            .unwrap_or_else(|error| panic!("{step}: {error}"));
        assert_eq!(
            line,
            expected,
            "{step}: got {:?}, expected {:?}",
            String::from_utf8_lossy(&line),
            String::from_utf8_lossy(expected)
        );
    }

    fn ask(&mut self, request: &[u8], expected: &[u8], step: &str) {
        self.send(request)
            .unwrap_or_else(|error| panic!("{step}: {error:?}"));
        self.reply(expected, step);
    }

    fn eof(&mut self) {
        assert_eq!(self.0.read(&mut [0]).expect("read EOF, not a timeout"), 0);
    }

    /// One whole reply line to `request`, as the peer received it.
    fn answer(&mut self, request: &[u8], step: &str) -> Vec<u8> {
        self.send(request)
            .unwrap_or_else(|error| panic!("{step}: {error:?}"));
        let mut line = Vec::new();
        self.0
            .read_until(b'\n', &mut line)
            .unwrap_or_else(|error| panic!("{step}: {error}"));
        assert_eq!(line.last(), Some(&b'\n'), "{step}: no reply, got {line:?}");
        line
    }
}

fn first_reply(a: &Peer, b: &Peer) -> (bool, bool) {
    // Wait on both peers rather than mistaking a wrongly routed reply for a
    // timeout. Neither reader has a pending expected reply in its buffer.
    assert!(a.0.buffer().is_empty() && b.0.buffer().is_empty());
    let mut fds = [
        libc::pollfd {
            fd: a.0.get_ref().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: b.0.get_ref().as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    // SAFETY: fds is a mutable array with the supplied number of entries.
    let ready = unsafe {
        libc::poll(
            fds.as_mut_ptr(),
            fds.len() as libc::nfds_t,
            IO.as_millis() as i32,
        )
    };
    assert!(ready > 0, "both peers silent or poll failed: {ready}");
    (fds[0].revents != 0, fds[1].revents != 0)
}

/// Durable invariant, R1. MEASURED: exact per-peer wire bytes on two peers
/// whose writes interleave, including a request sent in two writes.
/// CLAIMED: replies retain their own connection's line and ordinal.
/// GAP: peer writes do not pin the server's kernel receive chunk boundaries.
#[test]
fn interleaved_requests_keep_connection_local_ordinals() {
    let mut run = Run::start("64");
    let mut a = run.client();
    a.ask(b"a1\n", b"1 a1\n", "A's first reply");
    let mut b = run.client();
    b.send(b"b1\n").unwrap();
    let (a_ready, b_ready) = first_reply(&a, &b);
    if a_ready {
        a.reply(
            b"2 a2\n",
            "A's second reply (B's request must not route here)",
        );
        panic!("A replied before A sent its second request");
    }
    assert!(b_ready, "B's reply did not reach B");
    b.reply(b"1 b1\n", "B's first reply");
    a.ask(b"a2\n", b"2 a2\n", "A's second reply");
    b.ask(b"b2\n", b"2 b2\n", "B's second reply");
    a.send(b"sp").unwrap();
    // A second peer can make progress while A has not sent a newline.
    b.ask(
        b"next\n",
        b"3 next\n",
        "B with A's request still incomplete",
    );
    a.ask(b"lit\n", b"3 split\n", "A's split request");
    run.stop(libc::SIGTERM);
    a.eof();
    b.eof();
}

/// Durable invariant, R2. MEASURED: EOF on invalid lines, a reply at exactly
/// 64 bytes, and replies on an unrelated peer after both errors.
/// CLAIMED: the protocol and executor isolate errors by connection.
/// GAP: only the empty and overlong wire cases are measured here.
#[test]
fn empty_and_overlong_lines_close_only_their_own_connection() {
    let mut run = Run::start("64");
    let mut a = run.client();
    a.ask(b"ok\n", b"1 ok\n", "A before its error");
    let mut b = run.client();
    b.ask(b"x\n", b"1 x\n", "B before A's error");
    a.send(b"\n").unwrap();
    a.eof();
    b.ask(b"y\n", b"2 y\n", "B after A's error");
    let mut c = run.client();
    let mut limit = vec![b'q'; 64];
    limit.push(b'\n');
    c.ask(
        &limit,
        &[b"1 ".as_slice(), &limit].concat(),
        "64-byte request",
    );
    c.send(&[b'z'; 65]).unwrap();
    c.eof();
    b.ask(b"z\n", b"3 z\n", "B after C's error");
    run.stop(libc::SIGTERM);
    b.eof();
}

/// CAT-SERVICE-GOES-ON-AFTER-A-STOP AC-1. Durable invariant. MEASURED: the replies and the end
/// of a service that is stopped six times, and has a budget for four events.
/// CLAIMED: a service goes on after Ctrl-Z and `fg`, and a stop is no event of its loop.
/// GAP: under `ken run`. The native build below runs the same scenario.
#[test]
fn a_stopped_service_serves_on() {
    let ended = stopped_often(Executor::Interpreter);
    assert_eq!(ended.replies, [&b"1 a\n"[..], b"2 b\n"]);
    assert_eq!((ended.exit, ended.stdout.as_str()), (Some(0), "serving\n"));
}

fn signal_shutdown(signal: libc::c_int) {
    let mut run = Run::start("64");
    let mut a = run.client();
    a.ask(b"one\n", b"1 one\n", "A before shutdown");
    let mut b = run.client();
    b.ask(b"two\n", b"1 two\n", "B before shutdown");
    run.stop(signal);
    a.eof();
    b.eof();
    assert_eq!(
        UnixStream::connect(run.socket()).unwrap_err().kind(),
        io::ErrorKind::ConnectionRefused
    );
}

/// Durable invariant, R3. MEASURED: TERM exit 0, two EOFs, refused connect.
/// CLAIMED: claimed TERM shuts down cleanly. GAP: signal only the CLI parent,
/// not the process group; SIGINT is measured independently.
#[test]
fn claimed_sigterm_closes_peers_and_stops_accepting() {
    signal_shutdown(libc::SIGTERM);
}

/// Durable invariant, R4. MEASURED: INT exit 0, two EOFs, refused connect.
/// CLAIMED: claimed INT shuts down cleanly. GAP: loopback Unix-stream path.
#[test]
fn claimed_sigint_closes_peers_and_stops_accepting() {
    signal_shutdown(libc::SIGINT);
}

/// Durable invariant, budget row. MEASURED: one accept plus five driven
/// receive events, then no reply to further requests and exit 0.
/// CLAIMED: exhaustion runs shutdown without another receive or reply.
/// GAP: this uses sequential round trips, not one budget unit per line in
/// a coalesced stream read. On Linux, EOF vs reset depends on queued bytes.
#[test]
fn event_budget_stops_before_another_reply() {
    let mut run = Run::start("6");
    let mut a = run.client();
    for (request, reply) in [
        (b"n0\n", b"1 n0\n"),
        (b"n1\n", b"2 n1\n"),
        (b"n2\n", b"3 n2\n"),
        (b"n3\n", b"4 n3\n"),
        (b"n4\n", b"5 n4\n"),
    ] {
        a.ask(request, reply, "reply within budget");
    }
    match a.send(b"n5\nn6\nn7\n") {
        Ok(()) => (),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
            ) =>
        {
            ()
        }
        Err(error) => panic!("unexpected write failure: {error}"),
    }
    match a.0.read(&mut [0]) {
        Ok(0) => (),
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => (),
        other => panic!("a reply or unexpected failure after the budget was spent: {other:?}"),
    }
    assert_eq!(run.wait(IO).code(), Some(0), "{}", run.log("stderr"));
}

/// Durable invariant. MEASURED: distinct bad arity, nondecimal budget, and
/// nonabsolute path, all refused with exit 2. CLAIMED: invalid argv is not
/// served. GAP: placement outside the FS root is a host refusal, not syntax.
#[test]
fn invalid_arguments_do_not_start_the_listener() {
    for args in [
        &["/tmp/line.sock"][..],
        &["/tmp/line.sock", "6", "extra"],
        &["/tmp/line.sock", ""],
        &["/tmp/line.sock", "1x"],
        &["service.sock", "6"],
    ] {
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let source = example();
        let mut argv = vec![Path::new("run"), &source, Path::new("--")];
        argv.extend(args.iter().map(Path::new));
        let mut run = Run::spawn(root, &argv);
        assert_eq!(
            run.wait(START).code(),
            Some(2),
            "{args:?}: {}",
            run.log("stderr")
        );
        assert!(run.log("stdout").is_empty(), "listener started on {args:?}");
    }
}

/// Everything one run of line_service shows its caller and its peers.
#[derive(Debug, Eq, PartialEq)]
struct Transcript {
    exit: Option<i32>,
    stdout: String,
    stderr: String,
    /// Each reply line, in the order the requests were answered.
    replies: Vec<Vec<u8>>,
}

impl Run {
    fn transcript(&mut self, limit: Duration, replies: Vec<Vec<u8>>) -> Transcript {
        let status = self.wait(limit);
        Transcript {
            exit: status.code(),
            stdout: self.log("stdout"),
            stderr: self.log("stderr"),
            replies,
        }
    }
}

/// Two peers with interleaved and split requests and an empty one, then
/// `signal`. Every request waits for the reply before it, so the order of
/// events, and so the transcript, is the same on every run.
fn interleaved_peers(executor: Executor<'_>, signal: libc::c_int) -> Transcript {
    let mut run = Run::start_on(executor, "64");
    let mut replies = Vec::new();
    let mut a = run.client();
    replies.push(a.answer(b"a1\n", "A's first request"));
    let mut b = run.client();
    replies.push(b.answer(b"b1\n", "B's first request"));
    a.send(b"sp").unwrap();
    replies.push(b.answer(b"next\n", "B with A's request still incomplete"));
    replies.push(a.answer(b"lit\n", "A's split request"));
    a.send(b"\n").unwrap();
    a.eof();
    replies.push(b.answer(b"last\n", "B after A's error"));
    run.stop(signal);
    b.eof();
    run.transcript(IO, replies)
}

/// One request at the 64-byte limit, then one byte past it.
fn line_limit(executor: Executor<'_>) -> Transcript {
    let mut run = Run::start_on(executor, "64");
    let mut a = run.client();
    let mut limit = vec![b'q'; 64];
    limit.push(b'\n');
    let replies = vec![a.answer(&limit, "a 64-byte request")];
    a.send(&[b'z'; 65]).unwrap();
    a.eof();
    run.stop(libc::SIGTERM);
    run.transcript(IO, replies)
}

/// Twelve requests that arrive in one write. Work that doubles with each
/// complete line in a read does not fit the profile's nodes here.
fn requests_in_one_write(executor: Executor<'_>) -> Transcript {
    let mut run = Run::start_on(executor, "64");
    let mut a = run.client();
    let mut replies = vec![a.answer(&b"q\n".repeat(12), "the first of twelve requests")];
    replies.extend((1..12).map(|_| a.answer(b"", "a later request in the same write")));
    run.stop(libc::SIGTERM);
    a.eof();
    run.transcript(IO, replies)
}

/// RT-NATIVE-PER-ITERATION-NODE-RELEASE AC-3: one peer that stays, and 200
/// requests. Every reply carries the request's ordinal. While finished
/// iterations kept their nodes, the profile ran out after 50.
fn long_conversation(executor: Executor<'_>) -> Transcript {
    let mut run = Run::start_on(executor, "300");
    let mut a = run.client();
    let replies = (0..200)
        .map(|n| a.answer(b"q\n", &format!("request {n} of a long conversation")))
        .collect();
    run.stop(libc::SIGTERM);
    a.eof();
    run.transcript(IO, replies)
}

/// One accept and five replies, then an exhausted budget.
fn exhausted_budget(executor: Executor<'_>) -> Transcript {
    let mut run = Run::start_on(executor, "6");
    let mut a = run.client();
    let replies = (0..5)
        .map(|n| a.answer(format!("n{n}\n").as_bytes(), "a request within budget"))
        .collect();
    run.transcript(IO, replies)
}

/// One accept, two requests and TERM, which is the whole budget, with more stops than that
/// between the requests. TERM comes while the service is stopped.
fn stopped_often(executor: Executor<'_>) -> Transcript {
    let mut run = Run::start_on(executor, "4");
    let mut a = run.client();
    let mut replies = vec![a.answer(b"a\n", "the request before the stops")];
    for _ in 0..6 {
        stopped_program::stop_the_waiting(run.cli.id());
        stopped_program::go_on(run.cli.id());
    }
    replies.push(a.answer(b"b\n", "the request after the stops"));
    stopped_program::stop_the_waiting(run.cli.id());
    // SAFETY: This pid is our unreaped direct child, not the test group.
    assert_eq!(unsafe { libc::kill(run.cli.id() as i32, libc::SIGTERM) }, 0);
    stopped_program::go_on(run.cli.id());
    run.transcript(IO, replies)
}

fn invalid_arguments(executor: Executor<'_>, args: &[&str]) -> Transcript {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let args = args.iter().map(Path::new).collect::<Vec<_>>();
    Run::line_service(executor, root, &args).transcript(START, Vec::new())
}

fn assert_native_matches_interpreter(
    case: &str,
    executable: &Path,
    scenario: impl Fn(Executor<'_>) -> Transcript,
) {
    let interpreted = scenario(Executor::Interpreter);
    let native = scenario(Executor::Native(executable));
    assert_eq!(native, interpreted, "{case}: native, then interpreted");
}

/// Durable invariant. MEASURED: for one native build of line_service, the exit
/// code, stdout, stderr and every reply line of each scenario, beside the same
/// scenario under `ken run`: two interleaved peers ended by TERM and by INT, a
/// request at and past the line limit, twelve requests in one write, 200
/// requests on one connection, an exhausted budget, more stops than the budget
/// has events, and three invalid argument lists.
/// CLAIMED: line_service builds natively and matches the interpreter on these
/// workloads. The rows above pin what that behavior is.
/// GAP: parity is claimed for these workloads only. An accept nests the rest of
/// the run within its bracket, so each connection keeps its nodes and its stack
/// until the service ends, and with more of them than the profile holds the
/// native service dies where the interpreter goes on. No limit is asserted here.
/// Effect traces are not compared.
#[test]
fn line_service_native_build_matches_the_interpreter() {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    // The interpreter takes three minutes for this one, so it runs beside the
    // build, which takes longer.
    let interpreted = std::thread::spawn(|| long_conversation(Executor::Interpreter));
    let started = Instant::now();
    let mut build = Run::spawn(
        root,
        &[Path::new("native-build"), &example(), &artifacts, &profile],
    );
    let status = build.wait(BUILD);
    eprintln!("line_service: native-build took {:?}", started.elapsed());
    assert_eq!(status.code(), Some(0), "{}", build.log("stderr"));
    let executable = PathBuf::from(build.log("stdout").trim());
    assert!(
        executable.starts_with(&artifacts) && executable.is_file(),
        "{executable:?}"
    );
    for (case, signal) in [("TERM", libc::SIGTERM), ("INT", libc::SIGINT)] {
        assert_native_matches_interpreter(case, &executable, |on| interleaved_peers(on, signal));
    }
    assert_native_matches_interpreter("line limit", &executable, line_limit);
    assert_native_matches_interpreter("one write", &executable, requests_in_one_write);
    assert_native_matches_interpreter("budget", &executable, exhausted_budget);
    assert_native_matches_interpreter("stops", &executable, stopped_often);
    // Condition 1 of program section 6: between two requests the service waits
    // for the next one, in one thread and without running.
    let mut waiting = Run::start_on(Executor::Native(&executable), "64");
    let mut peer = waiting.client();
    peer.ask(b"a\n", b"1 a\n", "the request before the wait");
    waiting_service::assert_waits_for_an_event(waiting.cli.id());
    peer.ask(b"b\n", b"2 b\n", "the request after the wait");
    waiting.stop(libc::SIGTERM);
    let native = long_conversation(Executor::Native(&executable));
    let interpreted = interpreted.join().unwrap();
    assert_eq!(native, interpreted, "long conversation: native, then interpreted");
    for args in [
        &["/tmp/line.sock"][..],
        &["/tmp/line.sock", "1x"],
        &["service.sock", "6"],
    ] {
        assert_native_matches_interpreter(&format!("{args:?}"), &executable, |on| {
            invalid_arguments(on, args)
        });
    }
}
