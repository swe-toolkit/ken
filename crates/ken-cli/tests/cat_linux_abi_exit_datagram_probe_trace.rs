//! Interpreter R1–R4, plus the checked protocol and zero-delta trust gate.
//! Exactly one test: Resolve Table opens against this binary's process cwd.

#![cfg(target_os = "linux")]

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ken_cli::{run_program_effect_observation, SourceFormat};
use ken_elaborator::ElabEnv;
use ken_host::{
    CanonicalOutcomeV1::Success, CanonicalReplyV1 as Reply, CanonicalRequestV1 as Request,
    DatagramReceiptV1 as Receipt, EffectEvent, EffectObservation, HostOpV1 as Op,
    ReadinessInterestV1, ReadinessModeV1, ResourceBindingRole, ResourceKindV1, SocketAddressV1,
    WriteProgressV1,
};
use ken_interp::PosixHost;
use ken_kernel::{Decl, GlobalId};

const SERVER_IP: [u8; 4] = [127, 0, 0, 3];
const PROBE: &str = "Capability.Net.DatagramProbe";
// Architect AC-0 fixes the responder's stated in-process stack. Use the
// same fixed instrument for the client; do not inherit RUST_MIN_STACK.
const WORKER_STACK: usize = 8 * 1024 * 1024;
// Separate setup/elaboration bound, not the 3000 ms exchange contract.
const HANDSHAKE_BOUND: Duration = Duration::from_secs(60);
const CLIENT_BOUND: Duration = Duration::from_secs(65);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn package_root() -> PathBuf {
    repo().join("catalog/packages")
}

fn source() -> String {
    std::fs::read_to_string(repo().join("examples/datagram_probe/datagram_probe.ken")).unwrap()
}

struct Cwd(PathBuf);
impl Cwd {
    fn enter(root: &Path) -> Self {
        let original = std::env::current_dir().unwrap();
        std::env::set_current_dir(root).unwrap();
        Self(original)
    }
}
impl Drop for Cwd {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.0).unwrap();
    }
}

fn reserve_pair() -> SocketAddr {
    // Match the ephemeral UDP selection to a free TCP bind before dropping
    // either reservation. A collision retries selection, not app startup.
    for _ in 0..32 {
        let udp = UdpSocket::bind((Ipv4Addr::from(SERVER_IP), 0)).unwrap();
        let address = udp.local_addr().unwrap();
        if let Ok(listener) = TcpListener::bind(address) {
            drop(listener);
            drop(udp);
            return address;
        }
    }
    panic!("could not reserve a loopback UDP/TCP address pair");
}

fn handshake(address: SocketAddr, worker: &JoinHandle<()>) {
    let end = Instant::now() + HANDSHAKE_BOUND;
    let mut connection = loop {
        if let Ok(stream) = TcpStream::connect_timeout(&address, Duration::from_millis(100)) {
            break stream;
        }
        assert!(
            Instant::now() < end && !worker.is_finished(),
            "no live listener at {address} for the stream handshake"
        );
        thread::yield_now();
    };
    let budget = end
        .saturating_duration_since(Instant::now())
        .max(Duration::from_millis(1));
    connection.set_read_timeout(Some(budget)).unwrap();
    connection.set_write_timeout(Some(budget)).unwrap();
    connection.write_all(b"Q1234").unwrap();
    connection.write_all(b"5678").unwrap();
    let mut answer = [0; 9];
    connection
        .read_exact(&mut answer)
        .expect("no stream handshake answer");
    assert_eq!(&answer, b"A12345678");
}

struct Run {
    worker: JoinHandle<()>,
    result: Receiver<Result<EffectObservation, String>>,
    tid: libc::c_long,
}

