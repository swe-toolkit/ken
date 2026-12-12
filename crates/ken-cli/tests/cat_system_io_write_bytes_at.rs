//! `Capability.System.IO.writeBytesAt` on a real host, observed through the
//! runtime's effect trace.
//!
//! The fixture stages `PQRS` at the start of an 8-octet buffer, calls
//! `writeBytesAt` on a 16-octet `target.bin`, then freezes the staged span. It
//! prints `ok` or `err <ResourceError constructor>`, then `staged <octets>`.
//! Its `control` mode skips `writeBytesAt`, so every row compares its host
//! request sequence with the control's: what `writeBytesAt` adds to the trace
//! is exactly the difference.
#![cfg(target_os = "linux")]

use ken_host::CanonicalRequestV1 as Request;
use ken_interp::eval::PosixHost;
use std::path::Path;

const REPO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const FIXTURE: &str = include_str!("fixtures/write_bytes_at.ken");

const BEFORE: &[u8] = b"0123456789abcdef";

// Stated stack for the in-process run. Measured on this fixture, all five
// modes: passes at 2048 KiB, overflows at 1024 KiB. Stated at four times the
// passing bound, so the result does not depend on the harness default or on
// `RUST_MIN_STACK`, which an explicitly sized thread ignores.
const WORKER_STACK: usize = 8 * 1024 * 1024;

/// What one run observed: the fixture's stdout, the target file afterwards,
/// and every host request in order except the final console report.
struct Outcome {
    stdout: String,
    file: Vec<u8>,
    requests: Vec<Request>,
}

/// Runs the fixture in `mode` over a fresh `target.bin` holding `BEFORE`.
fn observe(mode: &'static str) -> Outcome {
    let dir = tempfile::tempdir_in("/tmp").unwrap();
    let root = dir.path().to_path_buf();
    std::fs::write(root.join("target.bin"), BEFORE).unwrap();
    let observed = {
        let root = root.clone();
        std::thread::Builder::new()
            .stack_size(WORKER_STACK)
            .spawn(move || {
                ken_cli::run_program_effect_observation(
                    FIXTURE,
                    ken_cli::SourceFormat::Ken,
                    &[Path::new(REPO).join("catalog/packages")],
                    &[mode.as_bytes().to_vec()],
                    &[],
                    root.as_os_str().as_encoded_bytes(),
                    &mut PosixHost::new_at(&root),
                )
                .expect("checked fixture run")
            })
            .unwrap()
            .join()
            .unwrap()
    };
    assert!(observed.terminal_error.is_none(), "{observed:?}");
    assert_eq!(observed.exit_status, 0, "{observed:?}");
    Outcome {
        stdout: String::from_utf8(observed.stdout.clone()).unwrap(),
        file: std::fs::read(root.join("target.bin")).unwrap(),
        requests: observed
            .effect_trace
            .into_iter()
            .map(|event| event.request)
            .filter(|request| !matches!(request, Request::ConsoleWrite { .. }))
            .collect(),
    }
}

/// The control's request sequence with `added` inserted right after the
/// staging thaw, which is where `writeBytesAt` runs.
fn control_with(added: Vec<Request>) -> Vec<Request> {
    let mut expected = observe("control").requests;
    let staged = expected
        .iter()
        .position(|request| matches!(request, Request::BufferThaw { .. }))
        .expect("the control stages the buffer");
    expected.splice(staged + 1..staged + 1, added);
    expected
}

fn thaw_payload() -> Request {
    Request::BufferThaw {
        start: 0,
        bytes: b"ABCDEFGH".to_vec(),
    }
}

