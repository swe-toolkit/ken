//! Spec 38 §1.13.1, PX11 datagram sockets. Each interpreter row reaches the
//! checked Ken surface, the reference interpreter and the shared Linux
//! datagram leaf. AC-1 runs each data-plane case in both lanes, with
//! identical argv and separate fresh roots and processes.

use std::io::ErrorKind;
use std::os::unix::{net::UnixDatagram, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn run(name: &str, cwd: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .arg("run")
        .arg(fixture(name))
        .arg("--")
        .args(arguments)
        .output()
        .expect("run checked Ken source")
}

fn native_build(name: &str, work: &Path) -> (Output, PathBuf) {
    let build_dir = tempfile::tempdir_in(work).expect("private native output directory");
    let profile = work.join("px11-profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(fixture(name))
        .arg(build_dir.path())
        .arg(profile)
        .output()
        .expect("invoke native build");
    (output, build_dir.keep())
}

const ARGV0: &str = "A0";
static EXCHANGE: OnceLock<PathBuf> = OnceLock::new();
static RECEIPT: OnceLock<PathBuf> = OnceLock::new();
static NESTED_RECEIPT: OnceLock<PathBuf> = OnceLock::new();
static ROOT_BIND: OnceLock<PathBuf> = OnceLock::new();
static WRONG_GRANT: OnceLock<PathBuf> = OnceLock::new();
static STALE_SENDER: OnceLock<PathBuf> = OnceLock::new();

fn native_artifact(name: &str, cell: &'static OnceLock<PathBuf>) -> &'static Path {
    cell.get_or_init(|| {
        let work = tempfile::tempdir().unwrap();
        let (built, dir) = native_build(name, work.path());
        assert_eq!(built.status.code(), Some(0), "{name}: {}", describe(&built));
        let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
        assert!(artifact.starts_with(dir) && artifact.is_file(), "{name}: {artifact:?}");
        let _ = work.keep();
        artifact
    })
}

fn run_lane(native: Option<&Path>, name: &str, cwd: &Path, args: &[&str]) -> Output {
    if let Some(artifact) = native {
        Command::new(artifact).arg0(ARGV0).current_dir(cwd).args(args).output().unwrap()
    } else {
        let mut arguments = vec![ARGV0];
        arguments.extend_from_slice(args);
        run(name, cwd, &arguments)
    }
}

fn parity(interpreter: &Output, native: &Output) {
    assert_eq!(
        (native.status.code(), &native.stdout, &native.stderr),
        (interpreter.status.code(), &interpreter.stdout, &interpreter.stderr),
        "native {} / interpreter {}",
        describe(native), describe(interpreter),
    );
}

fn describe(output: &Output) -> String {
    format!(
        "status={:?} stdout={} stderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn temp_root() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("ken-px11-dg-")
        .tempdir_in("/tmp")
        .unwrap()
}

/// One exchange row in a fresh root holding the seven-byte payload. Returns
/// the run and the two Unix pathnames the row may bind.
fn exchange(selector: &str, native: Option<&Path>) -> (Output, PathBuf, PathBuf, tempfile::TempDir) {
    let root = temp_root();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    std::fs::write(canonical.join("px11-payload.bin"), b"PX11ok!").unwrap();
    let receiver = canonical.join("receiver.sock");
    let sender = canonical.join("sender.sock");
    let output = run_lane(
        native,
        "px11_datagram_exchange.ken",
        &canonical,
        &[selector, receiver.to_str().unwrap(), sender.to_str().unwrap()],
    );
    (output, receiver, sender, root)
}

fn assert_exchange(selector: &str) {
    let artifact = native_artifact("px11_datagram_exchange.ken", &EXCHANGE);
    let (output, receiver, sender, _root) = exchange(selector, None);
    let (native, native_receiver, native_sender, _native_root) = exchange(selector, Some(artifact));
    parity(&output, &native);
    assert_eq!(native_receiver.exists(), receiver.exists());
    assert_eq!(native_sender.exists(), sender.exists());
    assert_eq!(output.status.code(), Some(0), "{selector}: {}", describe(&output));
    let unix = selector == "unix";
    assert_eq!(receiver.exists(), unix, "{selector}: receiver pathname");
    assert_eq!(sender.exists(), unix, "{selector}: release does not unlink the sender");
}

/// Promise class: durable invariant. MEASURED: over IPv4 loopback, the
/// receiver reads its port-zero local address, the sender sends the fixed
/// seven-byte payload, and the receiver's 16-byte window gets exactly those
/// bytes with WholeDatagram and Some sender; replying to that sender reaches
/// the sending socket. CLAIMED: an IPv4 datagram arrives whole with a sender
/// that names the sending socket. THE GAP: Ken has no SocketAddress equality,
/// so the fixture proves the sender by routing a reply to it; byte-exact
/// equality with the sender's local address is the host-unit row
/// `three_datagram_families_report_exact_bytes_and_sender`.
fn px11_datagram_ipv4_exchange_reports_bytes_fit_and_routable_sender() {
    assert_exchange("4");
}

/// Promise class: durable invariant. The IPv6 loopback form of the IPv4 row,
/// with the same MEASURED/CLAIMED/GAP statement for `::1`.
fn px11_datagram_ipv6_exchange_reports_bytes_fit_and_routable_sender() {
    assert_exchange("6");
}

/// Promise class: durable invariant. MEASURED: two Unix datagram sockets
/// bound beneath the FS root exchange the payload whole; the receiver's
/// reported sender is admitted by the root rule and routes a reply to the
/// sending socket, which a `/proc/<pid>/fd` spelling outside the root could
/// not; both pathnames remain after release. CLAIMED: the Unix sender is
/// reported as its validated bind address. THE GAP: byte-exact equality is
/// the host-unit row; the unlink-and-rebind residual is not exercised.
fn px11_datagram_unix_exchange_reports_bytes_fit_and_validated_sender() {
    assert_exchange("unix");
}

/// Promise class: durable invariant. MEASURED: the seven-byte payload
/// received into a window of six delivers "PX11ok" with TruncatedDatagram,
/// and the six-byte prefix replied to the sender arrives whole. CLAIMED:
/// truncation is reported as a typed fit, exactly when the datagram exceeds
/// the window. THE GAP: dropping MSG_TRUNC from the receive leaf turns the
/// fit into WholeDatagram and this row exits 54; that mutation is run by hand.
fn px11_datagram_truncation_reports_truncated_fit_and_prefix() {
    assert_exchange("t");
}

/// Runs every named case, even after one fails, then fails naming each case
/// that panicked. The cases share this test process's one native build.
fn run_cases(cases: &[(&str, fn())]) {
    let failed: Vec<&str> = cases
        .iter()
        .filter(|(_, case)| std::panic::catch_unwind(*case).is_err())
        .map(|(name, _)| *name)
        .collect();
    assert!(failed.is_empty(), "failed cases: {failed:?}");
}

/// Promise class: durable invariant. The rows below share one native build of
/// `px11_datagram_exchange.ken`; each row runs in its own fresh roots on both
/// lanes, and every row runs even when an earlier one fails.
#[test]
fn px11_datagram_exchange_rows_share_one_native_build() {
    native_artifact("px11_datagram_exchange.ken", &EXCHANGE);
    run_cases(&[
        (
            "ipv4",
            px11_datagram_ipv4_exchange_reports_bytes_fit_and_routable_sender,
        ),
        (
            "ipv6",
            px11_datagram_ipv6_exchange_reports_bytes_fit_and_routable_sender,
        ),
        (
            "unix",
            px11_datagram_unix_exchange_reports_bytes_fit_and_validated_sender,
        ),
        (
            "truncation",
            px11_datagram_truncation_reports_truncated_fit_and_prefix,
        ),
    ]);
}

const RECEIPT_REPLY: &[u8] = b"ack";

fn receive_external_datagram(
    name: &str,
    native: Option<&Path>,
    payload: &[u8],
    named: bool,
) -> (Output, Option<Vec<u8>>) {
    let root = temp_root();
    let receiver = root.path().join("receiver.sock");
    let sender = if named {
        UnixDatagram::bind(root.path().join("sender.sock"))
    } else {
        UnixDatagram::unbound()
    }
    .expect("create independent Unix datagram sender");
    sender.set_nonblocking(true).unwrap();
    // A separate unnamed socket supplies reply bytes, so the checked program
    // cannot use the second receipt's sender in place of the first one.
    let reply_source = UnixDatagram::unbound().unwrap();
    reply_source.set_nonblocking(true).unwrap();
    let expect_reply = payload.is_empty() && named;

    let mut command = if let Some(artifact) = native {
        let mut command = Command::new(artifact);
        command.arg0(ARGV0);
        command
    } else {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .arg("run")
            .arg(fixture(name))
            .arg("--")
            .arg(ARGV0);
        command
    };
    let mut child = command
        .arg(&receiver)
        .current_dir(root.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn datagram receiver");

    // The receive is blocking. A successful send proves the peer is ready;
    // the deadline also lets a broken receive path fail without hanging CI.
    let deadline = Instant::now() + Duration::from_secs(45);
    let mut sent = None;
    let mut reply_source_sent = None;
    let result = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Ok(None) => {}
            Err(error) => break Err(error.to_string()),
        }
        if Instant::now() >= deadline {
            break Err("timed out waiting for datagram receiver".into());
        }
        if sent.is_none() {
            match sender.send_to(payload, &receiver) {
                Ok(bytes) => sent = Some(bytes),
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::WouldBlock
                    ) => {}
                Err(error) => break Err(error.to_string()),
            }
        }
        if expect_reply && sent.is_some() && reply_source_sent.is_none() {
            match reply_source.send_to(RECEIPT_REPLY, &receiver) {
                Ok(bytes) => reply_source_sent = Some(bytes),
                Err(error) if error.kind() == ErrorKind::WouldBlock => {}
                Err(error) => break Err(error.to_string()),
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if result.is_err() {
        let _ = child.kill();
    }
    let output = child.wait_with_output().expect("collect datagram receiver");
    assert!(result.is_ok(), "{result:?}; {}", describe(&output));
    assert_eq!(sent, Some(payload.len()), "{}", describe(&output));
    assert_eq!(
        reply_source_sent,
        expect_reply.then_some(RECEIPT_REPLY.len())
    );
    let mut reply = [0; 16];
    let received = match sender.recv(&mut reply) {
        Ok(bytes) => Some(reply[..bytes].to_vec()),
        Err(error) if error.kind() == ErrorKind::WouldBlock => None,
        Err(error) => panic!("read receipt reply: {error}"),
    };
    (output, received)
}

fn assert_receipt_class(
    fixture: &str,
    artifact: &Path,
    payload: &[u8],
    named: bool,
    expected: i32,
) {
    let (interpreter, interpreted_reply) = receive_external_datagram(fixture, None, payload, named);
    let (native, native_reply) = receive_external_datagram(fixture, Some(artifact), payload, named);
    assert_eq!(
        interpreter.status.code(),
        Some(expected),
        "{}",
        describe(&interpreter)
    );
    assert!(interpreter.stdout.is_empty() && interpreter.stderr.is_empty());
    parity(&interpreter, &native);
    let expected_reply = (payload.is_empty() && named).then_some(RECEIPT_REPLY);
    assert_eq!(interpreted_reply.as_deref(), expected_reply);
    assert_eq!(native_reply.as_deref(), expected_reply);
}

/// Spec 38 §1.13.1; promise class: durable invariant. MEASURED: a named
/// Unix sender of an empty packet receives the exact reply sent to the address
/// in EmptyDatagram(Some); an unnamed sender yields EmptyDatagram(None).
/// CLAIMED: zero-length datagrams preserve the usable sender identity.
/// THE GAP: routing tests the address by delivery, not its raw spelling, and
/// does not probe other address families.
#[test]
fn px11_datagram_empty_receipt_preserves_sender_identity() {
    let fixture = "px11_datagram_receipt.ken";
    let artifact = native_artifact(fixture, &RECEIPT);
    assert_receipt_class(fixture, artifact, b"", true, 11);
    assert_receipt_class(fixture, artifact, b"", false, 12);
}

/// Spec 38 §1.13.1; promise class: durable invariant. MEASURED: the same
/// one-byte payload and receive window yield WholeDatagram, with Some for a
/// named Unix sender and None for an unnamed one, on both lanes.
/// CLAIMED: absence of a representable sender does not discard the packet.
/// THE GAP: this witnesses unnamed Unix senders, not abstract/scoped senders,
/// and classifies the receipt rather than inspecting the payload bytes.
#[test]
fn px11_datagram_nonempty_receipt_distinguishes_unnamed_sender() {
    let fixture = "px11_datagram_receipt.ken";
    let artifact = native_artifact(fixture, &RECEIPT);
    assert_receipt_class(fixture, artifact, b"x", true, 13);
    assert_receipt_class(fixture, artifact, b"x", false, 14);
}

/// Durable invariant. MEASURED: a WholeDatagram from a named sender takes
/// the nested Some arm in both lanes; an unnamed sender takes the fallback.
/// CLAIMED: a host response can bind a nested constructor sub-pattern and
/// still inspect the later field. GAP: this tests only a nonempty datagram.
#[test]
fn px11_nested_datagram_receipt_matches_fit_and_later_sender() {
    let fixture = "px11_datagram_receipt_nested.ken";
    let artifact = native_artifact(fixture, &NESTED_RECEIPT);
    assert_receipt_class(fixture, artifact, b"x", true, 13);
    assert_receipt_class(fixture, artifact, b"x", false, 80);
}

/// Run the rooted bind fixture: FS FullAccess "./jail", Net Unix.
fn unix_root_bind(leaf_from_root: &str, native: Option<&Path>) -> (Output, PathBuf, tempfile::TempDir) {
    let root = temp_root();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    std::fs::create_dir(canonical.join("jail")).unwrap();
    std::fs::create_dir(canonical.join("outside")).unwrap();
    let target = canonical.join(leaf_from_root);
    let output = run_lane(
        native,
        "px11_datagram_unix_root.ken",
        &canonical,
        &[target.to_str().unwrap()],
    );
    (output, target, root)
}

/// Promise class: durable invariant. MEASURED: with FS FullAccess "./jail" and Net
/// Unix, a datagram bind beneath the jail exits 0 and leaves its socket
/// pathname. CLAIMED: the root rule admits an in-root datagram bind. THE GAP:
/// the control half of the outside-root row.
#[test]
fn px11_datagram_unix_bind_inside_declared_root_creates_socket() {
    let artifact = native_artifact("px11_datagram_unix_root.ken", &ROOT_BIND);
    let (output, target, _root) = unix_root_bind("jail/bound.sock", None);
    let (native, candidate, _native_root) = unix_root_bind("jail/bound.sock", Some(artifact));
    parity(&output, &native);
    assert_eq!(std::fs::symlink_metadata(candidate).is_ok(), std::fs::symlink_metadata(&target).is_ok());
    assert_eq!(output.status.code(), Some(0), "{}", describe(&output));
    assert!(target.exists(), "in-root bind leaves its pathname");
}

/// Promise class: durable invariant. MEASURED: the same program binding a
/// sibling directory outside the jail exits 84, the pattern-matched
/// ResourceHostIO CapabilityDenied branch, and no inode exists at the
/// requested path. CLAIMED: a datagram Unix bind cannot extend the declared
/// FS root, and its refusal precedes socket(). THE GAP: the CLI counts no
/// syscalls; the absent inode is the measured no-bind evidence. AC-3 mutates
/// the datagram bind's `unix_parent` call to resolve beneath `/` and this row
/// reddens.
#[test]
fn px11_datagram_unix_bind_outside_declared_root_refuses_without_inode() {
    let artifact = native_artifact("px11_datagram_unix_root.ken", &ROOT_BIND);
    let (output, target, _root) = unix_root_bind("outside/escaped.sock", None);
    let (native, candidate, _native_root) = unix_root_bind("outside/escaped.sock", Some(artifact));
    parity(&output, &native);
    assert_eq!(std::fs::symlink_metadata(candidate).is_ok(), std::fs::symlink_metadata(&target).is_ok());
    assert_eq!(output.status.code(), Some(84), "{}", describe(&output));
    assert!(
        std::fs::symlink_metadata(&target).is_err(),
        "outside bind must not create an inode"
    );
}

/// Promise class: durable invariant. MEASURED: a program declaring only Net
/// Loopback binds a loopback datagram socket, and its send to the Inet peer
/// 192.0.2.1 exits 84, the pattern-matched CapabilityDenied branch. CLAIMED:
/// each send's peer is admitted against the socket's retained grant before
/// any syscall. THE GAP: for IP the no-syscall order is CLAIMED, not
/// measured here: TEST-NET-1 leaves no observable trace. The host row
/// `datagram_send_refusals_precede_the_backend` measures zero leaf calls.
#[test]
fn px11_datagram_loopback_grant_refuses_inet_peer() {
    let root = temp_root();
    std::fs::write(root.path().join("px11-payload.bin"), b"PX11ok!").unwrap();
    let artifact = native_artifact("px11_datagram_wrong_grant.ken", &WRONG_GRANT);
    let output = run_lane(None, "px11_datagram_wrong_grant.ken", root.path(), &[]);
    let native_root = temp_root();
    std::fs::write(native_root.path().join("px11-payload.bin"), b"PX11ok!").unwrap();
    let native = run_lane(Some(artifact), "px11_datagram_wrong_grant.ken", native_root.path(), &[]);
    parity(&output, &native);
    assert_eq!(output.status.code(), Some(84), "{}", describe(&output));
}

/// Promise class: durable invariant. MEASURED: a program with no Net
/// declaration whose main visits Net fails before main runs, and no inode
/// exists at the Unix path it would bind. CLAIMED: without a Net grant no
/// datagram bind is reachable. THE GAP: the refusal is program admission's
/// UnsupportedEffectRow, a build-time stop; the run-time CapabilityDenied
/// for a grant without Net is the host row
/// `datagram_bind_refusals_precede_the_backend`.
#[test]
fn px11_datagram_program_without_net_is_refused_before_bind() {
    let root = temp_root();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    let target = canonical.join("never.sock");
    let output = run("px11_datagram_no_net.ken", &canonical, &[target.to_str().unwrap()]);
    assert_ne!(output.status.code(), Some(0), "{}", describe(&output));
    assert_ne!(output.status.code(), Some(84), "refused before main: {}", describe(&output));
    assert!(std::fs::symlink_metadata(&target).is_err(), "no bind ran");
}

/// Run the stale-sender fixture in a fresh root: B at `b.sock`, A at
/// `a/s.sock` (released after sending), C at `c/<later_leaf>`.
fn stale_sender(later_leaf: &str, native: Option<&Path>) -> (Output, PathBuf, tempfile::TempDir) {
    let root = temp_root();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    std::fs::write(canonical.join("px11-payload.bin"), b"PX11ok!").unwrap();
    std::fs::create_dir(canonical.join("a")).unwrap();
    std::fs::create_dir(canonical.join("c")).unwrap();
    let later = canonical.join("c").join(later_leaf);
    let output = run_lane(
        native,
        "px11_datagram_stale_sender.ken",
        &canonical,
        &[
            canonical.join("b.sock").to_str().unwrap(),
            canonical.join("a/s.sock").to_str().unwrap(),
            later.to_str().unwrap(),
        ],
    );
    (output, later, root)
}

/// Promise class: durable invariant. MEASURED: in one interpreter process,
/// A at `a/s.sock` sends seven bytes to B and is released; C binds at
/// `c/s.sock`, the same leaf, so it can record A's released kernel name.
/// Inside C's bracket, B receives A's queued datagram and replies to the
/// reported sender: the reply is refused with `CapabilityDenied` (exit 53),
/// never delivered to C (exit 99 before the fix, and under the AC-2
/// mutation). CLAIMED: a released sender's queued datagram is never
/// reported as the later socket, so a reply cannot reach it. THE GAP: the
/// interpreter cannot observe the recorded names; that the two names
/// collide is shown by the mutation's exit 99 and measured directly by the
/// host row `released_unix_datagram_name_is_not_attributed_to_a_later_bind`.
fn px11_datagram_released_sender_is_not_reported_as_a_later_bind() {
    let artifact = native_artifact("px11_datagram_stale_sender.ken", &STALE_SENDER);
    let (output, later, _root) = stale_sender("s.sock", None);
    let (native, candidate, _native_root) = stale_sender("s.sock", Some(artifact));
    parity(&output, &native);
    assert_eq!(candidate.exists(), later.exists());
    assert_eq!(output.status.code(), Some(53), "{}", describe(&output));
    assert!(later.exists(), "C was bound");
}

/// Promise class: durable invariant. MEASURED: the different-leaf control,
/// C at `c/t.sock`: the recorded names differ, the queued datagram's sender
/// is the raw `/proc` spelling, and the reply is refused with
/// `CapabilityDenied` (exit 53), identically with and without the fix.
/// CLAIMED: the reproducer's exit 53 is the existing refusal of a
/// kernel-recorded spelling, not a new refusal. THE GAP: the live
/// non-colliding sender is the Unix exchange row above and the host row
/// `unix_datagram_live_sender_keeps_attribution_beside_a_released_name`.
fn px11_datagram_released_sender_control_reports_the_raw_spelling() {
    let artifact = native_artifact("px11_datagram_stale_sender.ken", &STALE_SENDER);
    let (output, later, _root) = stale_sender("t.sock", None);
    let (native, candidate, _native_root) = stale_sender("t.sock", Some(artifact));
    parity(&output, &native);
    assert_eq!(candidate.exists(), later.exists());
    assert_eq!(output.status.code(), Some(53), "{}", describe(&output));
    assert!(later.exists(), "C was bound");
}

/// Promise class: durable invariant. The rows below share one native build of
/// `px11_datagram_stale_sender.ken`; each row runs in its own fresh roots on both
/// lanes, and every row runs even when an earlier one fails.
#[test]
fn px11_datagram_released_sender_rows_share_one_native_build() {
    native_artifact("px11_datagram_stale_sender.ken", &STALE_SENDER);
    run_cases(&[
        (
            "same_leaf",
            px11_datagram_released_sender_is_not_reported_as_a_later_bind,
        ),
        (
            "different_leaf",
            px11_datagram_released_sender_control_reports_the_raw_spelling,
        ),
    ]);
}
