//! Interpreter witness for §76. HTTP status and payload are compatibility
//! vectors; reply ordering and peer isolation are durable invariants.
#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread;
use std::time::{Duration, Instant};

use ken_elaborator::ElabEnv;
use ken_kernel::{Decl, PrimReduction};
use tempfile::TempDir;

#[path = "support/stopped_program.rs"]
mod stopped_program;

// The debug process reached `serving` in 83–117 s locally. Use the KV
// witness's 360 s startup watchdog for loaded runners, separate from wire I/O.
const START: Duration = Duration::from_secs(360);
const IO: Duration = Duration::from_secs(30);

struct Run {
    child: Child,
    reaped: bool,
    addr: SocketAddr,
    _fixture: TempDir,
    logs: PathBuf,
}

impl Run {
    fn start(fixture: TempDir) -> Self {
        let root = fixture.path().join("root");
        let logs = fixture.path().join("stderr");
        let stdout = fixture.path().join("stdout");
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/file_service/file_service.ken");
        // Let the OS pick an ephemeral loopback port; release the reservation
        // before the child binds. A lost bind is a startup failure, not a pass.
        let reservation = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let addr = reservation.local_addr().unwrap();
        let port = addr.port().to_string();
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg("run")
            .arg(source)
            .arg("--")
            .arg(port)
            .current_dir(root)
            .process_group(0)
            .env_remove("RUST_MIN_STACK")
            .stdin(Stdio::null())
            .stdout(File::create(&stdout).unwrap())
            .stderr(File::create(&logs).unwrap());
        // SAFETY: change only the forked child's signal posture with
        // async-signal-safe calls before exec.
        unsafe {
            command.pre_exec(|| {
                if libc::signal(libc::SIGTERM, libc::SIG_DFL) == libc::SIG_ERR {
                    return Err(io::Error::last_os_error());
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
        drop(reservation);
        let now = Instant::now();
        let run = Self {
            child: command.spawn().expect("spawn file_service"),
            reaped: false,
            addr,
            _fixture: fixture,
            logs,
        };
        while !fs::read_to_string(&stdout)
            .unwrap()
            .lines()
            .any(|line| line == "serving")
        {
            assert!(!run.exited(), "before serving: {}", run.log());
            assert!(now.elapsed() < START, "no serving handshake: {}", run.log());
            thread::sleep(Duration::from_millis(20));
        }
        eprintln!(
            "file_service readiness: {:?} (watchdog {START:?})",
            now.elapsed()
        );
        run
    }

    fn exited(&self) -> bool {
        // SAFETY: observe our child without reaping it, so Drop's process
        // group kill cannot hit a recycled pid.
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            let rc = libc::waitid(
                libc::P_PID,
                self.child.id(),
                &mut info,
                libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
            );
            if rc != 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                return false;
            }
            assert_eq!(rc, 0, "waitid: {}", io::Error::last_os_error());
            info.si_pid() != 0
        }
    }

    fn log(&self) -> String {
        fs::read_to_string(&self.logs).unwrap()
    }

    fn connect(&self) -> BufReader<TcpStream> {
        let stream = TcpStream::connect_timeout(&self.addr, IO).unwrap();
        stream.set_read_timeout(Some(IO)).unwrap();
        stream.set_write_timeout(Some(IO)).unwrap();
        BufReader::new(stream)
    }

    fn stop(&mut self) {
        assert!(!self.exited(), "premature exit: {}", self.log());
        // SAFETY: the pid still belongs to our unreaped child.
        assert_eq!(
            unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) },
            0
        );
        let now = Instant::now();
        while !self.exited() {
            assert!(now.elapsed() < IO, "no shutdown: {}", self.log());
            thread::sleep(Duration::from_millis(20));
        }
        // Kill any unexpected surviving worker before reaping the group leader.
        self.kill_group();
        let status = self.child.wait().unwrap();
        self.reaped = true;
        assert!(status.success(), "shutdown {status}: {}", self.log());
    }