/// SOURCE: APP-SYSTEM-IO-WRITE-BYTES-AT AC-4 (Architect AC-0
/// evt_5gkzwba6fparc, Q2: empty `Bytes` return `Ok` at once, with no host
/// visit, no offset check and no buffer change).
/// MEASURED: empty bytes at offset -1, after `PQRS` was staged in the buffer.
/// CLAIMED: the result is `Ok`; the host request sequence equals the
/// control's, which never calls `writeBytesAt`; the staged span still reads
/// `PQRS`; the file is unchanged (durable invariant). The negative offset
/// makes any offset check visible as an error; any host request (a thaw, a
/// write, a sync) changes the sequence; a thaw of other octets also changes
/// the staged span. Without the empty arm, `thaw` refuses the empty bytes and
/// the result is `err InvalidBounds`.
/// GAP: a pure, non-host computation in the empty arm that returns `Ok` and
/// touches nothing is indistinguishable, and is not a contract violation.
#[test]
fn empty_bytes_leave_the_host_trace_and_buffer_as_the_control() {
    let control = observe("control");
    let outcome = observe("empty");
    assert_eq!(outcome.stdout, "ok\nstaged PQRS\n");
    assert_eq!(outcome.requests, control.requests);
    assert_eq!(outcome.file, BEFORE);
}

/// SOURCE: AC-4; AC-0 Q2 (bytes longer than the buffer return `thaw`'s
/// pre-host `InvalidBounds`; no clamping, no chunking, buffer unchanged).
/// MEASURED: nine octets, one over the 8-octet buffer, at offset 3.
/// CLAIMED: the result is `InvalidBounds` (normative vector: the error
/// identity is the contract); the host request sequence equals the
/// control's; the staged span still reads `PQRS`; the file is unchanged
/// (durable invariant). A clamping or chunking procedure would add a thaw
/// and a write.
/// GAP: none beyond the empty row's.
#[test]
fn bytes_one_over_capacity_refuse_before_any_host_request() {
    let control = observe("control");
    let outcome = observe("over");
    assert_eq!(outcome.stdout, "err InvalidBounds\nstaged PQRS\n");
    assert_eq!(outcome.requests, control.requests);
    assert_eq!(outcome.file, BEFORE);
}

/// SOURCE: AC-4; AC-0 Q2 (success means the buffer window `[0, length)` holds
/// the bytes and the file holds them at `[offset, offset + length)`).
/// MEASURED: eight octets, exactly the buffer, at offset 3 of the 16-octet
/// file.
/// CLAIMED: the result is `Ok`; the procedure adds exactly a thaw of the
/// payload at window start 0 and a positioned write of its eight octets at
/// file offset 3 to the control's sequence; the staged span now reads the
/// payload's first four octets; the file is the original with octets 3..11
/// replaced (durable invariant). A procedure that skips `writeAll` and
/// returns `Ok` drops the write and leaves the file unchanged.
/// GAP: the host answers the write in one transfer; short host writes, which
/// would add requests, are `writeAll`'s own rows.
#[test]
fn bytes_at_capacity_land_exactly_at_a_nonzero_offset() {
    let expected = control_with(vec![
        thaw_payload(),
        Request::FsWriteAt {
            file_offset: 3,
            buffer_start: 0,
            length: 8,
        },
    ]);
    let outcome = observe("full");
    assert_eq!(outcome.stdout, "ok\nstaged ABCD\n");
    assert_eq!(outcome.requests, expected);
    let mut written = BEFORE.to_vec();
    written[3..11].copy_from_slice(b"ABCDEFGH");
    assert_eq!(outcome.file, written);
}

/// SOURCE: AC-4; AC-0 Q1 (write errors are `writeAll`'s first error,
/// unchanged; the thawed window remains).
/// MEASURED: eight octets at offset -1.
/// CLAIMED: `thaw` succeeds and `writeAll`'s `InvalidOffset` comes back
/// unchanged (normative vector); the procedure adds only the thaw, so no
/// write request reaches the host; the staged span reads the payload's first
/// four octets; the file is unchanged (durable invariant).
/// GAP: other `writeAll` errors (`Closed`, host I/O) are not exercised here.
#[test]
fn negative_offset_passes_write_all_invalid_offset_through() {
    let expected = control_with(vec![thaw_payload()]);
    let outcome = observe("neg");
    assert_eq!(outcome.stdout, "err InvalidOffset\nstaged ABCD\n");
    assert_eq!(outcome.requests, expected);
    assert_eq!(outcome.file, BEFORE);
}