fn run_mode(source: &str, root: &Path, argv: &[&str]) -> Run {
    let source = source.to_owned();
    let root = root.to_owned();
    let args: Vec<_> = argv.iter().map(|arg| arg.as_bytes().to_owned()).collect();
    let (done, result) = mpsc::sync_channel(1);
    let (announce, thread_id) = mpsc::sync_channel(1);
    let worker = thread::Builder::new()
        .name(format!("probe-{}", argv[0]))
        .stack_size(WORKER_STACK)
        .spawn(move || {
            // SAFETY: gettid takes no parameters and identifies this worker.
            announce
                .send(unsafe { libc::syscall(libc::SYS_gettid) })
                .unwrap();
            let mut posix = PosixHost::new_at(&root);
            let observed = run_program_effect_observation(
                &source,
                SourceFormat::Ken,
                &[package_root()],
                &args,
                &[],
                root.as_os_str().as_encoded_bytes(),
                &mut posix,
            )
            .map_err(|error| format!("{error:?}"));
            let _ = done.send(observed);
        })
        .unwrap();
    let tid = thread_id.recv_timeout(Duration::from_secs(5)).unwrap();
    Run {
        worker,
        result,
        tid,
    }
}

fn finish(run: Run, bound: Duration, label: &str) -> EffectObservation {
    let result = run
        .result
        .recv_timeout(bound)
        .unwrap_or_else(|error| panic!("{label}: {error}"));
    run.worker.join().unwrap();
    result.unwrap_or_else(|error| panic!("{label}: {error}"))
}

