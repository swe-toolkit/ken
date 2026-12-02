//! Spec 38 §1.13.2, PX11 typed socket option families. Each interpreter row
//! reaches the checked Ken surface, the reference interpreter and the shared
//! Linux socket leaves.
//!
//! The native rows (PX11-NATIVE-DATAGRAM-OPTION-PARITY Inc A) build a fixture
//! once per test process and run the artifact with argv0 `ARGV0`, against
//! the interpreter's `ken run <fixture> -- ARGV0 <args>`, each lane in its
//! own fresh root. Readback parity is carried by straight-line fixtures:
//! `px11_option_inline.ken` and its Unix mirror `px11_option_inline_unix.ken`
//! each have one performing branch, and their literal `enabled` reaches the
//! native seat specialized; `px11_option_carried_enabled.ken` computes
//! `enabled` from a host response, so it reaches the seat carried. The
//! option-chain and stream-only InvocationReturn fixtures exercise a carried
//! `HostIO` continuation selected by a match on a computed value.
//! The original `px11_option_readback.ken` still meets the distinct
//! producer-alternative-set refusal pinned below.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::OnceLock;

/// The argv0 both native-parity lanes receive. The fixtures read their
/// arguments from the end, so it is not an input to any row's result.
const ARGV0: &str = "A0";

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

