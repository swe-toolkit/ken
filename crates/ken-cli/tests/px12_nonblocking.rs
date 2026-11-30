//! Spec 38 §1.13.4 observations through the checked driver.

use std::{os::unix::net::UnixDatagram, path::PathBuf, sync::mpsc, thread, time::Duration};

use ken_elaborator::compiler_driver::{compile_checked_target_denotation, CompilerSource};
use ken_elaborator::export::{emit_checked_target_export, ResourceLifetimeBindingPoint};
use ken_host::{
    CanonicalOutcomeV1::Success,
    CanonicalReplyV1 as Reply, CanonicalRequestV1 as Request, DatagramReceiptV1, HostOpV1 as Op,
    ReadProgressV1,
    ResourceBindingRole::{Buffer, File, Target},
    ResourceKindV1, SocketAddressV1,
};

const STREAM: &str = include_str!("fixtures/px12_nonblocking_stream.ken");
const DATAGRAM: &str = include_str!("fixtures/px12_nonblocking_datagram.ken");

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn worker<T: Send + 'static>(name: &str, action: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    // x86_64 Linux, test profile, two-pattern watermark: stream 1,695,920 B,
    // datagram 1,547,304 B, export 1,977,104 B. The 4 MiB worker gives at
    // least 2,217,200 B headroom.
    let run = thread::Builder::new()
        .name(name.into())
        .stack_size(4 * 1024 * 1024)
        .spawn(move || send.send(action()).ok())
        .expect("start checked-driver worker");
    let value = receive.recv_timeout(Duration::from_secs(60));
    if matches!(value, Err(mpsc::RecvTimeoutError::Timeout)) {
        panic!("{name} exceeded deadline (unexpected blocking socket operation)");
    }
    run.join().expect("worker completed without panicking");
    value.expect("worker returned the observation")
}

/// Durable invariant (A1/A2/A6). MEASURED: checked matches on WouldBlock,
/// Completed and the transferred byte succeed. Zero-window EOF is local;
/// positive-window EOF dispatches after the peer shuts down its write side.
/// CLAIMED: the two EOF paths remain distinct and accept settles its mint.
/// GAP: the host rows separately pin descriptor posture.
#[test]
fn checked_stream_observes_would_block_progress_and_bracket_settlement() {
    let observed = worker("px12-nb-run", || {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("payload"), b"x").unwrap();
        let mut host = ken_interp::PosixHost::new_at(root.path());
        ken_cli::run_program_effect_observation(
            STREAM,
            ken_cli::SourceFormat::Ken,
            &roots(),
            &[],
            &[],
            root.path().as_os_str().as_encoded_bytes(),
            &mut host,
        )
        .expect("checked interpreter observation")
    });
    assert_eq!(observed.exit_status, 0, "{observed:?}");
    let events: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| event.operation == Op::NetAcceptNonblocking)
        .collect();
    let [idle, accepted] = events.as_slice() else {
        panic!("expected idle and completed accept: {events:?}");
    };
    assert_eq!(idle.outcome, Success(Reply::WouldBlock));
    let [(Target, listener)] = idle.resource_bindings.as_slice() else {
        panic!("WouldBlock must bind the listener only: {idle:?}");
    };
    let [(Target, same_listener), (File, stream)] = accepted.resource_bindings.as_slice() else {
        panic!("completed accept must mint the stream: {accepted:?}");
    };
    assert_eq!(listener, same_listener);
    // The idle body would allocate a buffer if invoked. Only the completed
    // body may do so, after its stream has been minted.
    let allocations: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| event.operation == Op::BufferAllocate)
        .collect();
    assert_eq!(allocations.len(), 1);
    assert!(allocations[0].sequence > accepted.sequence);

    assert!(matches!(accepted.outcome, Success(Reply::ResourceAcquired {
        resource_kind: ResourceKindV1::SocketStream, identity, ..
    }) if identity == *stream));
    let receives: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| event.operation == Op::NetReceiveNonblocking)
        .collect();
    let [empty, data, eof] = receives.as_slice() else {
        panic!("only the three positive windows should dispatch: {receives:?}");
    };
    assert_eq!(empty.outcome, Success(Reply::WouldBlock));
    assert!(matches!(data.outcome, Success(Reply::ReadProgress(
        ken_host::ReadProgressV1::ReadSome { transferred, .. }
    )) if transferred.get() == 1));
    let shutdown = observed
        .effect_trace
        .iter()
        .find(|event| event.operation == Op::NetShutdown)
        .expect("peer write shutdown before EOF");
    assert_eq!(shutdown.outcome, Success(Reply::Unit));
    assert!(data.sequence < shutdown.sequence && shutdown.sequence < eof.sequence);
    assert!(matches!(
        eof.request,
        Request::NetReceiveNonblocking {
            buffer_start: 0,
            length: 1
        }
    ));
    assert_eq!(
        eof.outcome,
        Success(Reply::ReadProgress(ReadProgressV1::ReadEof))
    );
    for received in [empty, data, eof] {
        assert!(
            matches!(received.resource_bindings.as_slice(), [(File, id), (Buffer, _)] if id == stream)
        );
    }
    assert_eq!(
        observed
            .effect_trace
            .iter()
            .filter(|event| {
                event.operation == Op::ResourceRelease
                    && event.resource_bindings == [(Target, *stream)]
                    && matches!(event.outcome, Success(Reply::ResourceSettlement(_)))
            })
            .count(),
        1,
        "the accepted stream must settle exactly once"
    );
}