fn exchange(
    source: &str,
    root: &Path,
    policy: &str,
    budget: &str,
) -> (EffectObservation, EffectObservation, u16) {
    let address = reserve_pair();
    let port = address.port().to_string();
    let responder = run_mode(source, root, &["responder", &port, policy, "4096"]);
    handshake(address, &responder.worker);
    let client = run_mode(
        source,
        root,
        &["client", "probe", &port, "2", budget, "3000", "10"],
    );
    let result = client.result.recv_timeout(CLIENT_BOUND);
    // SAFETY: the successful handshake follows claiming signals and opening
    // both sockets. Signal this exact worker (not a process group or an
    // arbitrary test thread); only the responder claims SIGTERM.
    assert_eq!(
        unsafe {
            libc::syscall(
                libc::SYS_tgkill,
                libc::getpid(),
                responder.tid,
                libc::SIGTERM,
            )
        },
        0
    );
    let server = finish(responder, Duration::from_secs(15), "responder clean stop");
    let client_result =
        result.unwrap_or_else(|error| panic!("{policy}: no client completion by bound: {error}"));
    client.worker.join().unwrap();
    let client = client_result.unwrap_or_else(|error| panic!("{policy}: {error}"));
    assert_eq!(
        server.exit_status, 0,
        "{policy}: server stderr: {:?}",
        server.stderr
    );
    assert_eq!(
        client.exit_status,
        0,
        "{policy}: client stdout: {}",
        String::from_utf8_lossy(&client.stdout)
    );
    assert_eq!(
        String::from_utf8_lossy(&server.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [format!("listening {port}"), "stopped".into()]
    );
    (client, server, address.port())
}

/// Drive a responder whose only wakes are datagram requests, one received
/// per wake, and count its answers. With `stop_after`, stop sending at that
/// many answers and claim-stop it with SIGTERM; otherwise send until it exits.
fn wake_budget(
    source: &str,
    root: &Path,
    wakes: &str,
    stop_after: Option<u32>,
) -> (u32, EffectObservation, u16) {
    let address = reserve_pair();
    let port = address.port().to_string();
    let responder = run_mode(source, root, &["responder", &port, "answer", wakes]);
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut sent = 0u64;
    let mut request = |udp: &UdpSocket| {
        sent += 1;
        udp.send_to(format!("Q{sent:08}").as_bytes(), address)
            .unwrap();
    };
    let mut reply = [0; 64];
    // Resend until the first answer. Every request the bound responder
    // receives costs one wake and is answered, so answers are counted, not
    // sends; a request sent before the bind is simply lost.
    udp.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let end = Instant::now() + HANDSHAKE_BOUND;
    loop {
        request(&udp);
        if udp.recv_from(&mut reply).is_ok() {
            break;
        }
        assert!(
            Instant::now() < end && !responder.worker.is_finished(),
            "no first datagram answer for wakes={wakes}"
        );
    }
    let mut answers = 1;
    // A slow answer is retried rather than read as silence: only the
    // responder's own exit ends the count.
    while stop_after.is_none_or(|limit| answers < limit) && !responder.worker.is_finished() {
        request(&udp);
        if udp.recv_from(&mut reply).is_ok() {
            answers += 1;
        }
    }
    if stop_after.is_some() {
        assert!(
            !responder.worker.is_finished(),
            "wakes={wakes}: responder exhausted its budget after {answers} answers"
        );
        // SAFETY: the responder answered, so it has claimed SIGTERM and
        // opened its sockets. Signal this exact worker, as in `exchange`.
        assert_eq!(
            unsafe {
                libc::syscall(
                    libc::SYS_tgkill,
                    libc::getpid(),
                    responder.tid,
                    libc::SIGTERM,
                )
            },
            0
        );
    }
    let observed = finish(responder, Duration::from_secs(15), "wake budget");
    // Answers sent before the exit are already queued on loopback.
    while udp.recv_from(&mut reply).is_ok() {
        answers += 1;
    }
    (answers, observed, address.port())
}

fn address(port: u16) -> SocketAddressV1 {
    SocketAddressV1::Inet4 {
        octets: SERVER_IP,
        port,
    }
}

fn events(observation: &EffectObservation, operation: Op) -> impl Iterator<Item = &EffectEvent> {
    observation
        .effect_trace
        .iter()
        .filter(move |event| event.operation == operation)
}

fn require_success(observation: &EffectObservation, operations: &[Op]) {
    for &operation in operations {
        assert!(
            events(observation, operation).any(|event| matches!(event.outcome, Success(_))),
            "missing successful {operation:?}"
        );
    }
}

fn receipt_sender(event: &EffectEvent) -> Option<&SocketAddressV1> {
    match &event.outcome {
        Success(Reply::DatagramReceipt(Receipt::Received {
            sender: Some(address),
            ..
        })) => Some(address),
        _ => None,
    }
}

fn registered(observation: &EffectObservation, kind: ResourceKindV1, mode: ReadinessModeV1) -> u16 {
    let event = events(observation, Op::ReadinessRegister).find(|event| matches!(
        event.request,
        Request::ReadinessRegister {kind: member, interest: ReadinessInterestV1::Readable, mode: registered, ..}
            if member == kind && registered == mode
    ) && matches!(event.outcome, Success(Reply::Unit))).expect("required readiness registration");
    match event.request {
        Request::ReadinessRegister { tag, .. } => tag,
        _ => unreachable!(),
    }
}

fn r1_trace(client: &EffectObservation, server: &EffectObservation, port: u16) {
    use Op::*;
    require_success(
        client,
        &[
            ResolveName,
            EntropyRandomBytes,
            ClockWallNow,
            ClockMonotonicNow,
            ClockSleepUntil,
            EventCounterOpen,
            EventCounterAdd,
            EventCounterTake,
            MonotonicTimerOpen,
            MonotonicTimerArm,
            MonotonicTimerDisarm,
            MonotonicTimerTake,
            ReadinessOpen,
            ReadinessRegister,
            ReadinessWait,
            ReadinessRearm,
            NetDatagramBind,
            NetDatagramSendToNonblocking,
            NetDatagramReceiveFromNonblocking,
        ],
    );
    require_success(
        server,
        &[
            SignalClaimOpen,
            SignalClaimTake,
            ReadinessOpen,
            ReadinessRegister,
            ReadinessWait,
            NetDatagramBind,
            NetDatagramLocalAddress,
            NetListenReusable,
            NetDatagramReceiveFrom,
            NetDatagramSendTo,
            NetAcceptNonblocking,
            NetReceiveNonblocking,
            NetSendNonblocking,
            ReadinessDeregister,
        ],
    );
    for (kind, mode) in [
        (ResourceKindV1::SocketDatagram, ReadinessModeV1::OneShot),
        (ResourceKindV1::MonotonicTimer, ReadinessModeV1::OneShot),
        (ResourceKindV1::EventCounter, ReadinessModeV1::EdgeTriggered),
    ] {
        registered(client, kind, mode);
    }
    for kind in [
        ResourceKindV1::SocketDatagram,
        ResourceKindV1::SocketListener,
        ResourceKindV1::SignalClaim,
    ] {
        registered(server, kind, ReadinessModeV1::LevelTriggered);
    }
    let stream_tag = registered(
        server,
        ResourceKindV1::SocketStream,
        ReadinessModeV1::EdgeTriggered,
    );
    assert!(events(server, ReadinessDeregister)
        .any(|event| event.request == Request::ReadinessDeregister { tag: stream_tag }));
    let expected = address(port);
    let local = events(server, NetDatagramLocalAddress).collect::<Vec<_>>();
    assert_eq!(local.len(), 1);
    assert_eq!(local[0].request, Request::NetDatagramLocalAddress);
    assert_eq!(
        local[0].outcome,
        Success(Reply::SocketAddress(expected.clone()))
    );
    assert!(events(server, NetListenReusable).any(|event| event.request
        == Request::NetListenReusable {
            address: expected.clone()
        }));
    let resolved = events(client, ResolveName)
        .find_map(|event| match (&event.request, &event.outcome) {
            (
                Request::ResolveName {
                    name,
                    port: supplied,
                },
                Success(Reply::SocketAddresses(addresses)),
            ) if name == b"probe" && *supplied == port => Some(addresses),
            _ => None,
        })
        .expect("typed resolver request/reply");
    assert!(!resolved.is_empty());
    for send in events(client, NetDatagramSendToNonblocking) {
        assert!(
            matches!(&send.request, Request::NetDatagramSendToNonblocking {peer,length:9,..} if resolved.contains(peer))
        );
    }
    assert!(events(client, NetDatagramReceiveFromNonblocking)
        .any(|event| receipt_sender(event) == Some(&expected)));
    assert!(events(client, EntropyRandomBytes)
        .all(|event| matches!(&event.request, Request::EntropyRandomBytes { count: 8 })));
    assert!(events(client, EventCounterAdd)
        .all(|event| event.request == Request::EventCounterAdd { amount: 1 }));
    assert!(events(client, NetConnect).next().is_none());
    for reply in events(server, NetDatagramSendTo) {
        let Request::NetDatagramSendTo {
            peer, length: 9, ..
        } = &reply.request
        else {
            panic!("bad datagram reply: {reply:?}")
        };
        assert!(
            events(server, NetDatagramReceiveFrom)
                .any(|received| received.sequence < reply.sequence
                    && receipt_sender(received) == Some(peer)),
            "reply peer was not a previously received sender: {peer:?}"
        );
    }
    assert!(events(server, SignalClaimTake)
        .any(|event| matches!(event.outcome, Success(Reply::SignalReceived(_)))));
}

#[derive(Debug, PartialEq, Eq)]
enum Line<'a> {
    Send(u32, u32, &'a str),
    Accept(u32, &'a str, u32, &'a str),
    Drop(&'a str),
}

fn output(observation: &EffectObservation) -> Vec<Line<'_>> {
    let text = std::str::from_utf8(&observation.stdout).unwrap();
    let raw: Vec<_> = text.lines().collect();
    let [body @ .., wall, elapsed] = raw.as_slice() else {
        panic!("missing timing lines: {text}");
    };
    assert!(wall
        .strip_prefix("wall_start_ns ")
        .unwrap()
        .parse::<i128>()
        .is_ok());
    assert!(
        elapsed
            .strip_prefix("monotonic_elapsed_ns ")
            .unwrap()
            .parse::<i128>()
            .unwrap()
            >= 0
    );
    fn id(word: &str) -> &str {
        assert!(
            word.len() == 16
                && word
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        );
        word
    }
    body.iter()
        .map(|line| {
            let fields: Vec<_> = line.split(' ').collect();
            match fields.as_slice() {
                ["send", exchange, attempt, key] => {
                    Line::Send(exchange.parse().unwrap(), attempt.parse().unwrap(), id(key))
                }
                ["accept", exchange, route @ ("datagram" | "stream"), attempt, key] => {
                    Line::Accept(
                        exchange.parse().unwrap(),
                        route,
                        attempt.parse().unwrap(),
                        id(key),
                    )
                }
                ["drop", key] => Line::Drop(id(key)),
                _ => panic!("unexpected client line {line:?}"),
            }
        })
        .collect()
}

fn check_accepts<'a>(lines: &[Line<'a>], route: &str, attempts: [u32; 2]) -> [&'a str; 2] {
    let accepts: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| match *line {
            Line::Accept(exchange, route, attempt, key) => {
                Some((index, exchange, route, attempt, key))
            }
            _ => None,
        })
        .collect();
    let [first, second] = accepts.as_slice() else {
        panic!("expected two accepts: {lines:?}");
    };
    assert_eq!((first.1, first.2, first.3), (1, route, attempts[0]));
    assert_eq!((second.1, second.2, second.3), (2, route, attempts[1]));
    if route == "datagram" {
        for &(index, exchange, _, attempt, key) in [first, second] {
            assert!(
                lines[..index]
                    .iter()
                    .any(|line| *line == Line::Send(exchange, attempt, key)),
                "accepted id was not from that exchange: {lines:?}"
            );
        }
    }
    assert_ne!(first.4, second.4);
    [first.4, second.4]
}