    fn kill_group(&self) {
        // SAFETY: the unreaped CLI was started in its own process group.
        unsafe { libc::kill(-(self.child.id() as i32), libc::SIGKILL) };
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        if !self.reaped {
            self.kill_group();
            let _ = self.child.wait();
        }
    }
}

fn send(peer: &mut BufReader<TcpStream>, bytes: &[u8]) {
    peer.get_mut().write_all(bytes).unwrap();
}

fn reply(peer: &mut BufReader<TcpStream>, status: u16, expected: &[u8], sentinel: &[u8]) {
    let mut raw = Vec::new();
    let mut status_line = Vec::new();
    peer.read_until(b'\n', &mut status_line)
        .unwrap_or_else(|error| panic!("expected HTTP {status}: {error}"));
    let prefix = format!("HTTP/1.1 {status} ");
    assert!(
        status_line.starts_with(prefix.as_bytes()),
        "{status_line:?}"
    );
    assert!(status_line.ends_with(b"\r\n"));
    raw.extend(status_line);
    let mut length = None;
    loop {
        let mut line = Vec::new();
        assert_ne!(
            peer.read_until(b'\n', &mut line).unwrap(),
            0,
            "truncated head"
        );
        assert!(line.ends_with(b"\r\n"));
        raw.extend(&line);
        if line == b"\r\n" {
            break;
        }
        let line = std::str::from_utf8(&line).unwrap();
        let (name, value) = line.split_once(':').expect("HTTP field");
        if name.eq_ignore_ascii_case("content-length") {
            assert!(length
                .replace(value.trim().parse::<usize>().unwrap())
                .is_none());
        }
    }
    // The fixture supplies the length independently; never allocate from
    // the implementation's advertised length.
    assert_eq!(length, Some(expected.len()));
    let mut payload = vec![0; expected.len()];
    peer.read_exact(&mut payload).unwrap();
    assert_eq!(payload, expected);
    raw.extend(payload);
    assert!(!raw.windows(sentinel.len()).any(|window| window == sentinel));
}

/// Hold `peer` inside its idle allowance while other peers are served. Each
/// exchange is a 404 on a missing file followed by a HEARTBEAT pause, well
/// under the 2 s allowance. While a request is outstanding the peer holds
/// unread octets, so a boundary reports it ready and the sweep exempts it;
/// after its reply it is silent for at most HEARTBEAT. Its silence therefore
/// never depends on how long another peer's dispatch takes in this build.
const HEARTBEAT: Duration = Duration::from_millis(250);

fn heartbeat(
    mut peer: BufReader<TcpStream>,
    sentinel: &'static [u8],
) -> (
    Arc<AtomicBool>,
    thread::JoinHandle<(BufReader<TcpStream>, usize, Duration)>,
) {
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = Arc::clone(&stop);
    let worker = thread::spawn(move || {
        let (mut exchanges, mut longest) = (0, Duration::ZERO);
        while !stopped.load(Ordering::SeqCst) {
            let started = Instant::now();
            send(&mut peer, b"GET /files/missing HTTP/1.1\r\n\r\n");
            reply(&mut peer, 404, b"", sentinel);
            longest = longest.max(started.elapsed());
            exchanges += 1;
            thread::sleep(HEARTBEAT);
        }
        (peer, exchanges, longest)
    });
    (stop, worker)
}

