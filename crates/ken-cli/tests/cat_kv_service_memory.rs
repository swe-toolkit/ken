//! Socket and restart acceptance for the versioned KV example. Each row runs through the
//! interpreter. `the_native_service_passes_every_row` builds the service once and runs all
//! of them again on the native program.
#![cfg(target_os = "linux")]

use std::cell::RefCell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[path = "support/stopped_program.rs"]
mod stopped_program;

// `ken run` loads and checks the catalog before printing `serving`.
// Loading RecordLog and checking the replay laws took about 205 s to
// readiness with three local service starts. Round twice that sample up
// to a whole minute. This watchdog applies per start, not per test.
const START: Duration = Duration::from_secs(480);
// A restart also replays the log before `serving`. On one quiet local box,
// sequential runs of the nine-record row (7110 octets, the largest log any
// row restarts on) took 267-276 s against 171-178 s first readiness, about
// 1.55x. The two red CI runners reached first readiness in 296 s and 310 s,
// about 1.75x local, which puts this restart near 470-500 s, at START's
// bound. Replay grows about linearly, roughly 9-10 s per 790-octet record
// locally, so a row with a larger log needs its own measurement. Give a
// restart START's margin over its slowest observed first readiness
// (480/310, about 1.55x) on that 500 s estimate, rounded up to a whole
// minute. A hung restart still fails at this bound.
const RESTART: Duration = Duration::from_secs(780);
// Watchdogs fail the row; a timeout is never an EOF, reset, or reply.
const IO: Duration = Duration::from_secs(30);

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/kv_service/kv_service.ken")
}