fn r2_trace(client: &EffectObservation) {
    let first = events(client, Op::MonotonicTimerDisarm)
        .next()
        .unwrap()
        .sequence;
    assert_eq!(
        events(client, Op::NetDatagramSendToNonblocking)
            .filter(|send| send.sequence < first)
            .count(),
        3
    );
    let timer = registered(
        client,
        ResourceKindV1::MonotonicTimer,
        ReadinessModeV1::OneShot,
    );
    let expiries: Vec<_> = events(client, Op::MonotonicTimerTake)
        .filter(|take| {
            take.sequence < first
                && matches!(take.outcome, Success(Reply::EventCount(count)) if count > 0)
        })
        .collect();
    assert!(expiries.len() >= 2);
    for (index, take) in expiries.iter().enumerate() {
        let end = expiries.get(index + 1).map_or(first, |next| next.sequence);
        assert!(
            events(client, Op::ReadinessRearm).any(|event| event.sequence > take.sequence
                && event.sequence < end
                && event.request == Request::ReadinessRearm { tag: timer }
                && matches!(event.outcome, Success(Reply::Unit)))
        );
    }
}

fn r3_trace(client: &EffectObservation, server: &EffectObservation) {
    let mut start = 0;
    let ends: Vec<_> = events(client, Op::MonotonicTimerDisarm).collect();
    assert_eq!(ends.len(), 2);
    for end in ends {
        let span = &client.effect_trace[start..end.sequence as usize];
        assert_eq!(
            span.iter()
                .filter(|e| e.operation == Op::NetDatagramSendToNonblocking)
                .count(),
            3
        );
        assert_eq!(
            span.iter()
                .filter(|e| e.operation == Op::NetConnect
                    && matches!(e.outcome, Success(Reply::ResourceAcquired { .. })))
                .count(),
            1
        );
        for option in [0, 1] {
            // NoDelay, KeepAlive: spec 38 §1.13.2 wire codes.
            let set = span
                .iter()
                .find(|e| {
                    e.request
                        == Request::NetStreamOptionSet {
                            option,
                            enabled: true,
                        }
                        && matches!(e.outcome, Success(Reply::Unit))
                })
                .unwrap();
            assert!(span.iter().any(|e| e.sequence > set.sequence
                && e.request == Request::NetStreamOptionGet { option }
                && e.outcome == Success(Reply::Bool(true))));
        }
        assert!(span
            .iter()
            .any(|e| e.operation == Op::NetSend
                && matches!(e.outcome, Success(Reply::WriteProgress(_)))));
        assert!(span.iter().any(|e| e.operation == Op::NetReceive
            && matches!(e.outcome, Success(Reply::ReadProgress(_)))));
        start = end.sequence as usize + 1;
    }
    assert_eq!(
        events(server, Op::NetDatagramReceiveFrom)
            .filter(|e| receipt_sender(e).is_some())
            .count(),
        6
    );
    assert_eq!(events(server, Op::NetDatagramSendTo).count(), 0);
    assert_eq!(
        events(server, Op::NetAcceptNonblocking)
            .filter(|e| matches!(e.outcome, Success(Reply::ResourceAcquired { .. })))
            .count(),
        3
    );
}