/// MEASURED: exact replies across a split, a pipeline, path refusals, and
/// a framing refusal with another already-used connection still open; then
/// on that connection `PUT /files/blob` and `GET /other/blob` answer 400 and
/// `GET /files/blob` still serves the file.
/// CLAIMED: §76 framing, file bytes, and per-peer isolation on this client.
/// GAP: TCP writes do not reveal the shell's receive boundaries; the
/// separate AC-4 checked proof mutation targets the continuation directly.
/// GAP: the heartbeat keeps b inside the allowance, so this row does not
/// observe b's idle expiry; AC-1 rows own expiry.
#[test]
fn file_bytes_relative_paths_and_peer_lifetime() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    let blob = b"exact bytes\x00\xff\x80\r\n";
    let sentinel = b"unservable sibling sentinel";
    fs::create_dir(&root).unwrap();
    fs::write(root.join("blob"), blob).unwrap();
    fs::write(fixture.path().join("outside"), sentinel).unwrap();
    let absolute = format!(
        "GET /files/{} HTTP/1.1\r\n\r\n",
        fixture.path().join("outside").display()
    );
    let mut run = Run::start(fixture);
    let mut a = run.connect();
    let mut b = run.connect();
    send(&mut a, b"GET /files/blob HTTP/1.1\r\n\r");
    send(&mut b, b"GET /files/missing HTTP/1.1\r\n\r\n");
    reply(&mut b, 404, b"", sentinel); // b is accepted before the refusal on a
    let (stop, held) = heartbeat(b, sentinel);
    send(&mut a, b"\nGET /files/../outside HTTP/1.1\r\n\r\n");
    reply(&mut a, 200, blob, sentinel);
    reply(&mut a, 400, b"", sentinel);
    send(&mut a, absolute.as_bytes());
    reply(&mut a, 400, b"", sentinel);
    send(
        &mut a,
        b"GET /files/blob HTTP/1.1\r\nContent-Length: 1\r\n\r\nx",
    );
    reply(&mut a, 413, b"", sentinel);
    match a.read(&mut [0]) {
        Ok(0) => (),
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => (),
        other => panic!("only a must close after the refusal; got {other:?}"),
    }
    stop.store(true, Ordering::SeqCst);
    let (mut b, exchanges, longest) = held.join().expect("b must stay served while a is refused");
    eprintln!("file surviving peer: {exchanges} heartbeat exchanges, longest wait {longest:?}");
    send(&mut b, b"GET /files/blob HTTP/1.1\r\n\r\n");
    reply(&mut b, 200, blob, sentinel);
    // Spec 75 §2.3: a wrong method on a routed path and an unknown path are
    // both refused by the application as BadRequest.
    send(&mut b, b"PUT /files/blob HTTP/1.1\r\n\r\n");
    reply(&mut b, 400, b"", sentinel);
    send(&mut b, b"GET /other/blob HTTP/1.1\r\n\r\n");
    reply(&mut b, 400, b"", sentinel);
    send(&mut b, b"GET /files/blob HTTP/1.1\r\n\r\n");
    reply(&mut b, 200, blob, sentinel);
    run.stop();
}

fn success_head(body_len: usize) -> String {
    format!("HTTP/1.1 200 \r\nContent-Length: {body_len}\r\n\r\n")
}

fn serves_sized_reply(body_len: usize, whole_len: Option<usize>) {
    let started = Instant::now();
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    fs::create_dir(&root).unwrap();
    // The period does not divide 2048, so a repeat of the first chunk
    // cannot look like the correct second chunk.
    let body: Vec<_> = (0..body_len).map(|i| (i % 251) as u8).collect();
    fs::write(root.join("blob"), &body).unwrap();
    let mut expected = success_head(body_len).into_bytes();
    expected.extend(body);
    if let Some(whole_len) = whole_len {
        assert_eq!(expected.len(), whole_len, "whole-reply fixture length");
    } else {
        assert!(expected.len() > 2 * 2048, "three-buffer fixture");
    }

    let mut run = Run::start(fixture);
    let mut peer = run.connect();
    let sent = Instant::now();
    send(&mut peer, b"GET /files/blob HTTP/1.1\r\n\r\n");
    let mut received = Vec::new();
    (&mut peer)
        .take(expected.len() as u64)
        .read_to_end(&mut received)
        .expect("read file-service reply");
    assert_eq!(received.len(), expected.len(), "whole reply length");
    let first_mismatch = received
        .iter()
        .zip(&expected)
        .position(|(got, want)| got != want);
    assert_eq!(first_mismatch, None, "whole reply byte equality");
    eprintln!(
        "{} reply octets: {:?} (per-read watchdog {IO:?})",
        received.len(),
        sent.elapsed()
    );

    // The next response must start immediately after the expected bytes:
    // a trailing duplicate chunk must not go unnoticed by the bounded read.
    send(&mut peer, b"GET /files/missing HTTP/1.1\r\n\r\n");
    reply(&mut peer, 404, b"", b"unservable sentinel");
    run.stop();
    eprintln!(
        "sized file-service row: {:?} (startup {START:?}; I/O and shutdown {IO:?} watchdogs)",
        started.elapsed()
    );
}

