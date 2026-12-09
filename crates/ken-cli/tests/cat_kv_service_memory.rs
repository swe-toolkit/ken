//! Interpreter socket acceptance for the in-memory versioned KV example.
#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

// `ken run` loads and checks the catalog before printing `serving`.
// The debug row that timed out in CI run 48051154314 reached that handshake
// locally in 154.637 s alone and 154.938 s with three shard-13 siblings on
// four CPUs. Allow twice the slower sample, rounded up to a whole minute;
// the CI timeout at 240 s did not measure its actual time to readiness.
const START: Duration = Duration::from_secs(360);
// Watchdogs fail the row; a timeout is never an EOF, reset, or reply.
const IO: Duration = Duration::from_secs(30);

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kv_service/kv_service.ken")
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

    fn start() -> Self {
        // With no explicit FS root the CLI's execution-start cwd is the
        // authority root. Use a private, short, absolute path beneath it.
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let socket = root.path().join("service.sock");
        let mut run = Self::spawn(
            root,
            &[Path::new("run"), &example(), Path::new("--"), &socket],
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

#[derive(Debug)]
struct Response {
    raw: Vec<u8>,
    body: Vec<u8>,
}

impl Peer {
    fn send(&mut self, request: &[u8]) {
        self.0.get_mut().write_all(request).unwrap();
    }

    fn line(&mut self) -> Vec<u8> {
        let mut line = Vec::new();
        self.0.read_until(b'\n', &mut line).expect("read HTTP head");
        assert!(line.ends_with(b"\r\n"), "truncated head: {line:?}");
        line
    }

    fn reply(&mut self, status: u16, body: &[u8]) -> Response {
        let mut raw = self.line();
        assert_eq!(raw, format!("HTTP/1.1 {status} \r\n").as_bytes());
        let mut length = None;
        let mut json = false;
        loop {
            let line = self.line();
            raw.extend_from_slice(&line);
            if line == b"\r\n" {
                break;
            }
            if let Some(value) = line.strip_prefix(b"Content-Length: ") {
                assert!(length.is_none(), "duplicate Content-Length");
                length = Some(
                    std::str::from_utf8(&value[..value.len() - 2])
                        .unwrap()
                        .parse::<usize>()
                        .unwrap(),
                );
            } else if line == b"Content-Type: application/json\r\n" {
                assert!(!json, "duplicate Content-Type");
                json = true;
            } else {
                panic!("unexpected response header: {line:?}");
            }
        }
        assert!(json);
        assert_eq!(length, Some(body.len()), "serialized Content-Length");
        // Count the wire bytes independently of the length declared by the server.
        let mut actual = vec![0; body.len()];
        self.0
            .read_exact(&mut actual)
            .expect("read complete HTTP body");
        assert_eq!(actual, body, "exact JSON body");
        raw.extend_from_slice(&actual);
        Response { raw, body: actual }
    }

    fn ask(&mut self, request: &[u8], status: u16, body: &[u8]) -> Response {
        self.send(request);
        self.reply(status, body)
    }

    fn eof(&mut self) {
        assert_eq!(self.0.read(&mut [0]).expect("EOF, not a timeout"), 0);
    }

    fn finish(&mut self) {
        self.0.get_mut().shutdown(Shutdown::Write).unwrap();
        self.eof();
    }
}

const GET_A: &[u8] = b"GET /kv/a HTTP/1.1\r\n\r\n";
const GET_B: &[u8] = b"GET /kv/b HTTP/1.1\r\n\r\n";
const FIRST: &[u8] = br#"{"replace":0,"value":{"z":[true,"\u0061"],"z":-0}}"#;
// Independent JsonText known answer: decode the escape, retain member order,
// duplicate names and the integral spelling, and emit compact JSON.
const VALUE: &[u8] = br#"{"z":[true,"a"],"z":-0}"#;
const V1: &[u8] = br#"{"version":1}"#;
const V2: &[u8] = br#"{"version":2}"#;
const V3: &[u8] = br#"{"version":3}"#;
const GET_V1: &[u8] = br#"{"version":1,"value":{"z":[true,"a"],"z":-0}}"#;
const EMPTY: &[u8] = b"{}";

fn put(body: &[u8]) -> Vec<u8> {
    let mut wire = format!(
        "PUT /kv/a HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    wire.extend_from_slice(body);
    wire
}

/// MEASURED: response bodies and lengths over one socket at versions 1 to 3.
/// CLAIMED: versioned replacement preserves the catalog-rendered value, and
/// a fractional number value (SPEC-JSON-TEXT-FLOAT-BRIDGE AC-3) is accepted
/// and read back with its exact spelling.
/// GAP: the expected render bytes are known answers for these values; the
/// service stores `JsonText`, so the `2.5` row exercises the reader's grammar
/// and spelling retention, not a conversion to `JsonFloat`.
#[test]
fn versioned_round_trip() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(FIRST), 200, V1);
    let got = peer.ask(GET_A, 200, GET_V1);
    let prefix = b"{\"version\":1,\"value\":";
    assert_eq!(&got.body[prefix.len()..got.body.len() - 1], VALUE);
    peer.ask(&put(b"{\"value\":false,\"replace\":1}\t\r\n "), 200, V2);
    peer.ask(GET_A, 200, br#"{"version":2,"value":false}"#);
    peer.ask(&put(br#"{"replace":2,"value":2.5}"#), 200, V3);
    peer.ask(GET_A, 200, br#"{"version":3,"value":2.5}"#);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// MEASURED: a 1024-octet PUT body and the exact JSON read back over the socket.
/// CLAIMED: the service stores and returns a 1000-octet string at the body cap.
/// GAP: this covers one ASCII value and the initial version, not every encoding.
#[test]
fn put_one_kib_body_and_read_back() {
    let mut run = Run::start();
    let mut peer = run.client();
    let prefix = r#"{"replace":0,"value":""#;
    let suffix = r#""}"#;
    let value: String = ('0'..='9')
        .cycle()
        .take(1024 - prefix.len() - suffix.len())
        .collect();
    let body = format!("{prefix}{value}{suffix}");
    // This debug PUT took 65 s from send to reply locally. Round twice that
    // up to a full minute; keep the ordinary watchdog for the GET and EOF.
    let put_reply_budget = Duration::from_secs(180);
    peer.0
        .get_ref()
        .set_read_timeout(Some(put_reply_budget))
        .unwrap();
    peer.ask(&put(body.as_bytes()), 200, V1);
    peer.0.get_ref().set_read_timeout(Some(IO)).unwrap();
    let expected = format!(r#"{{"version":1,"value":"{value}"}}"#);
    peer.ask(GET_A, 200, expected.as_bytes());
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// MEASURED: exact stale/trailing/wrong-shape refusals and unchanged GET wire.
/// A `replace` of `1.0` or `1e0` at current version 1 is 400, where a version
/// guard without the marker check would compare the spelling with `1` and
/// answer 409.
/// CLAIMED: these refusals do not replace the entry or increment its version,
/// and a fractional or exponent version is a bad request, not a stale one.
/// GAP: a GET observes externally visible state for the exercised key only.
#[test]
fn rejected_writes_leave_existing_value_unchanged() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(FIRST), 200, V1);
    let before = peer.ask(GET_A, 200, GET_V1).raw;
    peer.ask(&put(br#"{"replace":0,"value":true}"#), 409, V1);
    assert_eq!(peer.ask(GET_A, 200, GET_V1).raw, before);
    for invalid in [
        br#"{"replace":1,"value":true} []"#.as_slice(),
        br#"{"replace":1,"value":true,"value":false}"#,
        br#"{"replace":-1,"value":true}"#,
        br#"{"replace":1.0,"value":true}"#,
        br#"{"replace":1e0,"value":true}"#,
    ] {
        peer.ask(&put(invalid), 400, EMPTY);
        assert_eq!(peer.ask(GET_A, 200, GET_V1).raw, before);
    }
    peer.ask(GET_B, 404, EMPTY);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// MEASURED: split writes, one pipelined write, ordered replies and EOFs.
/// CLAIMED: incomplete and refused input is local to its connection.
/// GAP: sends are observed, not individual kernel receive chunk boundaries.
#[test]
fn split_pipeline_and_head_refusal_isolate_connections() {
    let mut run = Run::start();
    let mut a = run.client();
    a.ask(&put(FIRST), 200, V1);
    let mut b = run.client();
    let before = b.ask(GET_A, 200, GET_V1).raw;
    a.send(b"GET /kv/a HTTP/1.1\r\n\r");
    b.ask(GET_B, 404, EMPTY);
    a.ask(b"\n", 200, GET_V1);
    let pipeline = [GET_B, GET_A].concat();
    assert_eq!(a.0.get_mut().write(&pipeline).unwrap(), pipeline.len());
    a.reply(404, EMPTY);
    a.reply(200, GET_V1);
    a.finish(); // no extra split or pipeline response

    let mut c = run.client();
    let mut long_head = b"GET /kv/a HTTP/1.1\r\nX-Long: ".to_vec();
    long_head.resize(129, b'x');
    c.ask(&long_head, 431, EMPTY);
    // The refusal closes C without a client half-close. Linux may reset if
    // the server closes with an unread byte beyond its head allowance.
    match c.0.read(&mut [0]) {
        Ok(0) => (),
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => (),
        other => panic!("expected closure after exactly one refusal, got {other:?}"),
    }
    assert_eq!(b.ask(GET_A, 200, GET_V1).raw, before);
    b.finish();
    run.stop(libc::SIGTERM);
}