fn replay_stream_trace(client: &EffectObservation, server: &EffectObservation) {
    assert_eq!(events(client, Op::NetDatagramSendToNonblocking).count(), 0);
    assert_eq!(
        events(client, Op::NetConnect)
            .filter(|e| matches!(e.outcome, Success(Reply::ResourceAcquired { .. })))
            .count(),
        2
    );
    // One request per accepted stream (the handshake and both exchanges),
    // so each accepted stream carries exactly one 9-byte answer frame. A
    // send may complete short (spec 38) and the example then sends the rest,
    // so measure the bytes transferred per stream, not the request count.
    let accepted = events(server, Op::NetAcceptNonblocking)
        .filter(|e| matches!(e.outcome, Success(Reply::ResourceAcquired { .. })))
        .count();
    let mut written = std::collections::BTreeMap::new();
    for send in events(server, Op::NetSendNonblocking) {
        let stream = send
            .resource_bindings
            .iter()
            .find(|(role, _)| *role == ResourceBindingRole::File)
            .map(|(_, identity)| *identity)
            .expect("stream send names its socket");
        // A send that made no progress transfers nothing; count only bytes.
        if let Success(Reply::WriteProgress(WriteProgressV1::Wrote(count))) = send.outcome {
            *written.entry(stream).or_insert(0) += count.get();
        }
    }
    assert_eq!(written.len(), accepted, "streams answered: {written:?}");
    assert!(
        written.values().all(|&bytes| bytes == 9),
        "a stream did not carry exactly one 9-byte frame: {written:?}"
    );
}