/// MEASURED: full 200 wire bytes and the next response on the same peer.
/// CLAIMED: byte-exact replies at/across the send-buffer boundary (durable
/// invariant; HTTP wire syntax is a compatibility vector).
/// GAP: these sockets do not force a short write or observe send call sizes.
#[test]
fn file_reply_spans_three_send_buffers() {
    serves_sized_reply(5000, None);
}

#[test]
fn file_reply_fills_one_send_buffer() {
    serves_sized_reply(2048 - success_head(2000).len(), Some(2048));
}

#[test]
fn file_reply_exceeds_one_send_buffer_by_one_octet() {
    serves_sized_reply(2049 - success_head(2000).len(), Some(2049));
}

/// SOURCE: §76.1.3; RT-INTERP-CONSTANT-STACK-RECURSION AC-1.
/// MEASURED: exact 200 wire bytes for a 65536-octet file, then an independent
/// connection to the same child gets a 404 (HTTP bytes are a compatibility
/// vector). CLAIMED: a large reply does not abort the service (durable).
/// GAP: this size and successful-send path do not cover forced short writes
/// or bound stack use for arbitrarily many chunks.
#[test]
fn file_reply_64_kib_leaves_service_running() {
    // Only the first reply's I/O watchdog is larger; the service's idle
    // allowance and all existing rows' limits are unchanged.
    const LARGE_IO: Duration = Duration::from_secs(360);
    let started = Instant::now();
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    fs::create_dir(&root).unwrap();
    let body: Vec<u8> = (0..65536).map(|i| (i % 251) as u8).collect();
    fs::write(root.join("blob"), &body).unwrap();
    let mut expected = success_head(body.len()).into_bytes();
    expected.extend(&body);

    let mut run = Run::start(fixture);
    let mut first = run.connect();
    first.get_ref().set_read_timeout(Some(LARGE_IO)).unwrap();
    let sent = Instant::now();
    send(&mut first, b"GET /files/blob HTTP/1.1\r\n\r\n");
    let mut received = Vec::new();
    let read = first.take(expected.len() as u64).read_to_end(&mut received);
    if read.is_err() || received.len() != expected.len() {
        // The worker can close the socket just before its supervisor logs
        // the exit diagnostic. Give that diagnostic time to reach stderr.
        let limit = Instant::now() + Duration::from_secs(2);
        while !run.exited() && Instant::now() < limit {
            thread::sleep(Duration::from_millis(20));
        }
        panic!(
            "large HTTP reply: {read:?}, {} of {} octets after {:?}: {}",
            received.len(),
            expected.len(),
            sent.elapsed(),
            run.log()
        );
    }
    let first_mismatch = received.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!(first_mismatch, None, "whole reply byte equality");
    eprintln!(
        "{} reply octets: {:?} (per-read watchdog {LARGE_IO:?})",
        received.len(),
        sent.elapsed()
    );

    let mut second = run.connect();
    let next = Instant::now();
    send(&mut second, b"GET /files/missing HTTP/1.1\r\n\r\n");
    reply(&mut second, 404, b"", b"unservable sentinel");
    eprintln!(
        "second peer's 404: {:?} (per-read watchdog {IO:?})",
        next.elapsed()
    );
    run.stop();
    eprintln!("64 KiB file row: {:?}", started.elapsed());
}

