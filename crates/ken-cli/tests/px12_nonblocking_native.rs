//! Native parity for the nonblocking socket operations, Spec 38 §1.13.4.
//!
//! Each row runs one checked program with `ken run`, builds it with
//! `ken native-build`, runs the artifact, and requires the same exit status,
//! stdout and stderr. The programs check their own observations and exit 0
//! only when every one holds. Every child has a finite deadline, so a
//! nonblocking call that blocks fails its row instead of hanging it.
//!
//! Promise class: durable invariant. MEASURED: both lanes exit 0 with equal
//! streams. CLAIMED: the native lane reports `WouldBlock` and `Completed` as
//! the interpreter does. GAP: the rows compare the programs' answers, not the
//! syscalls behind them, and no row reaches a host error.
#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");

/// Every nonblocking call is observed under one of the first two deadlines.
/// The interpreter's covers elaboration too. The build makes no socket call;
/// its deadline only bounds a stuck compiler.
const INTERPRETER_DEADLINE: Duration = Duration::from_secs(120);
const ARTIFACT_DEADLINE: Duration = Duration::from_secs(30);
const BUILD_DEADLINE: Duration = Duration::from_secs(600);

/// `program` under `timeout`, which ends and reaps it at the deadline.
fn bounded(program: impl AsRef<OsStr>, deadline: Duration) -> Command {
    let mut command = Command::new("timeout");
    command
        .arg("--kill-after=5s")
        .arg(format!("{}s", deadline.as_secs()))
        .arg(program);
    command
}

fn assert_met_deadline(what: &str, deadline: Duration, output: &Output) {
    // 124: the deadline ended it. 137: it also outlived the grace period.
    assert!(
        !matches!(output.status.code(), Some(124 | 137)),
        "{what} exceeded its {deadline:?} deadline (unexpected blocking call): {output:?}"
    );
}

/// Runs one lane in its own directory. With `datagram`, the program gets its
/// own socket path and the path of a peer that answers its request with an
/// empty packet and then a one-byte packet.
fn run_lane(
    what: &str,
    mut command: Command,
    deadline: Duration,
    root: &Path,
    datagram: bool,
) -> Output {
    command.current_dir(root);
    std::fs::write(root.join("payload"), b"x").unwrap();
    if !datagram {
        let output = command.output().unwrap();
        assert_met_deadline(what, deadline, &output);
        return output;
    }
    let receiver = root.join("rx");
    let sender = root.join("tx");
    let peer = UnixDatagram::bind(&sender).unwrap();
    peer.set_read_timeout(Some(deadline)).unwrap();
    command.args([&receiver, &sender]);
    std::thread::scope(|scope| {
        let responder = scope.spawn(|| {
            let mut bytes = [0u8; 8];
            let count = peer.recv(&mut bytes).expect("the request datagram");
            assert_eq!(&bytes[..count], b"x");
            assert_eq!(peer.send_to(b"", &receiver).unwrap(), 0);
            assert_eq!(peer.send_to(b"y", &receiver).unwrap(), 1);
        });
        let output = command.output().unwrap();
        assert_met_deadline(what, deadline, &output);
        responder.join().expect("the peer completed the exchange");
        output
    })
}

fn assert_parity(fixture: &str, datagram: bool) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let lane_root = || {
        // A Unix socket path must stay short.
        tempfile::Builder::new()
            .prefix("ken-nb-")
            .tempdir_in("/tmp")
            .unwrap()
    };
    let binary = env!("CARGO_BIN_EXE_ken");

    let interpreter_root = lane_root();
    let mut interpreter = bounded(binary, INTERPRETER_DEADLINE);
    interpreter.arg("run").arg(&source);
    if datagram {
        interpreter.arg("--");
    }
    let reference = run_lane(
        &format!("{fixture} interpreter"),
        interpreter,
        INTERPRETER_DEADLINE,
        interpreter_root.path(),
        datagram,
    );
    assert_eq!(reference.status.code(), Some(0), "{fixture}: {reference:?}");

    let native_root = lane_root();
    let profile = native_root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let artifacts = tempfile::tempdir().unwrap();
    let build = bounded(binary, BUILD_DEADLINE)
        .arg("native-build")
        .arg(&source)
        .arg(artifacts.path())
        .arg(&profile)
        .output()
        .unwrap();
    assert_met_deadline(&format!("{fixture} native build"), BUILD_DEADLINE, &build);
    assert_eq!(
        build.status.code(),
        Some(0),
        "{fixture} native build: {build:?}"
    );
    let executable = PathBuf::from(String::from_utf8(build.stdout).unwrap().trim());
    let native = run_lane(
        &format!("{fixture} artifact"),
        bounded(executable, ARTIFACT_DEADLINE),
        ARTIFACT_DEADLINE,
        native_root.path(),
        datagram,
    );
    assert_eq!(
        native.status.code(),
        reference.status.code(),
        "{fixture}: {native:?}"
    );
    assert_eq!(native.stdout, reference.stdout, "{fixture}: stdout");
    assert_eq!(native.stderr, reference.stderr, "{fixture}: stderr");
}

/// Accept without and with a waiting peer, receive, a send that makes
/// progress, the local zero-window EOF and the dispatched EOF.
#[test]
fn stream_accept_send_and_receive_match_the_interpreter() {
    assert_parity("px12_nonblocking_stream.ken", false);
}

/// A `OneShot` member: drain to `WouldBlock`, rearm, wait and drain again.
#[test]
fn one_shot_drain_and_rearm_matches_the_interpreter() {
    assert_parity("px12_nonblocking_drain_rearm.ken", false);
}

/// An `EdgeTriggered` member: drain to `WouldBlock`, with no rearm.
#[test]
fn edge_triggered_drain_matches_the_interpreter() {
    assert_parity("px12_nonblocking_edge_drain.ken", false);
}

/// A send, then the idle, empty-packet and payload receive outcomes.
#[test]
fn datagram_send_and_receive_split_matches_the_interpreter() {
    assert_parity("px12_nonblocking_datagram.ken", true);
}