fn trust_gate() {
    let mut env = ElabEnv::new().unwrap();
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Collections.List",
        "Data.Collections.Derived",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&[package_root()], provider)
            .unwrap();
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty());
    let owned = env
        .elaborate_module_from_roots(&[package_root()], PROBE)
        .unwrap();
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert_eq!(before, after);
    eprintln!(
        "DatagramProbe trusted identities: {} → {}",
        before.len(),
        after.len()
    );
    for theorem in [
        "accept_only_outstanding",
        "accepted_at_most_once",
        "attempts_within_budget",
        "send_counts_attempt",
        "responder_replies_to_sender",
        "run_replies_to_receipt_senders",
        "parse_encode_request",
        "parse_encode_answer",
    ] {
        let id = env.globals[&format!("{PROBE}.{theorem}")];
        assert!(
            owned.contains(&id) && matches!(env.env.lookup(id), Some(Decl::Transparent { .. })),
            "{theorem}"
        );
        env.elaborate_file(&format!("import {PROBE} ({theorem})"))
            .unwrap();
    }
}

/// Durable invariant. MEASURED: typed dispatch requests/replies and transcript
/// fields witness the clean, retry, fallback and replay transitions, a
/// replaying responder answers each stream request with exactly one frame,
/// and the answer count of a datagram-only responder witnesses its decimal wake
/// budget (exactly 105; 4096 outlasts 20). CLAIMED: the example obeys these
/// exercised rows. GAP: these are interpreter
/// observations; identical listener requests do not prove source forwarding.
#[test]
fn datagram_probe_interpreter_trace_r1_through_r4() {
    let app = source();
    trust_gate();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("probe.hosts"), b"127.0.0.3 probe\n").unwrap();
    let _cwd = Cwd::enter(root.path());
    let refused = finish(
        run_mode(&app, root.path(), &["responder", "0", "answer", "4096"]),
        HANDSHAKE_BOUND,
        "zero port refusal",
    );
    assert_eq!(refused.exit_status, 2);
    assert_eq!(events(&refused, Op::NetDatagramBind).count(), 0);
    assert_eq!(events(&refused, Op::NetListenReusable).count(), 0);

    eprintln!("R1 clean");
    let (client, server, port) = exchange(&app, root.path(), "answer", "3");
    check_accepts(&output(&client), "datagram", [1, 1]);
    r1_trace(&client, &server, port);
    eprintln!("R2 drop 2");
    let (client, _, _) = exchange(&app, root.path(), "drop 2", "3");
    check_accepts(&output(&client), "datagram", [3, 1]);
    r2_trace(&client);
    eprintln!("R3 mute");
    let (client, server, _) = exchange(&app, root.path(), "mute", "3");
    check_accepts(&output(&client), "stream", [3, 3]);
    r3_trace(&client, &server);
    eprintln!("R4 replay");
    let (client, _, _) = exchange(&app, root.path(), "replay", "3");
    let lines = output(&client);
    let [first, _] = check_accepts(&lines, "datagram", [1, 1]);
    // The replayed exchange-1 answer must be rejected while exchange 2 is
    // awaiting: after its first send and before its accept. A drop of that id
    // elsewhere (a late duplicate inside exchange 1) does not witness it.
    let second_send = lines
        .iter()
        .position(|line| matches!(line, Line::Send(2, ..)))
        .expect("exchange 2 send");
    let second_accept = lines
        .iter()
        .position(|line| matches!(line, Line::Accept(2, ..)))
        .expect("exchange 2 accept");
    assert!(
        lines[second_send..second_accept].contains(&Line::Drop(first)),
        "exchange 2 did not reject the replayed exchange-1 answer: {lines:?}"
    );
    // Replay repeats a previous answer on datagram requests only. With a
    // zero datagram budget both exchanges fall back to the stream at once,
    // and the second stream request must still get exactly one frame.
    eprintln!("R4 replay stream");
    let (client, server, _) = exchange(&app, root.path(), "replay", "0");
    check_accepts(&output(&client), "stream", [0, 0]);
    replay_stream_trace(&client, &server);
    // The argv wake count is a byte-decimal Nat. An exact three-digit known
    // answer pins place values and a zero digit; the 4096 run, used by every
    // row above, must outlast twenty wakes under the same 8 MiB worker.
    eprintln!("wakes 105");
    let (answers, server, port) = wake_budget(&app, root.path(), "105", None);
    assert_eq!(server.exit_status, 31, "wakes=105 exhausts with exit 31");
    assert_eq!(answers, 105, "wakes=105 funds exactly 105 datagram wakes");
    assert_eq!(
        String::from_utf8_lossy(&server.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [format!("listening {port}")]
    );
    eprintln!("wakes 4096");
    let (answers, server, port) = wake_budget(&app, root.path(), "4096", Some(20));
    assert!(answers >= 20, "wakes=4096 answered only {answers}");
    assert_eq!(server.exit_status, 0, "wakes=4096 stops on its claim");
    assert_eq!(
        String::from_utf8_lossy(&server.stdout)
            .lines()
            .collect::<Vec<_>>(),
        [format!("listening {port}"), "stopped".into()]
    );
}