// The production example chooses two seconds. The extra time is for host
// dispatch and scheduling on a shared runner, not part of the allowance.
const IDLE_ALLOWANCE: Duration = Duration::from_secs(2);
const IDLE_CLOSE_BOUND: Duration = IDLE_ALLOWANCE.saturating_add(Duration::from_secs(4));
const IDLE_READ_WATCHDOG: Duration = Duration::from_secs(8);
const IDLE_PART_GAP: Duration = Duration::from_millis(900);
const IDLE_PRE_WRITE: Duration = Duration::from_millis(1500);

fn idle_fixture() -> Run {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().join("root");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("empty"), b"").unwrap();
    Run::start(fixture)
}

/// MEASURED: a second peer's 200 while the partial peer is still open, then
/// EOF without any bytes on the partial peer, then a new peer's 200.
/// CLAIMED (durable invariant): idle close is local and has no refusal reply.
/// GAP: times are client-observed, not timestamps of individual shell reads.
#[test]
fn partial_head_expires_without_closing_the_service() {
    let mut run = idle_fixture();
    let mut partial = run.connect();
    partial
        .get_ref()
        .set_read_timeout(Some(IDLE_READ_WATCHDOG))
        .unwrap();
    let first = Instant::now();
    send(&mut partial, b"GET /files/empty HTTP/1.1\r\n\r");

    let mut second = run.connect();
    send(&mut second, b"GET /files/empty HTTP/1.1\r\n\r\n");
    reply(&mut second, 200, b"", b"unservable sentinel");
    partial.get_ref().set_nonblocking(true).unwrap();
    let still_open = partial.get_ref().peek(&mut [0]);
    partial.get_ref().set_nonblocking(false).unwrap();
    assert!(
        matches!(still_open, Err(error) if error.kind() == io::ErrorKind::WouldBlock),
        "the partial peer must still be open without a reply after the second peer's 200"
    );
    eprintln!("second peer's 200 at {:?}", first.elapsed());
    drop(second);

    assert_eq!(
        partial
            .read(&mut [0])
            .expect("idle partial peer must reach EOF, not a read timeout"),
        0,
        "idle close must not send a reply"
    );
    let close = first.elapsed();
    eprintln!(
        "idle EOF {close:?} (bound {IDLE_CLOSE_BOUND:?}, read watchdog {IDLE_READ_WATCHDOG:?})"
    );
    assert!(close <= IDLE_CLOSE_BOUND, "late idle EOF: {close:?}");

    let mut third = run.connect();
    send(&mut third, b"GET /files/empty HTTP/1.1\r\n\r\n");
    reply(&mut third, 200, b"", b"unservable sentinel");
    run.stop();
}

