//! Spec 38 §1.13.4 observations through the checked driver.

use std::{path::PathBuf, sync::mpsc, thread, time::Duration};

use ken_elaborator::compiler_driver::{compile_checked_target_denotation, CompilerSource};
use ken_elaborator::export::{emit_checked_target_export, ResourceLifetimeBindingPoint};
use ken_host::{
    CanonicalOutcomeV1::Success,
    CanonicalReplyV1 as Reply, HostOpV1 as Op,
    ResourceBindingRole::{Buffer, File, Target},
    ResourceKindV1,
};

const STREAM: &str = include_str!("fixtures/px12_nonblocking_stream.ken");

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn worker<T: Send + 'static>(name: &str, action: impl FnOnce() -> T + Send + 'static) -> T {
    let (send, receive) = mpsc::channel();
    // x86_64 Linux, test profile, two-pattern watermark: run 1,695,920 B,
    // export 1,876,944 B. The 4 MiB worker gives at least 2,317,360 B headroom.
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
/// Completed (including zero-window EOF) and the transferred byte succeed.
/// The idle accept mints nothing; the completed accept binds and settles
/// the same stream. GAP: the host rows separately pin descriptor posture.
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
    let [empty, data] = receives.as_slice() else {
        panic!("only the two positive windows should dispatch: {receives:?}");
    };
    assert_eq!(empty.outcome, Success(Reply::WouldBlock));
    assert!(matches!(data.outcome, Success(Reply::ReadProgress(
        ken_host::ReadProgressV1::ReadSome { transferred, .. }
    )) if transferred.get() == 1));
    for received in [empty, data] {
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