thread_local! {
    /// The native service that [`Run::spawn`] starts on this thread. Without one it starts
    /// `ken run`.
    static NATIVE: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct Run {
    cli: Child,
    root: Arc<TempDir>,
    status: Option<ExitStatus>,
}

impl Run {
    fn spawn(root: Arc<TempDir>, size_limit: Option<libc::rlim_t>) -> Self {
        let socket = root.path().join("service.sock");
        let log_path = Path::new("writes.log");
        let mut command = match NATIVE.with_borrow(Clone::clone) {
            Some(service) => Command::new(service),
            None => {
                let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
                ken.args([Path::new("run"), &example(), Path::new("--")]);
                ken
            }
        };
        command
            .args([&socket, log_path])
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK")
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(File::create(root.path().join("stdout")).unwrap())
            .stderr(File::create(root.path().join("stderr")).unwrap());
        // SAFETY: Only the forked CLI's launch posture is changed, using
        // async-signal-safe calls before it execs. The test runner is untouched.
        unsafe {
            command.pre_exec(move || {
                if let Some(limit) = size_limit {
                    let cap = libc::rlimit {
                        rlim_cur: limit,
                        rlim_max: limit,
                    };
                    if libc::signal(libc::SIGXFSZ, libc::SIG_IGN) == libc::SIG_ERR
                        || libc::setrlimit(libc::RLIMIT_FSIZE, &cap) != 0
                    {
                        return Err(io::Error::last_os_error());
                    }
                }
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

    fn data(&self) -> PathBuf {
        self.root.path().join("writes.log")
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
        Self::start_in(Arc::new(tempfile::tempdir_in("/tmp").unwrap()), None)
    }

    fn start_in(root: Arc<TempDir>, size_limit: Option<libc::rlim_t>) -> Self {
        Self::start_within(root, size_limit, START)
    }

    fn start_within(
        root: Arc<TempDir>,
        size_limit: Option<libc::rlim_t>,
        watchdog: Duration,
    ) -> Self {
        let start = Instant::now();
        let mut run = Self::spawn(root, size_limit);
        let deadline = start + watchdog;
        while !run.log("stdout").lines().any(|line| line == "serving") {
            assert!(
                run.try_wait().is_none() && Instant::now() < deadline,
                "no serving handshake: {:?}; {}",
                run.status,
                run.log("stderr")
            );
            thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "kv_service readiness: {:?} (watchdog {watchdog:?})",
            start.elapsed()
        );
        run
    }

    fn restart(self) -> Self {
        let root = Arc::clone(&self.root);
        assert_eq!(self.status.and_then(|status| status.code()), Some(0));
        let socket = self.socket();
        drop(self);
        // Listener release closes the fd, not the pathname. The test owns
        // this private directory; preserve the log but free the socket name.
        match fs::remove_file(socket) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => panic!("remove the stopped service's socket: {e}"),
        }
        Self::start_within(root, None, RESTART)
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
        let received = stopped_program::read_past_signals(&mut self.0, &mut [0]);
        assert_eq!(received.expect("EOF, not a timeout"), 0);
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
    put_to("/kv/a", body)
}

fn put_to(path: &str, body: &[u8]) -> Vec<u8> {
    let mut wire = format!(
        "PUT {path} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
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
    let sent = Instant::now();
    peer.ask(&put(body.as_bytes()), 200, V1);
    eprintln!(
        "1 KiB PUT reply: {:?} (watchdog {put_reply_budget:?})",
        sent.elapsed()
    );
    peer.0.get_ref().set_read_timeout(Some(IO)).unwrap();
    // Wait half the idle allowance after the long PUT dispatch before GET.
    thread::sleep(Duration::from_secs(1));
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
    let log_before = fs::read(run.data()).unwrap();
    assert!(
        !log_before.is_empty(),
        "acknowledged control must change the log"
    );
    peer.ask(&put(br#"{"replace":0,"value":true}"#), 409, V1);
    assert_eq!(
        fs::read(run.data()).unwrap(),
        log_before,
        "stale PUT appended"
    );
    assert_eq!(peer.ask(GET_A, 200, GET_V1).raw, before);
    for invalid in [
        br#"{"replace":1,"value":true} []"#.as_slice(),
        br#"{"replace":1,"value":true,"value":false}"#,
        br#"{"replace":-1,"value":true}"#,
        br#"{"replace":1.0,"value":true}"#,
        br#"{"replace":1e0,"value":true}"#,
    ] {
        peer.ask(&put(invalid), 400, EMPTY);
        assert_eq!(
            fs::read(run.data()).unwrap(),
            log_before,
            "malformed PUT appended"
        );
        assert_eq!(peer.ask(GET_A, 200, GET_V1).raw, before);
    }
    peer.ask(&put_to("/outside", FIRST), 404, EMPTY);
    assert_eq!(
        fs::read(run.data()).unwrap(),
        log_before,
        "route miss appended"
    );
    peer.ask(GET_B, 404, EMPTY);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// SOURCE: spec 71 §4.4, the kv_service client boundary (`replace` required
/// with ShapeNatural, then `value` required with ShapeAny; every decoder
/// refusal is BadRequest); SPEC-DATA-JSON-BODY-DECODE AC-2.
/// PROMISE CLASS: normative compatibility vector for the 400 status and empty
/// JSON body; durable invariant for the unchanged log and missing keys.
/// MEASURED: on a fresh service, PUTs of `{"replace":0}` (MemberMissing
/// value), `{"replace":0,"value":2,"extra":3}` (MemberUndeclared extra),
/// `{"replace":-1,"value":2}` (MemberWrongShape replace) and
/// `{"replace":0,"value":2}x` (BodyTrailing), each to its own fresh key,
/// answer 400 with `{}`, leave the log empty and the key missing. The
/// control `{"replace":0,"value":2}` to another fresh key then answers 200.
/// CLAIMED: the service refuses through the decoder before any write, and
/// version 0 on a fresh key is otherwise accepted, so each refusal is the
/// decoder's. An undeclared member is refused rather than ignored.
/// THE GAP: the socket shows only the status; the named refusal for each body
/// is observed by the cat_serialization_json_members kv rows.
#[test]
fn decoder_refusals_answer_bad_request() {
    let mut run = Run::start();
    let mut peer = run.client();
    for (path, body) in [
        ("/kv/m", &br#"{"replace":0}"#[..]),
        ("/kv/u", br#"{"replace":0,"value":2,"extra":3}"#),
        ("/kv/w", br#"{"replace":-1,"value":2}"#),
        ("/kv/t", br#"{"replace":0,"value":2}x"#),
    ] {
        peer.ask(&put_to(path, body), 400, EMPTY);
        assert!(
            fs::read(run.data()).map_or(true, |log| log.is_empty()),
            "refused PUT to {path} appended"
        );
        peer.ask(
            format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes(),
            404,
            EMPTY,
        );
    }
    peer.ask(&put_to("/kv/c", br#"{"replace":0,"value":2}"#), 200, V1);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// SOURCE: spec 75 §2.3, the kv_service row; frame SPEC-PROTOCOL-HTTP1-ROUTING
/// AC-2 (`DELETE /kv/a` reports method-not-allowed from the package, and the
/// application chooses the status).
/// PROMISE CLASS: normative compatibility vector for the statuses and empty
/// JSON body (§2.3 fixes BadRequest and Missing for these requests); durable
/// invariant for the unchanged stored value.
/// MEASURED: with key `a` stored, `DELETE /kv/a` and `POST /kv/a` answer 400;
/// `DELETE /kv/`, `DELETE /kv/a?x` and `DELETE /kv/a#x` answer 404, as do
/// `GET /kv/` and `GET /other/a`; the stored value reads back unchanged.
/// CLAIMED: a wrong method on a valid key is BadRequest, while an unknown
/// path or a key the service refuses is Missing whatever the method.
/// GAP: the lookup answer itself (NotAllowed against NoRoute) is observed by
/// the cat_protocol_http1_route package test; here only the status is seen.
#[test]
fn routing_refusals_keep_the_status_policy() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(FIRST), 200, V1);
    let before = peer.ask(GET_A, 200, GET_V1).raw;
    for (request, status) in [
        (&b"DELETE /kv/a HTTP/1.1\r\n\r\n"[..], 400),
        (b"POST /kv/a HTTP/1.1\r\n\r\n", 400),
        (b"DELETE /kv/ HTTP/1.1\r\n\r\n", 404),
        (b"DELETE /kv/a?x HTTP/1.1\r\n\r\n", 404),
        (b"DELETE /kv/a#x HTTP/1.1\r\n\r\n", 404),
        (b"GET /kv/ HTTP/1.1\r\n\r\n", 404),
        (b"GET /other/a HTTP/1.1\r\n\r\n", 404),
    ] {
        peer.ask(request, status, EMPTY);
    }
    assert_eq!(peer.ask(GET_A, 200, GET_V1).raw, before);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// Hold `peer` inside its idle allowance while other peers are served; see
/// the file-service heartbeat. Key b is never written in the rows using it.
const HEARTBEAT: Duration = Duration::from_millis(250);

fn heartbeat(mut peer: Peer) -> (Arc<AtomicBool>, thread::JoinHandle<(Peer, usize, Duration)>) {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let worker = thread::spawn(move || {
        let (mut exchanges, mut longest) = (0, Duration::ZERO);
        while !stopped.load(Ordering::SeqCst) {
            let started = Instant::now();
            peer.ask(GET_B, 404, EMPTY);
            longest = longest.max(started.elapsed());
            exchanges += 1;
            thread::sleep(HEARTBEAT);
        }
        (peer, exchanges, longest)
    });
    (stop, worker)
}

/// MEASURED: split writes, one pipelined write, ordered replies and EOFs.
/// CLAIMED: incomplete and refused input is local to its connection.
/// GAP: sends are observed, not individual kernel receive chunk boundaries.
/// GAP: the heartbeat keeps b inside the allowance, so this row does not
/// observe b's idle expiry; AC-1 rows own expiry.
#[test]
fn split_pipeline_and_head_refusal_isolate_connections() {
    let mut run = Run::start();
    let mut a = run.client();
    a.ask(&put(FIRST), 200, V1);
    let mut b = run.client();
    let before = b.ask(GET_A, 200, GET_V1).raw;
    a.send(b"GET /kv/a HTTP/1.1\r\n\r");
    b.ask(GET_B, 404, EMPTY);
    let (stop, held) = heartbeat(b);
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
    stop.store(true, Ordering::SeqCst);
    let (mut b, exchanges, longest) = held
        .join()
        .expect("b must stay served while a and c are refused");
    eprintln!("KV surviving peer: {exchanges} heartbeat exchanges, longest wait {longest:?}");
    assert_eq!(b.ask(GET_A, 200, GET_V1).raw, before);
    b.finish();
    run.stop(libc::SIGTERM);
}

const PUT_TRUE: &[u8] = br#"{"replace":0,"value":true}"#;
/// MEASURED: EOF with no HTTP bytes on an idle Unix client, then exact GET on
/// a fresh client of the same process. CLAIMED (durable invariant): idle
/// close neither shuts down KV nor changes its live state. GAP: this observes
/// one key and client elapsed time, not server-side timestamps.
#[test]
fn partial_request_idle_close_preserves_kv_state() {
    let mut run = Run::start();
    let mut writer = run.client();
    writer.ask(&put(PUT_TRUE), 200, V1);
    writer.finish();

    // The KV example's allowance is 2 s; add 4 s for dispatch/scheduling.
    const BOUND: Duration = Duration::from_secs(6);
    const WATCHDOG: Duration = Duration::from_secs(8);
    let mut partial = run.client();
    partial
        .0
        .get_ref()
        .set_read_timeout(Some(WATCHDOG))
        .unwrap();
    let first = Instant::now();
    partial.send(b"GET /kv/a HTTP/1.1\r\n\r");
    assert_eq!(
        partial
            .0
            .read(&mut [0])
            .expect("idle KV peer must reach EOF, not a timeout"),
        0,
        "idle close must not send a reply"
    );
    let close = first.elapsed();
    eprintln!("KV idle EOF {close:?} (bound {BOUND:?}, read watchdog {WATCHDOG:?})");
    assert!(close <= BOUND, "late KV idle EOF: {close:?}");

    let mut next = run.client();
    next.ask(GET_A, 200, A_TRUE);
    next.finish();
    run.stop(libc::SIGTERM);
}

const PUT_NULL: &[u8] = br#"{"replace":0,"value":null}"#;
const REPLACE_FALSE: &[u8] = br#"{"replace":1,"value":false}"#;
const A_TRUE: &[u8] = br#"{"version":1,"value":true}"#;
const B_NULL: &[u8] = br#"{"version":1,"value":null}"#;

/// MEASURED: acknowledgements 1, 1, 2 and both keyed values after clean restart.
/// CLAIMED: acknowledged effects replay in write order, with per-key versions.
/// GAP: normal process restart on this filesystem, not power-loss simulation.
#[test]
fn acknowledged_writes_replay_at_their_versions() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(PUT_TRUE), 200, V1);
    peer.ask(&put_to("/kv/b", PUT_NULL), 200, V1);
    peer.ask(&put(REPLACE_FALSE), 200, V2);
    peer.finish();
    run.stop(libc::SIGTERM);

    let mut run = run.restart();
    let mut peer = run.client();
    peer.ask(GET_A, 200, br#"{"version":2,"value":false}"#);
    peer.ask(GET_B, 200, B_NULL);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// MEASURED: strict cut is removed; prefix bytes, values and versions survive;
/// a new write appends to that exact prefix and survives the second restart.
/// CLAIMED: restart discards a torn record and resumes at the valid offset.
/// GAP: the cut is a fixture for one record, not a real process crash.
#[test]
fn torn_tail_is_truncated_before_the_next_append() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(PUT_TRUE), 200, V1);
    peer.ask(&put_to("/kv/b", PUT_NULL), 200, V1);
    peer.finish();
    run.stop(libc::SIGTERM);

    // RecordLog frame of payload 01 61 followed by JSON `"torn"`;
    // body length 12 and little-endian CRC-32 D8512632. Omit the last octet.
    let third = b"\x0c\x32\x26\x51\xd8\x01a\"torn\"";
    let prefix = fs::read(run.data()).unwrap();
    assert!(!prefix.is_empty());
    let cut = &third[..third.len() - 1];
    OpenOptions::new()
        .append(true)
        .open(run.data())
        .unwrap()
        .write_all(cut)
        .unwrap();
    assert_eq!(
        fs::read(run.data()).unwrap(),
        [prefix.as_slice(), cut].concat()
    );

    let mut run = run.restart();
    assert_eq!(
        fs::read(run.data()).unwrap(),
        prefix,
        "not truncated at readiness"
    );
    let mut peer = run.client();
    peer.ask(GET_A, 200, A_TRUE);
    peer.ask(GET_B, 200, B_NULL);
    peer.ask(&put(REPLACE_FALSE), 200, V2);
    let appended = fs::read(run.data()).unwrap();
    assert!(appended.len() > prefix.len() && appended.starts_with(&prefix));
    peer.finish();
    run.stop(libc::SIGTERM);

    let mut run = run.restart();
    let mut peer = run.client();
    peer.ask(GET_A, 200, br#"{"version":2,"value":false}"#);
    peer.ask(GET_B, 200, B_NULL);
    assert_eq!(fs::read(run.data()).unwrap(), appended);
    peer.finish();
    run.stop(libc::SIGTERM);
}

// kv_service's `log_capacity`: one record's bound, and the fixed capacity of
// the startup read buffer.
const ONE_WINDOW: usize = 2048;

fn long_put(path: &str, replace: u8, first: char) -> (Vec<u8>, String) {
    let value: String = ('a'..='z')
        .cycle()
        .skip_while(|c| *c != first)
        .take(780)
        .collect();
    let body = format!(r#"{{"replace":{replace},"value":"{value}"}}"#);
    (put_to(path, body.as_bytes()), value)
}

/// SOURCE: APP-SYSTEM-IO-READ-RANGE-BEYOND-BUFFER AC-2 (Architect AC-0
/// evt_4h9eft1awhpcw: a fixed startup buffer reads a log of any length).
/// MEASURED: three acknowledged PUTs of 780-octet values (a, b, then a again)
/// write three records; the test repeats the service's own log three times,
/// so the log holds nine records and spans more than three 2048-octet windows.
/// After a clean restart GET returns `a` at version 6 with its last value and
/// `b` at version 3.
/// CLAIMED: restart reads a log longer than its fixed buffer one window at a
/// time and replays every record in order (durable invariant). A startup read
/// bounded by the first clamped remainder ends short and refuses to start;
/// one that dropped any record would report a lower version.
/// GAP: the repeated records are the service's own encoding, but six of the
/// nine were not acknowledged by this process; one log size is exercised.
#[test]
fn log_of_several_windows_replays_every_version() {
    let mut run = Run::start();
    let mut peer = run.client();
    // A 1 KiB debug PUT took 65 s from send to reply (see the 1 KiB row).
    let put_reply_budget = Duration::from_secs(180);
    peer.0
        .get_ref()
        .set_read_timeout(Some(put_reply_budget))
        .unwrap();
    let (first_a, _) = long_put("/kv/a", 0, 'a');
    let (first_b, b_value) = long_put("/kv/b", 0, 'b');
    let (second_a, a_value) = long_put("/kv/a", 1, 'c');
    for (request, version) in [(first_a, V1), (first_b, V1), (second_a, V2)] {
        let sent = Instant::now();
        peer.ask(&request, 200, version);
        eprintln!(
            "780-octet PUT reply: {:?} (watchdog {put_reply_budget:?})",
            sent.elapsed()
        );
    }
    peer.finish();
    run.stop(libc::SIGTERM);
    let acknowledged = fs::read(run.data()).unwrap();
    let repeated = acknowledged.repeat(3);
    assert!(
        repeated.len() > 3 * ONE_WINDOW,
        "log of {} octets spans at most three windows",
        repeated.len()
    );
    fs::write(run.data(), &repeated).unwrap();

    let mut run = run.restart();
    assert_eq!(
        fs::read(run.data()).unwrap(),
        repeated,
        "log changed at readiness"
    );
    let mut peer = run.client();
    peer.0
        .get_ref()
        .set_read_timeout(Some(put_reply_budget))
        .unwrap();
    let a = format!(r#"{{"version":6,"value":"{a_value}"}}"#);
    let b = format!(r#"{{"version":3,"value":"{b_value}"}}"#);
    peer.ask(GET_A, 200, a.as_bytes());
    peer.ask(GET_B, 200, b.as_bytes());
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// MEASURED: a real short-write-then-error refuses 500, GET still returns
/// the committed value, and a smaller PUT that would fit in the file limit
/// also refuses without modifying any log bytes. While latched, PUTs to
/// `/other/a` and `/kv/` also answer 500, and `DELETE /kv/a` still answers
/// 400.
/// CLAIMED: a live append failure latches writes off without changing memory;
/// the latch refuses every PUT before routing, and other methods still route.
/// GAP: exercises writeAll failure via Linux's per-process file-size limit;
/// sync failure shares the same return path but is not forced by this row.
#[test]
fn write_error_latches_put_without_another_append() {
    // Both payloads consist of a one-octet key frame prefix, one key octet,
    // and four JSON octets. The outer frame adds one octet and four CRC octets.
    let tiny_record_len = 1 + 4 + 1 + 1 + b"true".len();
    let limit = tiny_record_len + tiny_record_len;
    let root = Arc::new(tempfile::tempdir_in("/tmp").unwrap());
    let mut run = Run::start_in(root, Some(limit as libc::rlim_t));
    let mut peer = run.client();
    peer.ask(&put(PUT_TRUE), 200, V1);
    let committed = fs::read(run.data()).unwrap();
    assert_eq!(committed.len(), tiny_record_len);

    let long = br#"{"replace":1,"value":"longer than the remaining space"}"#;
    peer.ask(&put(long), 500, EMPTY);
    let partial = fs::read(run.data()).unwrap();
    assert_eq!(
        partial.len(),
        limit,
        "did not reach a short write before the error"
    );
    assert!(partial.starts_with(&committed));
    peer.ask(GET_A, 200, A_TRUE);

    peer.ask(&put_to("/kv/b", PUT_NULL), 500, EMPTY);
    peer.ask(&put_to("/other/a", PUT_NULL), 500, EMPTY);
    peer.ask(&put_to("/kv/", PUT_NULL), 500, EMPTY);
    peer.ask(b"DELETE /kv/a HTTP/1.1\r\n\r\n", 400, EMPTY);
    assert_eq!(
        fs::read(run.data()).unwrap(),
        partial,
        "latched PUT wrote bytes"
    );
    peer.ask(GET_A, 200, A_TRUE);
    peer.ask(GET_B, 404, EMPTY);
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// SOURCE: spec 75 §1.4 (`refusal_status`: `RefusedBodyTooLarge` is
/// `StatusContentTooLarge`, 413); APP-SERVICE-HTTP1-STATUS-REPLY AC-1.
/// MEASURED: the exact reply bytes to a PUT head declaring one octet more
/// than the 1024-octet body allowance, the refused peer's closure, and a
/// second peer's GET of the same key.
/// CLAIMED: kv_service answers a declared body over its allowance with 413
/// and the JSON `{}` body, without storing anything (durable invariant; the
/// reply bytes are a compatibility vector).
/// GAP: one over-allowance length; the package rows own the mapping itself.
#[test]
fn body_over_allowance_answers_413() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.send(b"PUT /kv/a HTTP/1.1\r\nContent-Length: 1025\r\n\r\n");
    let refused = peer.reply(413, EMPTY);
    assert_eq!(
        refused.raw,
        b"HTTP/1.1 413 \r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n{}"
    );
    match peer.0.read(&mut [0]) {
        Ok(0) => (),
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => (),
        other => panic!("expected closure after exactly one refusal, got {other:?}"),
    }
    let mut other = run.client();
    other.ask(GET_A, 404, EMPTY);
    other.finish();
    run.stop(libc::SIGTERM);
}

/// The service as a native program, with the profile that the example ships.
fn native_service(directory: &Path) -> PathBuf {
    let started = Instant::now();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(example())
        .arg(directory)
        .arg(example().with_file_name("native_profile.json"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{built:?}");
    eprintln!("kv_service native build: {:?}", started.elapsed());
    directory.join("ken-starter")
}

/// One record of the service's log: `value` written to `key`. The outer frame is a length
/// and the CRC-32 of the payload, least octet first; both lengths fit in one octet.
fn record(key: &str, value: u32) -> Vec<u8> {
    let mut payload = vec![u8::try_from(key.len()).unwrap()];
    payload.extend_from_slice(key.as_bytes());
    payload.extend_from_slice(value.to_string().as_bytes());
    let mut sum = !0_u32;
    for octet in &payload {
        sum ^= u32::from(*octet);
        for _ in 0..8 {
            sum = (sum >> 1) ^ (0xEDB8_8320 & (sum & 1).wrapping_neg());
        }
    }
    let mut wire = vec![u8::try_from(4 + payload.len()).unwrap()];
    assert!(wire[0] < 0x80, "a length of one octet");
    wire.extend_from_slice(&(!sum).to_le_bytes());
    wire.extend_from_slice(&payload);
    wire
}

/// The most memory that the running service has held, in KiB.
fn peak_memory(run: &Run) -> u64 {
    let status = fs::read_to_string(format!("/proc/{}/status", run.cli.id())).unwrap();
    let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    let peak = peak.expect("Linux states the peak").trim();
    peak.strip_suffix(" kB").unwrap().parse().unwrap()
}

/// SOURCE: APP-KV-SERVICE-RUNS-NATIVELY AC-2 (16,000 records in less than 1 GiB).
/// MEASURED: a service started on a log of 16,000 writes to as many keys says `serving`,
/// answers three of the keys with their values at version 1 and one that is not there with
/// 404, and has held less than 1 GiB.
/// CLAIMED: the shipped profile holds a start from a long log, and the replay reaches the
/// first write and the last.
/// GAP: the time of the start is not held here; a shared machine makes it vary.
fn starts_from_a_long_log() {
    let root = Arc::new(tempfile::tempdir_in("/tmp").unwrap());
    let log: Vec<u8> = (1..=16_000)
        .flat_map(|n| record(&format!("item-{n:06}"), n % 10))
        .collect();
    fs::write(root.path().join("writes.log"), &log).unwrap();
    let mut run = Run::start_in(root, None);
    assert_eq!(fs::read(run.data()).unwrap(), log, "the log was cut");
    let mut peer = run.client();
    for (key, value) in [("000001", 1), ("007777", 7), ("016000", 0)] {
        peer.ask(
            format!("GET /kv/item-{key} HTTP/1.1\r\n\r\n").as_bytes(),
            200,
            format!(r#"{{"version":1,"value":{value}}}"#).as_bytes(),
        );
    }
    peer.ask(b"GET /kv/item-016001 HTTP/1.1\r\n\r\n", 404, EMPTY);
    let peak = peak_memory(&run);
    eprintln!("kv_service native start from 16,000 records: peak {peak} KiB");
    assert!(peak < 1 << 20, "{peak} KiB");
    peer.finish();
    run.stop(libc::SIGTERM);
}

/// SOURCE: CAT-SERVICE-GOES-ON-AFTER-A-STOP AC-1, for a native service of
/// `Application.Service.Lifecycle`.
/// MEASURED: a write before two stops, its value read after them by a new connection, and exit
/// 0 for a TERM that comes during a third stop.
/// CLAIMED: the service goes on after Ctrl-Z and `fg` with what it holds.
/// GAP: `cat_file_service` runs the package under `ken run`; this service is stopped natively
/// only.
fn serves_on_after_a_stop() {
    let mut run = Run::start();
    let mut peer = run.client();
    peer.ask(&put(FIRST), 200, V1);
    peer.finish();
    for _ in 0..2 {
        stopped_program::stop_the_waiting(run.cli.id());
        stopped_program::go_on(run.cli.id());
    }
    let mut peer = run.client();
    peer.ask(GET_A, 200, GET_V1);
    peer.finish();
    stopped_program::stop_the_waiting(run.cli.id());
    // SAFETY: This pid is our unreaped direct child, not the test group.
    assert_eq!(unsafe { libc::kill(run.cli.id() as i32, libc::SIGTERM) }, 0);
    stopped_program::go_on(run.cli.id());
    assert_eq!(run.wait(IO).code(), Some(0), "{}", run.log("stderr"));
}

/// SOURCE: APP-KV-SERVICE-RUNS-NATIVELY AC-1 (the native service equals `ken run` on the
/// rows of the service) and AC-2. Durable invariant.
/// MEASURED: every row of this file that starts the service, on one native program.
/// CLAIMED: the native service answers, refuses, logs and restarts as `ken run` does.
/// GAP: those rows hold what each lane answers to the same requests, not every exchange.
/// The build is the costly part, so one test makes it and runs the rows in turn.
#[test]
fn the_native_service_passes_every_row() {
    let directory = tempfile::tempdir().unwrap();
    NATIVE.set(Some(native_service(directory.path())));
    macro_rules! run {
        ($($row:ident)*) => {$(
            eprintln!("native: {}", stringify!($row));
            $row();
        )*};
    }
    run! {
        versioned_round_trip
        put_one_kib_body_and_read_back
        rejected_writes_leave_existing_value_unchanged
        decoder_refusals_answer_bad_request
        routing_refusals_keep_the_status_policy
        split_pipeline_and_head_refusal_isolate_connections
        partial_request_idle_close_preserves_kv_state
        acknowledged_writes_replay_at_their_versions
        torn_tail_is_truncated_before_the_next_append
        log_of_several_windows_replays_every_version
        write_error_latches_put_without_another_append
        body_over_allowance_answers_413
        starts_from_a_long_log
        serves_on_after_a_stop
    }
}

/// The pure part of the service, with a `main` that replays a log of 100
/// different keys, in ascending order, through the service's own `replay`, and
/// prints the size and the depth of its store. The names `size` and `depth` of the
/// table tie the program to the package: with a list as the store it does not
/// build.
const ASCENDING_IMPORTS: &str = "
import Capability.Console.Text (write)

import Capability.Parsing.Numeric (render_decimal)

import Capability.Process.Exit (host_console)

import Data.Collections.OrderedTable (depth, size)

import Data.Numeric.Nat.Arithmetic (nat_to_int)
";
const ASCENDING_MAIN: &str = "
fn decimal (n : Int) : Bytes = bytes_encode (list_char_to_string (render_decimal n))

fn ascending (n : Nat) (last : Int) (after : List Wire) : List Wire =
  match n {
    Zero ↦ after;
    Suc before ↦
      let key = from_host (bytes_to_list (decimal last)) in
        ascending
          before
          (sub_int last (1 : Int))
          (Cons Wire (encode_write key (TextNumber key)) after)
  }

fn shape (replayed : Option Store) : Bytes =
  match replayed {
    None ↦ bytes_encode \"refused\";
    Some store ↦
      bytes_concat
        (decimal (nat_to_int (size Wire Entry key_order store)))
        (bytes_concat (bytes_encode \" \") (decimal (nat_to_int (depth Wire Entry key_order store))))
  }

const logged : List Wire = ascending (add n64 (add n32 n4)) (299 : Int) (Nil Wire)

proc main
      (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode
    visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    ExitCode
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stdout (shape (replay logged no_entries))))
    (λ_. host_pure FullAccess ExitCode ExitCode.Success)
";

/// Durable invariant (CAT-COLLECTIONS-BALANCED-MAP). MEASURED: the size and the
/// depth of the store after the service's own `replay` of 100 records whose
/// keys ascend. CLAIMED: a look-up in the store compares a number of keys that
/// grows with the logarithm of the table, also for keys that arrive in order;
/// a tree without its balance step has depth 100 here. THE GAP: the depth is
/// counted and not the comparisons, and a look-up makes one per level. What the
/// service does with its log and its socket is in the rows above.
#[test]
fn a_replay_of_ascending_keys_keeps_the_store_shallow() {
    let source = fs::read_to_string(example()).unwrap();
    // Everything before the first `proc`.
    let (pure, _) = source
        .split_once("\nproc ")
        .expect("the service has a `proc`");
    let (capabilities, rest) = pure.split_once('\n').unwrap();
    // `ken run` finds the catalog from the program's own ancestors.
    let work = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let program = work.path().join("ascending.ken");
    let text = format!("{capabilities}\n{ASCENDING_IMPORTS}{rest}\n{ASCENDING_MAIN}");
    fs::write(&program, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(&program)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let shape = String::from_utf8(output.stdout).unwrap();
    let (size, depth) = shape.split_once(' ').unwrap_or_else(|| panic!("{shape}"));
    assert_eq!(size, "100");
    // The bound that the package proves: 2^(depth / 2) <= size + 1.
    let depth: u32 = depth.parse().unwrap();
    assert!((7..=13).contains(&depth), "a depth of {depth} for 100 keys");
}