/// MEASURED: spaced write gaps below the allowance, total span above it,
/// followed by the completed request's 200 (wire syntax is a compatibility
/// vector). CLAIMED (durable invariant): new octets extend the idle deadline.
/// GAP: survival is latency-conditional; an accept-only mutant passes when the
/// shell's per-piece dispatch exceeds the gap. The mutation is carried by
/// idle_close_counts_from_the_last_receipt.
#[test]
fn partial_reads_refresh_the_idle_deadline() {
    let mut run = idle_fixture();
    let mut peer = run.connect();
    let first = Instant::now();
    let mut previous = first;
    send(&mut peer, b"GET /files/");
    for (idx, piece) in [b"empty ".as_slice(), b"HTTP/1.1\r\n", b"\r\n"]
        .into_iter()
        .enumerate()
    {
        thread::sleep(IDLE_PART_GAP);
        let sent_at = Instant::now();
        let gap = sent_at.duration_since(previous);
        assert!(
            gap < IDLE_ALLOWANCE,
            "fixture gap {gap:?} exceeds allowance"
        );
        // A closed peer can fail at the socket write as well as the read.
        // On Linux the first post-FIN write normally succeeds; still report
        // the exact observation if it fails instead of hiding it.
        peer.get_mut()
            .write_all(piece)
            .unwrap_or_else(|error| panic!("write piece {idx}: {error}"));
        previous = sent_at;
    }
    let span = previous.duration_since(first);
    assert!(
        span > IDLE_ALLOWANCE,
        "fixture span {span:?} must exceed allowance"
    );
    let mut status_line = Vec::new();
    let received = peer.read_until(b'\n', &mut status_line);
    assert_eq!(
        (received.ok(), status_line.as_slice()),
        (
            Some(b"HTTP/1.1 200 \r\n".len()),
            b"HTTP/1.1 200 \r\n".as_slice()
        ),
        "spaced partial reads must keep this peer for the completed request's HTTP 200"
    );
    let mut rest = [0; b"Content-Length: 0\r\n\r\n".len()];
    peer.read_exact(&mut rest).unwrap();
    assert_eq!(&rest, b"Content-Length: 0\r\n\r\n");
    eprintln!(
        "spaced writes {span:?}; reply after {:?} (per-read watchdog {IO:?})",
        previous.elapsed()
    );
    run.stop();
}

/// MEASURED: a peer silent for IDLE_PRE_WRITE after connect, then one partial
/// head, reads EOF no earlier than the allowance after that write began.
/// CLAIMED (durable invariant): the idle deadline counts from the last
/// receipt, never from accept. The bound is one-sided: the receipt is stamped
/// after the read, so host slowness only delays the close.
/// GAP: an accept-only mutant is caught only while the shell's dispatch of the
/// partial piece is shorter than the allowance; times are client-observed.
#[test]
fn idle_close_counts_from_the_last_receipt() {
    let mut run = idle_fixture();
    let mut peer = run.connect();
    peer.get_ref().set_read_timeout(Some(IO)).unwrap();
    thread::sleep(IDLE_PRE_WRITE);
    let written = Instant::now();
    send(&mut peer, b"GET /files/");
    let received = peer.read(&mut [0]);
    let close = written.elapsed();
    eprintln!(
        "idle EOF {close:?} after the partial write (allowance {IDLE_ALLOWANCE:?}, read watchdog {IO:?})"
    );
    assert_eq!(
        received.ok(),
        Some(0),
        "partial peer must reach EOF without a reply"
    );
    assert!(
        close >= IDLE_ALLOWANCE,
        "idle EOF {close:?} after the last write is earlier than the allowance"
    );
    run.stop();
}

/// CAT-SERVICE-GOES-ON-AFTER-A-STOP AC-1 and AC-2, on `Application.Service.Lifecycle`. Durable
/// invariant. MEASURED: a peer with a partial request, silent while the service is stopped for
/// longer than the allowance, reads EOF after that within the bound of the rows above. A new
/// peer is answered, and TERM ends the service with 0 as always. CLAIMED: the service goes on
/// after Ctrl-Z and `fg`, and a stop keeps no idle peer. GAP: that the time of the stop counts
/// is measured on the wait itself, in `rt_await_readiness_after_a_stop`.
#[test]
fn a_stopped_service_serves_on_and_closes_the_idle_peer() {
    let mut run = idle_fixture();
    let mut partial = run.connect();
    partial
        .get_ref()
        .set_read_timeout(Some(IDLE_READ_WATCHDOG))
        .unwrap();
    send(&mut partial, b"GET /files/");
    stopped_program::stop_the_waiting(run.child.id());
    thread::sleep(IDLE_ALLOWANCE);
    assert!(
        !run.exited(),
        "the service has ended at the stop: {}",
        run.log()
    );
    let goes_on = Instant::now();
    stopped_program::go_on(run.child.id());
    let received = stopped_program::read_past_signals(&mut partial, &mut [0]);
    let close = goes_on.elapsed();
    eprintln!("idle EOF {close:?} after the stop (bound {IDLE_CLOSE_BOUND:?})");
    assert_eq!(
        received.ok(),
        Some(0),
        "the idle peer must reach EOF without a reply"
    );
    assert!(close <= IDLE_CLOSE_BOUND, "late idle EOF: {close:?}");
    let mut next = run.connect();
    send(&mut next, b"GET /files/empty HTTP/1.1\r\n\r\n");
    reply(&mut next, 200, b"", b"unservable sentinel");
    run.stop();
}