fn describe(output: &Output) -> String {
    format!(
        "status={:?} stdout={} stderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

/// A fresh canonical root, and the Unix pathname a row may bind in it.
fn root_with_path(leaf: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::Builder::new()
        .prefix("ken-px11-opt-")
        .tempdir_in("/tmp")
        .unwrap();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    let path = canonical.join(leaf);
    (root, canonical, path)
}

fn readback(selector: &str) -> (Output, PathBuf, tempfile::TempDir) {
    let (root, canonical, path) = root_with_path("listener.sock");
    let output = run(
        "px11_option_readback.ken",
        &canonical,
        &[selector, path.to_str().unwrap()],
    );
    (output, path, root)
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R1).
/// Promise class: durable invariant. MEASURED: over IPv4 loopback, on the
/// outbound stream and on the stream accepted from it, NoDelay and KeepAlive
/// each read False when fresh, True after a True set and False after a False
/// set, and the program exits 0. CLAIMED: both options set and read back on
/// an IPv4 stream of either origin. THE GAP: the readback is the kernel's
/// value by the host-unit rows
/// `stream_options_read_back_the_kernel_value_on_every_ip_stream` and
/// `stream_option_readback_is_the_backend_answer_not_the_last_set`; this row
/// cannot tell a kernel read from an echo on its own.
#[test]
fn px11_option_ipv4_streams_read_back_each_option() {
    let (output, _path, _root) = readback("4");
    assert_eq!(output.status.code(), Some(0), "{}", describe(&output));
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R1).
/// Promise class: durable invariant. The IPv6 loopback form of the IPv4 row,
/// on the outbound and the accepted stream, with the same
/// MEASURED/CLAIMED/GAP statement for `::1`.
#[test]
fn px11_option_ipv6_streams_read_back_each_option() {
    let (output, _path, _root) = readback("6");
    assert_eq!(output.status.code(), Some(0), "{}", describe(&output));
}

fn assert_computed_true_matches_literal(literal_selector: &str, computed_selector: &str) {
    let (literal, _, _literal_root) = readback(literal_selector);
    assert_eq!(literal.status.code(), Some(0), "{}", describe(&literal));
    let (computed, _, _computed_root) = readback(computed_selector);
    assert_eq!(
        computed.status.code(),
        literal.status.code(),
        "{computed_selector}: {}",
        describe(&computed)
    );
    assert_eq!(computed.stdout, literal.stdout);
    assert_eq!(computed.stderr, literal.stderr);
}

/// Promise class: durable invariant. MEASURED: the IPv4 readback cycle exits
/// and produces the same output when `eq_int` supplies the True set operand.
/// CLAIMED: the interpreter accepts a primitive result as the option operand.
/// THE GAP: the kernel readback evidence is the same as in the literal row.
#[test]
fn px11_option_ipv4_streams_read_back_computed_true() {
    assert_computed_true_matches_literal("4", "4c");
}

/// The IPv6 counterpart to `px11_option_ipv4_streams_read_back_computed_true`.
#[test]
fn px11_option_ipv6_streams_read_back_computed_true() {
    assert_computed_true_matches_literal("6", "6c");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R4).
/// Promise class: durable invariant. MEASURED: under Net Unix plus FS AFull,
/// on the Unix outbound stream and the stream accepted from it, set and get
/// of NoDelay and KeepAlive each return ResourceHostIO InvalidInput, and the
/// program exits 0; the listener's pathname exists, so the streams were
/// real. CLAIMED: an option on a Unix stream refuses by the typed error
/// before any syscall. THE GAP: the CLI counts no syscalls; the zero-leaf
/// order is the host-unit row
/// `unix_streams_unknown_codes_revocation_and_release_refuse_before_any_leaf`.
/// AC-3 M-fit removes the fit check and this row exits 95: the NoDelay leaf
/// is reached and its ENOTSUP arrives as ResourceHostIO IOError.Unsupported,
/// by the host's canonical errno mapping.
#[test]
fn px11_option_unix_streams_refuse_both_options() {
    let (output, path, _root) = readback("unix");
    assert_eq!(output.status.code(), Some(0), "{}", describe(&output));
    assert!(path.exists(), "the Unix listener was bound");
}

fn reuse(mode: &str) -> (Output, PathBuf, tempfile::TempDir) {
    let (root, canonical, path) = root_with_path("reusable.sock");
    let output = run(
        "px11_option_reuse.ken",
        &canonical,
        &[mode, path.to_str().unwrap()],
    );
    (output, path, root)
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R2).
/// Promise class: durable invariant. MEASURED: in one process, a reusable
/// IPv4 listener on port zero accepts one connection, the accepted stream is
/// released before the client and the listener after both, and a second
/// reusable listener on the same port is acquired (exit 0); the twin with
/// both listeners plain, and the mixed run with a plain first listener and
/// a reusable second, each exit 98, the classified ResourceHostIO
/// (IOError.Other 98). CLAIMED: address reuse rebinds a port a closed
/// connection left behind exactly when the closed connection came from a
/// reusable listener and the rebinding listener is reusable. THE GAP: the
/// rows do not read TIME_WAIT; that the released server side is in
/// TIME_WAIT is the Architect's measured premise for this release order.
/// AC-3 M-order sets the option after bind() and the rebind arm exits 98.
#[test]
fn px11_option_reusable_listener_rebinds_only_with_reuse_on_both_sides() {
    for (mode, expected) in [("rr", 0), ("pp", 98), ("pr", 98)] {
        let (output, _path, _root) = reuse(mode);
        assert_eq!(output.status.code(), Some(expected), "{mode}: {}", describe(&output));
    }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R3).
/// Promise class: durable invariant. MEASURED: a second reusable listener on
/// the port of a live reusable listener exits 98, the classified
/// ResourceHostIO (IOError.Other 98). CLAIMED: address reuse never admits a
/// second listener on a live listener's port. THE GAP: IPv4 only.
#[test]
fn px11_option_reusable_listener_never_takes_a_live_port() {
    let (output, _path, _root) = reuse("live");
    assert_eq!(output.status.code(), Some(98), "{}", describe(&output));
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R5).
/// Promise class: durable invariant. MEASURED: under Net Unix plus FS AFull,
/// a reusable listener on a Unix path beneath the root exits 22, the
/// classified ResourceHostIO InvalidInput, and no inode exists at the path.
/// CLAIMED: the reusable acquisition is IP only and its Unix refusal precedes
/// any syscall. THE GAP: the absent inode is the measured no-bind evidence;
/// the zero-leaf order is the host-unit row
/// `reusable_listener_refuses_unix_and_sets_reuse_only_on_its_own_acquisition`.
/// AC-3 M-unix-reuse removes the refusal and this row exits 0 with the inode.
#[test]
fn px11_option_reusable_listener_refuses_unix_without_inode() {
    let (output, path, _root) = reuse("unix");
    assert_eq!(output.status.code(), Some(22), "{}", describe(&output));
    assert!(
        std::fs::symlink_metadata(&path).is_err(),
        "a refused reusable Unix listen must not create an inode"
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R6).
/// Promise class: durable invariant. MEASURED: a program with no Net
/// declaration whose main visits Net and calls the reusable listener is
/// refused by entrypoint admission, `error[X0008]` invalid entrypoint
/// 'main', with exit 1 and no inode at the Unix path. Its admitted twin,
/// `px11_option_no_net_twin.ken`, identical but for declaring `Net Unix`,
/// passes admission, runs main, and exits 22, the classified InvalidInput the
/// reusable listener returns for a Unix address, with no X0008 diagnostic.
/// CLAIMED: without a Net grant the program never reaches main, so no
/// option-family acquisition is reachable. THE GAP: the no-inode check
/// alone cannot separate the two, because the reached Unix refusal creates
/// no inode either; the X0008 assertion and the twin's exit 22 do. The
/// run-time CapabilityDenied without a grant is the host-unit
/// reusable-listener row.
#[test]
fn px11_option_program_without_net_is_refused_before_listen() {
    let (_root, canonical, path) = root_with_path("never.sock");
    let output = run("px11_option_no_net.ken", &canonical, &[path.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{}", describe(&output));
    assert!(
        stderr.contains("error[X0008]") && stderr.contains("invalid entrypoint 'main'"),
        "refused by entrypoint admission: {}",
        describe(&output)
    );
    assert!(std::fs::symlink_metadata(&path).is_err(), "no listen ran");

    // The admitted twin differs only in declaring Net Unix, and reaches main.
    let admitted = run("px11_option_no_net_twin.ken", &canonical, &[path.to_str().unwrap()]);
    assert_eq!(admitted.status.code(), Some(22), "the twin reaches main: {}", describe(&admitted));
    assert!(
        !String::from_utf8_lossy(&admitted.stderr).contains("X0008"),
        "the twin passes admission: {}",
        describe(&admitted)
    );
    assert!(std::fs::symlink_metadata(&path).is_err(), "the refused Unix listen leaves no inode");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R7).
/// Promise class: durable invariant. MEASURED: a program applying
/// set_stream_option to a Resource ResourceKind.SocketListener is refused
/// at elaboration with a K0004 kernel TypeMismatch, it never runs (no inode
/// at the listener path it would bind), and a native build of it emits no
/// artifact. The well-typed twin, the same call on a SocketStream, is the
/// readback fixture, which elaborates and runs. CLAIMED: option calls on a listener are excluded by
/// type. THE GAP: the diagnostic prints kernel identities, not kind names,
/// so the row does not pin which kinds mismatched; one wrong kind, and the
/// datagram exclusion is the same index and is not separately run.
#[test]
fn px11_option_call_on_listener_fails_elaboration() {
    let (_root, canonical, path) = root_with_path("typed.sock");
    let output = run("px11_option_listener_type.ken", &canonical, &[path.to_str().unwrap()]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{}", describe(&output));
    assert!(
        stderr.contains("error[K0004]") && stderr.contains("TypeMismatch"),
        "an elaboration type mismatch: {}",
        describe(&output)
    );
    assert!(std::fs::symlink_metadata(&path).is_err(), "the program never ran");
    let work = tempfile::tempdir().unwrap();
    let (built, build_dir) = native_build("px11_option_listener_type.ken", work.path());
    assert_ne!(built.status.code(), Some(0), "{}", describe(&built));
    let produced = std::fs::read_dir(&build_dir).map(|entries| entries.count()).unwrap_or(0);
    assert_eq!(produced, 0, "a refused build emits no artifact");
}

/// Builds `name` natively once per test process and returns the artifact.
fn native_artifact(name: &'static str, cell: &'static OnceLock<PathBuf>) -> &'static Path {
    cell.get_or_init(|| {
        let work = tempfile::tempdir().unwrap().keep();
        let (output, build_dir) = native_build(name, &work);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{name}: {}",
            describe(&output)
        );
        let artifact = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
        assert!(
            artifact.starts_with(&build_dir) && artifact.is_file(),
            "{name}: {artifact:?}"
        );
        artifact
    })
}

static INLINE_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static INLINE_UNIX_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static INLINE_FALSE_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static INLINE_KEEPALIVE_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static INLINE_ACCEPTED_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static INLINE_UNIX_KEEPALIVE_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static CARRIED_ENABLED_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static OPTION_INVOCATION_RETURN_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static STREAM_INVOCATION_RETURN_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();
static REUSE_ARTIFACT: OnceLock<PathBuf> = OnceLock::new();

/// Runs `name` natively and on the interpreter with `selector` and a Unix
/// path named `leaf`, each lane in a fresh root. Asserts the two lanes agree
/// on exit status, stdout, stderr and whether an inode exists at the path, and that
/// the status is `expected`. Returns whether the inode exists.
fn assert_lane_parity(
    name: &'static str,
    cell: &'static OnceLock<PathBuf>,
    leaf: &str,
    selector: &str,
    expected: i32,
) -> bool {
    let artifact = native_artifact(name, cell);
    let (_native_root, native_cwd, native_path) = root_with_path(leaf);
    let native = Command::new(artifact)
        .arg0(ARGV0)
        .current_dir(&native_cwd)
        .args([selector, native_path.to_str().unwrap()])
        .output()
        .expect("run the native artifact");
    let (_interp_root, interp_cwd, interp_path) = root_with_path(leaf);
    let interp = run(
        name,
        &interp_cwd,
        &[ARGV0, selector, interp_path.to_str().unwrap()],
    );
    let native_inode = std::fs::symlink_metadata(&native_path).is_ok();
    let interp_inode = std::fs::symlink_metadata(&interp_path).is_ok();
    assert_eq!(
        (native.status.code(), &native.stdout, &native.stderr, native_inode),
        (interp.status.code(), &interp.stdout, &interp.stderr, interp_inode),
        "{name} {selector}: native {} / interpreter {}",
        describe(&native),
        describe(&interp)
    );
    assert_eq!(
        interp.status.code(),
        Some(expected),
        "{name} {selector}: {}",
        describe(&interp)
    );
    interp_inode
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native readback).
/// Promise class: durable invariant. MEASURED: on an IPv4 loopback outbound
/// stream, the straight-line fixture reads NoDelay False, sets it True with
/// a literal passed through `set_stream_option`, and reads it True; native
/// and interpreter both exit 0 with empty stdout. CLAIMED: the native
/// OptionGet and OptionSet lowering writes and reads the host's value as the
/// interpreter does. THE GAP: NoDelay on the outbound stream only; KeepAlive,
/// the accepted stream and the False set are interpreter-only here (the
/// readback rows above). Here `enabled` reaches the seat as a specialized
/// literal: flipping that arm of `wire_bool_seat` makes the native lane exit
/// 14, and flipping its carried arm does not. The carried arm is the
/// carried-`enabled` rows below. The InvocationReturn rows separately pin
/// the option-chain shape.
#[test]
fn px11_option_ipv4_stream_reads_back_a_set_option_on_both_lanes() {
    assert_lane_parity("px11_option_inline.ken", &INLINE_ARTIFACT, "l.sock", "4", 0);
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native readback).
/// Promise class: durable invariant. The IPv6 loopback form of the IPv4
/// row, with the same MEASURED/CLAIMED/GAP statement for `::1`.
#[test]
fn px11_option_ipv6_stream_reads_back_a_set_option_on_both_lanes() {
    assert_lane_parity("px11_option_inline.ken", &INLINE_ARTIFACT, "l.sock", "6", 0);
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 and the readback seed.
/// Promise class: durable invariant. MEASURED: a fresh IPv4 outbound NoDelay
/// reads False, then True after a True set, and False after a False set.
/// CLAIMED: the native lane clears the option when asked, as the interpreter
/// does. THE GAP: this pins a specialized False on one stream and option,
/// not carried False. Omitting the False set or encoding it as 1 leaves
/// the preceding True in force and fails the last readback (exit 17).
#[test]
fn px11_option_ipv4_stream_reads_back_a_cleared_option_on_both_lanes() {
    assert_lane_parity(
        "px11_option_inline_false.ken",
        &INLINE_FALSE_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 and the readback seed.
/// Promise class: durable invariant. MEASURED: outbound IPv4 KeepAlive
/// reads False when fresh and True after a True set, on both lanes.
/// CLAIMED: the KeepAlive request and response survive native lowering.
/// THE GAP: a consistent swap with NoDelay can pass this round trip. The
/// host test `stream_options_read_back_the_kernel_value_on_every_ip_stream`
/// distinguishes the kernel option identities independently.
#[test]
fn px11_option_ipv4_stream_reads_back_keepalive_on_both_lanes() {
    assert_lane_parity(
        "px11_option_inline_keepalive.ken",
        &INLINE_KEEPALIVE_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// Same durable invariant and identity boundary as the IPv4 row, on `::1`.
#[test]
fn px11_option_ipv6_stream_reads_back_keepalive_on_both_lanes() {
    assert_lane_parity(
        "px11_option_inline_keepalive.ken",
        &INLINE_KEEPALIVE_ARTIFACT,
        "l.sock",
        "6",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 and the readback seed.
/// Promise class: durable invariant. MEASURED: the IPv4 listener's accepted
/// stream reads NoDelay False, sets it True and reads True, on both lanes.
/// CLAIMED: the native lane admits and uses an accepted resource for set
/// and get. THE GAP: NoDelay and IPv4 only; this does not independently
/// detect a consistent substitution of the other end of the stream pair.
#[test]
fn px11_option_accepted_ipv4_stream_reads_back_nodelay_on_both_lanes() {
    assert_lane_parity(
        "px11_option_inline_accepted.ken",
        &INLINE_ACCEPTED_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1 R4).
/// Promise class: durable invariant. MEASURED: the Unix pair is bound and
/// KeepAlive get and set each return ResourceHostIO InvalidInput.
/// CLAIMED: the native lane preserves the typed refusal, not the host OS's
/// Unix SO_KEEPALIVE behavior. THE GAP: outbound only, and the host fit
/// test, not this CLI test, establishes that no syscall was attempted.
#[test]
fn px11_option_unix_stream_refuses_keepalive_on_both_lanes() {
    let bound = assert_lane_parity(
        "px11_option_inline_unix_keepalive.ken",
        &INLINE_UNIX_KEEPALIVE_ARTIFACT,
        "l.sock",
        "unix",
        0,
    );
    assert!(bound, "the Unix listener was bound");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native readback).
/// Promise class: durable invariant. MEASURED: on an IPv4 loopback outbound
/// stream, the fixture reads NoDelay False and then sets it to `not_bool` of
/// that read, so `enabled` is computed from a host response and reaches the
/// native OptionSet seat as a carried word; it then reads NoDelay True.
/// Native and interpreter both exit 0 with empty stdout. CLAIMED: the native
/// lowering writes a carried `enabled` with the value the program computed.
/// THE GAP: NoDelay on the outbound stream only, and only the True direction
/// of the carried value. AC-2's direction mutant, the carried arm of
/// `wire_bool_seat` returning the flipped payload, makes the native lane
/// exit 14 here, while the straight-line literal rows stay green.
#[test]
fn px11_option_ipv4_stream_sets_a_carried_enabled_on_both_lanes() {
    assert_lane_parity(
        "px11_option_carried_enabled.ken",
        &CARRIED_ENABLED_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native readback).
/// Promise class: durable invariant. The IPv6 loopback form of the IPv4
/// carried-`enabled` row, with the same MEASURED/CLAIMED/GAP statement for
/// `::1`.
#[test]
fn px11_option_ipv6_stream_sets_a_carried_enabled_on_both_lanes() {
    assert_lane_parity(
        "px11_option_carried_enabled.ken",
        &CARRIED_ENABLED_ARTIFACT,
        "l.sock",
        "6",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 and wall (b) AC-0.
/// Promise class: durable invariant. MEASURED: after reading NoDelay False,
/// a computed match returns a continuation that sets it to True and reads
/// it back on an IPv4 loopback stream. Both lanes exit 0 with equal output.
/// CLAIMED: the native lane runs the selected continuation as the interpreter
/// does. THE GAP: NoDelay on the outbound stream only; the fixture must
/// reach InvocationReturn rather than the value Construct arm. Removing the
/// producer record call discriminates those routes.
#[test]
fn px11_option_ipv4_invocation_return_resumes_on_both_lanes() {
    assert_lane_parity(
        "px11_option_invocation_return.ken",
        &OPTION_INVOCATION_RETURN_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// Same durable invariant and discriminator as the IPv4 row, on `::1`.
#[test]
fn px11_option_ipv6_invocation_return_resumes_on_both_lanes() {
    assert_lane_parity(
        "px11_option_invocation_return.ken",
        &OPTION_INVOCATION_RETURN_ARTIFACT,
        "l.sock",
        "6",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13 and wall (b) AC-0.
/// Promise class: durable invariant. MEASURED: after the IPv4 loopback local
/// address query succeeds, a computed match returns a continuation that runs
/// further queries; both lanes exit 0 with equal output, without an option
/// operation. CLAIMED: InvocationReturn preserves the pending continuation
/// independently of socket options. THE GAP: this pins only the measured
/// computed-match route; it says nothing about the Active or terminal-exit
/// arms. Removing the producer record call discriminates that route.
#[test]
fn px11_stream_ipv4_invocation_return_resumes_on_both_lanes() {
    assert_lane_parity(
        "px11_stream_invocation_return.ken",
        &STREAM_INVOCATION_RETURN_ARTIFACT,
        "l.sock",
        "4",
        0,
    );
}

/// Same durable invariant and discriminator as the IPv4 row, on `::1`.
#[test]
fn px11_stream_ipv6_invocation_return_resumes_on_both_lanes() {
    assert_lane_parity(
        "px11_stream_invocation_return.ken",
        &STREAM_INVOCATION_RETURN_ARTIFACT,
        "l.sock",
        "6",
        0,
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native R4).
/// Promise class: durable invariant. MEASURED: on a Unix outbound stream,
/// the straight-line mirror fixture's get and then set of NoDelay each
/// return ResourceHostIO InvalidInput; native and interpreter both exit 0
/// and both leave the listener's inode, so the streams were real. CLAIMED:
/// the native lane carries the host's typed refusal of an option on a Unix
/// stream as the interpreter does. THE GAP: NoDelay on the outbound stream
/// only; a get or set that succeeded, or refused by another cause, would
/// exit 20, 24, or the refusal's code.
#[test]
fn px11_option_unix_stream_refuses_get_and_set_on_both_lanes() {
    let bound = assert_lane_parity(
        "px11_option_inline_unix.ken",
        &INLINE_UNIX_ARTIFACT,
        "l.sock",
        "unix",
        0,
    );
    assert!(bound, "the Unix listener was bound");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native R2 and R3).
/// Promise class: durable invariant. MEASURED: the reuse fixture's native
/// artifact and the interpreter agree on every IPv4 mode: rr 0, pp 98,
/// pr 98 and live 98. CLAIMED: the native NetListenReusable lowering sets
/// address reuse exactly as the interpreter does. THE GAP: the interpreter
/// rows' TIME_WAIT premise stands; IPv4 only.
fn px11_option_reusable_listener_modes_agree_on_both_lanes() {
    for (mode, expected) in [("rr", 0), ("pp", 98), ("pr", 98), ("live", 98)] {
        assert_lane_parity(
            "px11_option_reuse.ken",
            &REUSE_ARTIFACT,
            "reusable.sock",
            mode,
            expected,
        );
    }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2 (AC-1, native R5).
/// Promise class: durable invariant. MEASURED: a reusable listener on a Unix
/// path exits 22 on both lanes, and neither lane leaves an inode. CLAIMED:
/// the native reusable acquisition refuses a Unix address before any bind,
/// as the interpreter does. THE GAP: the zero-leaf order is the host-unit
/// row.
fn px11_option_reusable_listener_refuses_unix_on_both_lanes() {
    let bound = assert_lane_parity(
        "px11_option_reuse.ken",
        &REUSE_ARTIFACT,
        "reusable.sock",
        "unix",
        22,
    );
    assert!(
        !bound,
        "a refused reusable Unix listen must not create an inode"
    );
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
/// `px11_option_reuse.ken`; each row runs in its own fresh roots on both
/// lanes, and every row runs even when an earlier one fails.
#[test]
fn px11_option_reusable_listener_lane_rows_share_one_native_build() {
    native_artifact("px11_option_reuse.ken", &REUSE_ARTIFACT);
    run_cases(&[
        (
            "modes",
            px11_option_reusable_listener_modes_agree_on_both_lanes,
        ),
        (
            "unix",
            px11_option_reusable_listener_refuses_unix_on_both_lanes,
        ),
    ]);
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.2; PX10-NATIVE-BRANCH-ALTERNATIVES
/// AC-2b and AC-2g.
/// Promise class: transition sentinel, retired when PX10-NATIVE-SPAWN-PARITY
/// Increment B2 removes the producer-alternative-set containment, after which
/// this fixture's native build is expected to succeed and this row turns red
/// for review. MEASURED: native-building `px11_option_readback.ken`, whose
/// procs take a `next : HostIO` continuation and call it from match arms,
/// exits 1 with the typed N0003 `PendingCallAdmission` refusal
/// `ProducerHasAlternativeSet`, empty stdout and no artifact. CLAIMED: the
/// native lane refuses this shape at build time by a typed cause and never
/// miscompiles it. THE GAP: the producer named is incidental and not pinned.
#[test]
fn px11_option_readback_native_build_refuses_producer_alternative_set() {
    let work = tempfile::tempdir().unwrap();
    let (output, build_dir) = native_build("px11_option_readback.ken", work.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{}", describe(&output));
    let refusal = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("no diagnostic: {stderr}"));
    assert!(
        refusal.starts_with("error[N0003]")
            && refusal.contains("PendingCallAdmission")
            && refusal.ends_with("ProducerHasAlternativeSet"),
        "the typed producer-alternative-set refusal: {refusal}"
    );
    assert!(output.stdout.is_empty(), "{}", describe(&output));
    let produced = std::fs::read_dir(&build_dir)
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(produced, 0, "a refused build emits no artifact");
}