/// Durable invariant (A3). MEASURED: the checked program sends a byte to
/// an independent Unix peer, then matches idle, empty-datagram and payload
/// outcomes. The trace pins both receipt shapes, sender and socket identity.
/// CLAIMED: the new Datagram procedures reach dispatch and distinguish a
/// zero-byte transfer from no transfer. GAP: saturation is a host-only row.
#[test]
fn checked_datagram_distinguishes_idle_empty_packet_and_payload() {
    let observed = worker("px12-nb-dgram", || {
        let root = tempfile::Builder::new()
            .prefix("ken-nb-")
            .tempdir_in("/tmp")
            .unwrap();
        std::fs::write(root.path().join("payload"), b"x").unwrap();
        let receiver = root.path().join("rx");
        let sender = root.path().join("tx");
        let peer = UnixDatagram::bind(&sender).unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        let observed = thread::scope(|scope| {
            let reply_to = receiver.clone();
            let responder = scope.spawn(move || {
                let mut request = [0; 8];
                let size = peer
                    .recv(&mut request)
                    .expect("Ken sent the request datagram");
                assert_eq!(&request[..size], b"x");
                assert_eq!(peer.send_to(&[], &reply_to).unwrap(), 0);
                assert_eq!(peer.send_to(b"y", &reply_to).unwrap(), 1);
            });
            let mut host = ken_interp::PosixHost::new_at(root.path());
            let observed = ken_cli::run_program_effect_observation(
                DATAGRAM,
                ken_cli::SourceFormat::Ken,
                &roots(),
                &[
                    receiver.as_os_str().as_encoded_bytes().to_vec(),
                    sender.as_os_str().as_encoded_bytes().to_vec(),
                ],
                &[],
                root.path().as_os_str().as_encoded_bytes(),
                &mut host,
            )
            .expect("checked interpreter observation");
            responder
                .join()
                .expect("independent peer completed exchange");
            observed
        });
        (
            observed,
            SocketAddressV1::Unix {
                path: sender.into_os_string().into_encoded_bytes(),
            },
        )
    });
    let (observed, sender) = observed;
    assert_eq!(observed.exit_status, 0, "{observed:?}");
    let events: Vec<_> = observed
        .effect_trace
        .iter()
        .filter(|event| {
            matches!(
                event.operation,
                Op::NetDatagramSendToNonblocking | Op::NetDatagramReceiveFromNonblocking
            )
        })
        .collect();
    let [idle, sent, empty, data] = events.as_slice() else {
        panic!("expected idle receive, send, and two completed receives: {events:?}");
    };
    assert_eq!(sent.operation, Op::NetDatagramSendToNonblocking);
    assert_eq!(sent.outcome, Success(Reply::Unit));
    assert!(
        matches!(&sent.request, Request::NetDatagramSendToNonblocking {
        buffer_start: 0, length: 1, peer,
    } if *peer == sender)
    );
    for receive in [idle, empty, data] {
        assert_eq!(receive.operation, Op::NetDatagramReceiveFromNonblocking);
        assert!(matches!(
            receive.request,
            Request::NetDatagramReceiveFromNonblocking {
                buffer_start: 0,
                length: 8
            }
        ));
        assert_eq!(receive.resource_bindings, sent.resource_bindings);
        assert!(matches!(
            receive.resource_bindings.as_slice(),
            [(File, _), (Buffer, _)]
        ));
    }
    assert_eq!(idle.outcome, Success(Reply::WouldBlock));
    assert_eq!(
        empty.outcome,
        Success(Reply::DatagramReceipt(DatagramReceiptV1::Empty {
            sender: Some(sender.clone()),
        }))
    );
    assert!(
        matches!(&data.outcome, Success(Reply::DatagramReceipt(DatagramReceiptV1::Received {
        span, transferred, truncated: false, sender: Some(actual),
    })) if span.start() == 0 && span.length() == 1 && transferred.get() == 1 && *actual == sender)
    );
}

/// Durable invariant (A8). MEASURED: the public bracket exports a stream
/// acquisition with File role and correlates the nonblocking stream use and
/// final settlement. GAP: the earlier interpreter row pins the live trace.
#[test]
fn nonblocking_accept_exports_stream_lifetime_at_its_mint() {
    let obligation = worker("px12-nb-export", || {
        let checked = compile_checked_target_denotation(
            "px12_nonblocking_stream",
            CompilerSource::new("src/main.ken", STREAM).with_roots(roots()),
            "main",
        )
        .expect("checked nonblocking target");
        emit_checked_target_export(&checked, &[], &Default::default(), vec![], vec![])
            .expect("export checked nonblocking target")
            .resource_lifetime_obligation
            .expect("resource lifetime obligation")
    });
    let plan = obligation
        .plans
        .iter()
        .find(|plan| {
            plan.resource_kind == ResourceKindV1::SocketStream
                && plan.bind_at.operation == Op::NetAcceptNonblocking
        })
        .expect("accepted stream plan");
    assert_eq!(plan.bind_at.role, File);
    assert!(plan
        .require_same_at
        .contains(&ResourceLifetimeBindingPoint {
            operation: Op::NetReceiveNonblocking,
            role: File,
        }));
    assert!(plan
        .require_same_at
        .contains(&ResourceLifetimeBindingPoint {
            operation: Op::ResourceRelease,
            role: Target,
        }));
}