/// SOURCE: §76.1.2; RT-INTERP-CONSTANT-STACK-RECURSION AC-2.
/// MEASURED: exact bytes of the successful pure round-trip result, observed
/// through the console, on the default worker stack. CLAIMED: this 1 MiB wire
/// round-trips in order without stack exhaustion (durable invariant). GAP: a
/// finite default-stack run is not a stack bound; the n and 4n stated-stack
/// rows in ken-interp (`eval::stack_tests`) carry the length-independence.
#[test]
fn connection_round_trips_one_mib_of_octets() {
    // The interpreter evaluates this round trip at about 0.9 ms per octet in
    // a debug build, the same rate before and after the heap-continuation
    // change (2048 octets: 1.83 s before, 1.81 s after, in-process), and the
    // whole 1 MiB row took 1132 s locally. Three times that leaves room for a
    // slower shared runner; the row is a liveness bound, not a performance
    // claim.
    const DEADLINE: Duration = Duration::from_secs(3600);
    // The fixture doubles `bytes_encode PATTERN` DOUBLINGS times and prints
    // the round trip of the result. It lives in the repository because
    // `ken run` finds the catalog from the source file's own ancestors: a
    // program written to a temporary directory resolves no catalog at all
    // on a CI runner, and locally resolves whichever checkout encloses
    // TMPDIR, not this one.
    const PATTERN: &str = "a9-bC+De_0z?FG!x";
    const DOUBLINGS: u32 = 16;
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cat_connection_round_trip.ken");
    let temp = tempfile::tempdir().unwrap();
    let stdout = temp.path().join("stdout");
    let stderr = temp.path().join("stderr");
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(&source)
        .current_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .process_group(0)
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(File::create(&stdout).unwrap())
        .stderr(File::create(&stderr).unwrap())
        .spawn()
        .expect("spawn pure Connection witness");
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() >= DEADLINE {
            // SAFETY: this unreaped child leads its own process group.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            child.wait().unwrap();
            panic!(
                "Connection round trip exceeded {DEADLINE:?}: {}",
                fs::read_to_string(&stderr).unwrap()
            );
        }
        thread::sleep(Duration::from_millis(20));
    };
    eprintln!(
        "Connection round trip: {:?} (watchdog {DEADLINE:?})",
        started.elapsed()
    );
    assert!(
        status.success(),
        "Connection round trip {status}: {}",
        fs::read_to_string(&stderr).unwrap()
    );
    let mut expected = PATTERN.as_bytes().repeat(1 << DOUBLINGS);
    assert_eq!(expected.len(), 1024 * 1024);
    expected.push(b'\n');
    let actual = fs::read(stdout).unwrap();
    assert_eq!(actual.len(), expected.len(), "printed round-trip length");
    let first_mismatch = actual.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!(first_mismatch, None, "round-trip byte equality");
}

