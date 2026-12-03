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

// Watchdogs fail the row; a timeout is never an EOF, reset, or reply.
const START: Duration = Duration::from_secs(120);
const IO: Duration = Duration::from_secs(20);
const BUILD: Duration = Duration::from_secs(360);
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/line_service/line_service.ken")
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

    fn start(budget: &str) -> Self {
        // With no explicit FS root the CLI's execution-start cwd is the
        // authority root. Use a private, short, absolute path beneath it.
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let socket = root.path().join("service.sock");
        let mut run = Self::spawn(
            root,
            &[
                Path::new("run"),
                &example(),
                Path::new("--"),
                &socket,
                Path::new(budget),
            ],
        );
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

/// Durable parity. MEASURED: both lanes execute the recursive action runner
/// through its callback, print `action` and exit successfully. CLAIMED: this
/// call shape preserves its answer and effect when built natively.
/// GAP: the fixture omits the full example's policy and socket setup.
#[test]
fn native_hostio_answer_member_matches_interpreter() {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/line_service_hostio_answer.ken");
    let mut run = Run::spawn(
        root,
        &[Path::new("native-build"), &source, &artifacts, &profile],
    );
    let status = run.wait(BUILD);
    let stderr = run.log("stderr");
    assert_eq!(status.code(), Some(0), "{stderr}");
    let path = PathBuf::from(run.log("stdout").trim());
    assert!(path.starts_with(&artifacts) && path.is_file(), "{path:?}");
    let mut interpreted = Run::spawn(
        tempfile::tempdir_in("/tmp").unwrap(),
        &[Path::new("run"), &source, Path::new("--"), Path::new("abc")],
    );
    let mut native = Run::spawn_program(
        tempfile::tempdir_in("/tmp").unwrap(),
        &path,
        &[Path::new("abc")],
    );
    assert_eq!(interpreted.wait(START).code(), Some(0), "{}", interpreted.log("stderr"));
    assert_eq!(native.wait(START).code(), Some(0), "{}", native.log("stderr"));
    assert_eq!(interpreted.log("stdout"), "action\n");
    assert_eq!(native.log("stdout"), interpreted.log("stdout"));
    assert_eq!(native.log("stderr"), interpreted.log("stderr"));
}

/// Transition sentinel for the B1a computational-match scrutinee gap.
/// MEASURED: the first coded error is at run_actions and no artifacts are
/// emitted. CLAIMED: the full example gets beyond the previous serve_loop
/// refusal. GAP: this does not identify the producer or establish native parity.
#[test]
fn line_service_native_build_refuses_performed_call_scrutinee() {
    let root = tempfile::tempdir_in("/tmp").unwrap();
    let artifacts = root.path().join("artifacts");
    fs::create_dir(&artifacts).unwrap();
    let profile = root.path().join("profile.json");
    fs::write(&profile, PROFILE).unwrap();
    let mut run = Run::spawn(
        root,
        &[Path::new("native-build"), &example(), &artifacts, &profile],
    );
    let status = run.wait(Duration::from_secs(1200));
    let stderr = run.log("stderr");
    assert_eq!(status.code(), Some(1), "{stderr}");
    let first_error = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("expected a native error, got {stderr:?}"));
    assert_eq!(
        first_error,
        concat!(
            "error[E0079]: ken native-build: unsupported checked-core expression lowering for ",
            "decl:native-program::run_actions [performed_call_scrutinee_not_direct]: ",
            "a performed call is a computational match's scrutinee that B1a direct-style lowering did not consume"
        )
    );
    assert_eq!(fs::read_dir(artifacts).unwrap().count(), 0);
}