/// MEASURED: load both packages from real roots, with the providers already
/// present, then compare the exact trusted identities and the named bodies.
/// CLAIMED: checked contract laws and zero new trust at these load seams.
/// GAP: not a workspace census; only the named roots are observed.
#[test]
fn stream_service_laws_check_at_inherited_trust() {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Data.Collections.Derived",
        "Data.Collections.List",
        "Data.Numeric.Nat.Arithmetic",
        "Core.Classes.LawfulClasses",
        "Protocol.Encoding.Varint",
        "Data.Numeric.FixedWidth",
        "Data.Numeric.Nat.Order",
        "Protocol.Http1.Message",
        "Capability.Console.Text",
        "Capability.Net.Stream",
        "Capability.Process.Exit",
        "Capability.System.Buffer",
        "Capability.System.Readiness",
        "Capability.System.Resource",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("load {provider}: {error:?}"));
    }
    let trusted: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let before: BTreeSet<_> = env
        .env
        .declarations()
        .iter()
        .filter_map(|decl| match decl {
            Decl::Opaque { id, .. } | Decl::Primitive { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    for package in [
        "Application.Service.Connection",
        "Application.Service.Lifecycle",
    ] {
        env.elaborate_module_from_roots(&roots, package)
            .unwrap_or_else(|error| panic!("load {package}: {error:?}"));
        assert_eq!(
            env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
            trusted
        );
    }
    let after: BTreeSet<_> = env
        .env
        .declarations()
        .iter()
        .filter_map(|decl| match decl {
            Decl::Opaque { id, .. } | Decl::Primitive { id, .. } => Some(*id),
            _ => None,
        })
        .collect();
    assert!(before.is_subset(&after));
    for id in after.difference(&before) {
        // The loader materializes such values as primitive *literal cells*.
        // Require both that exact reduction tag and a registered payload;
        // opaque hypotheses and executable primitives fail closed.
        assert!(
            matches!(
                env.env.lookup(*id),
                Some(Decl::Primitive {
                    reduction: PrimReduction::Literal,
                    ..
                })
            ) && (env.num_values.contains_key(id) || env.env.checked_literal(*id).is_some()),
            "new unchecked declaration {id:?}: {:?}",
            env.env.lookup(*id)
        );
        eprintln!(
            "literal cell {id:?}: number {:?}, text {:?}",
            env.num_values.get(id),
            env.env.checked_literal(*id)
        );
    }
    for law in [
        "drain_fuel_adequate",
        "chunking",
        "pipelining",
        "replies_append",
        "refusal_closes",
        "incomplete_holds",
        "split_two_pipelined",
    ] {
        let name = format!("Application.Service.Connection.{law}");
        let id = env.globals[&name];
        assert!(
            matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{name}"
        );
    }
}

/// SOURCE: spec 75 §1.4 (`refusal_status`: `RefusedHeadTooLarge` is
/// `StatusHeaderFieldsTooLarge`, 431); APP-SERVICE-HTTP1-STATUS-REPLY AC-1.
/// MEASURED: the exact reply bytes to a 129-octet unfinished head against
/// the 128-octet head allowance, the refused peer's closure, and a second
/// peer's 404.
/// CLAIMED: file_service answers head exhaustion with 431 and an empty body,
/// and keeps serving (durable invariant; the reply bytes are a compatibility
/// vector).
/// GAP: one over-allowance size; the package rows own the mapping itself.
#[test]
fn head_over_allowance_answers_431() {
    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("root")).unwrap();
    let mut run = Run::start(fixture);
    let mut peer = run.connect();
    let mut head = b"GET /files/blob HTTP/1.1\r\nX-Long: ".to_vec();
    head.resize(129, b'x');
    send(&mut peer, &head);
    let expected = b"HTTP/1.1 431 \r\nContent-Length: 0\r\n\r\n";
    let mut raw = vec![0; expected.len()];
    peer.read_exact(&mut raw).expect("read the 431 reply");
    assert_eq!(raw, expected);
    match peer.read(&mut [0]) {
        Ok(0) => (),
        Err(error) if error.kind() == io::ErrorKind::ConnectionReset => (),
        other => panic!("expected closure after exactly one refusal, got {other:?}"),
    }
    let mut other = run.connect();
    send(&mut other, b"GET /files/missing HTTP/1.1\r\n\r\n");
    reply(&mut other, 404, b"", b"unused sentinel");
    run.stop();
}
