//! Spec 38 §1.13.3, PX11 injected name resolver. Each interpreter row reaches
//! the checked Ken surface, the runner's grant-time table read, the reference
//! interpreter and the shared host dispatcher. Listeners are held by this
//! harness, outside the program, so the row observes which address a
//! program-side connection reached. The native lane refuses resolution at
//! build time.

use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The ruled AC-1 table: file order is not sorted, `svc` is carried in the
/// first and third lines, and the third carries it in the first of two name
/// positions.
const AC1_TABLE: &[u8] = b"127.0.0.3 svc\n::1 other\n127.0.0.2 svc alias\n";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn ken(cwd: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .args(arguments)
        .output()
        .expect("invoke ken")
}

fn run(name: &str, cwd: &Path, arguments: &[&str]) -> Output {
    let source = fixture(name);
    let mut all = vec!["run", source.to_str().unwrap(), "--"];
    all.extend_from_slice(arguments);
    ken(cwd, &all)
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

/// A fresh canonical working directory holding `table` at `leaf`.
fn root_with_table(leaf: &str, table: &[u8]) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::Builder::new()
        .prefix("ken-px11-resolve-")
        .tempdir_in("/tmp")
        .unwrap();
    let canonical = std::fs::canonicalize(root.path()).unwrap();
    std::fs::write(canonical.join(leaf), table).unwrap();
    (root, canonical)
}

/// Nonblocking listeners at 127.0.0.3:p and 127.0.0.2:p for one port p that
/// the kernel chose for the first; p is never a fixed number.
fn listener_pair() -> (TcpListener, TcpListener, u16) {
    for _ in 0..32 {
        let head = TcpListener::bind("127.0.0.3:0").expect("bind 127.0.0.3");
        let port = head.local_addr().unwrap().port();
        if let Ok(second) = TcpListener::bind(("127.0.0.2", port)) {
            head.set_nonblocking(true).unwrap();
            second.set_nonblocking(true).unwrap();
            return (head, second, port);
        }
    }
    panic!("no port free on both 127.0.0.3 and 127.0.0.2");
}

/// Whether a completed connection is queued on `listener`. The program has
/// already exited, so a queued connection is one it made.
fn reached(listener: &TcpListener) -> bool {
    match listener.accept() {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::WouldBlock => false,
        Err(error) => panic!("accept failed: {error}"),
    }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (AC-1 table row).
/// Promise class: durable invariant. MEASURED: with the ruled table
/// `127.0.0.3 svc`, `::1 other`, `127.0.0.2 svc alias` and harness listeners
/// at 127.0.0.3:p and 127.0.0.2:p, resolving `SVC` with port p answers a
/// two-element list (exit 22 = 20 + length); connecting to element 0
/// reaches only the 127.0.0.3 listener, element 1 reaches only the
/// 127.0.0.2 listener, and element 2 is absent (exit 42). CLAIMED: the
/// answer is exactly [127.0.0.3:p, 127.0.0.2:p] — file order, not sorted,
/// the case-insensitive match and both name positions — with the requested
/// port, and connecting to the head reaches a local listener. THE GAP: the
/// address bytes are observed through where a connection lands, not read
/// back; the in-memory list is pinned by the host rows.
/// AC-2 (carried name answers [127.0.0.1:port]) reddens this row.
#[test]
fn px11_resolver_table_answers_in_file_order_and_reaches_the_head_listener() {
    let (_root, cwd) = root_with_table("px11-resolver.hosts", AC1_TABLE);
    let (head, second, port) = listener_pair();
    let port = port.to_string();
    for (index, at_head) in [("0", true), ("1", false)] {
        let output = run("px11_resolver_table.ken", &cwd, &[index, &port, "SVC"]);
        assert_eq!(output.status.code(), Some(22), "element {index}: {}", describe(&output));
        assert_eq!(reached(&head), at_head, "element {index} at 127.0.0.3");
        assert_eq!(reached(&second), !at_head, "element {index} at 127.0.0.2");
    }
    let past_end = run("px11_resolver_table.ken", &cwd, &["2", &port, "SVC"]);
    assert_eq!(past_end.status.code(), Some(42), "{}", describe(&past_end));
    assert!(!reached(&head) && !reached(&second), "no third connection");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (AC-1 absent-name row).
/// Promise class: durable invariant. MEASURED: resolving `nosuch` through
/// the same table takes the ResourceHostIO NotFound arm (exit 40) and
/// neither harness listener receives a connection. CLAIMED: a name the
/// table does not carry is NotFound. THE GAP: that resolution creates no
/// socket is measured at the host level, where the resource table is
/// observed unchanged; here only the absence of a connection is observed.
/// AC-2 leaves this row green.
#[test]
fn px11_resolver_absent_name_is_not_found() {
    let (_root, cwd) = root_with_table("px11-resolver.hosts", AC1_TABLE);
    let (head, second, port) = listener_pair();
    let output = run("px11_resolver_table.ken", &cwd, &["0", &port.to_string(), "nosuch"]);
    assert_eq!(output.status.code(), Some(40), "{}", describe(&output));
    assert!(!reached(&head) && !reached(&second), "no connection was made");
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (AC-1 admission twin).
/// Promise class: durable invariant. MEASURED: `px11_resolver_no_grant.ken`,
/// which declares only `FS APartial` and whose main visits Resolve, exits 1
/// with `error[X0008]` invalid entrypoint 'main'. So does
/// `px11_resolver_net_no_resolve.ken`, byte-identical but for
/// `, Net Loopback`. The twin, byte-identical but for
/// `, Resolve Table "./t.hosts"` and declaring no Net class, passes
/// admission and exits 22 (20 + the two `svc` lines of its table) with no
/// X0008. With the table absent the twin exits 40, the fixed NotFound load
/// failure; with a malformed table it exits 41. CLAIMED: a program without
/// the resolver grant never reaches main, whatever Net class it declares,
/// and the resolver needs no Net class. THE GAP: the twin's exit is
/// computed from the answer, so a twin that ran and failed is
/// distinguishable from one that was admitted and resolved. An admission
/// mutant that grants `Resolve` whenever a Net class is declared reddens
/// the Net-only arm.
#[test]
fn px11_resolver_program_without_grant_is_refused_before_main() {
    let (_root, cwd) = root_with_table("t.hosts", b"10.0.0.1 svc\n# x\n10.0.0.2 SVC\n");
    let refused = run("px11_resolver_no_grant.ken", &cwd, &[]);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(1), "{}", describe(&refused));
    assert!(
        stderr.contains("error[X0008]") && stderr.contains("invalid entrypoint 'main'"),
        "refused by entrypoint admission: {}",
        describe(&refused)
    );
    let admitted = run("px11_resolver_no_grant_twin.ken", &cwd, &[]);
    assert_eq!(admitted.status.code(), Some(22), "the twin reaches main: {}", describe(&admitted));
    assert!(!String::from_utf8_lossy(&admitted.stderr).contains("X0008"), "{}", describe(&admitted));

    // The opposite authority axis: a Net class does not stand in for the
    // Resolve family. Byte-identical to the no-grant program but for
    // `, Net Loopback`, and refused at admission the same way.
    let net_only = run("px11_resolver_net_no_resolve.ken", &cwd, &[]);
    let net_stderr = String::from_utf8_lossy(&net_only.stderr);
    assert_eq!(net_only.status.code(), Some(1), "Net only: {}", describe(&net_only));
    assert!(
        net_stderr.contains("error[X0008]") && net_stderr.contains("invalid entrypoint 'main'"),
        "Net without Resolve is refused by entrypoint admission: {}",
        describe(&net_only)
    );

    std::fs::remove_file(cwd.join("t.hosts")).unwrap();
    let missing = run("px11_resolver_no_grant_twin.ken", &cwd, &[]);
    assert_eq!(missing.status.code(), Some(40), "missing table: {}", describe(&missing));
    std::fs::write(cwd.join("t.hosts"), b"10.0.0.1 svc\n10.0.0.01 other\n").unwrap();
    let malformed = run("px11_resolver_no_grant_twin.ken", &cwd, &[]);
    assert_eq!(malformed.status.code(), Some(41), "malformed table: {}", describe(&malformed));
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (the declaration).
/// Promise class: durable invariant. MEASURED: `ken check` refuses a header
/// whose Resolve source word is not `Table` (InvalidCapabilityAuthority for
/// family Resolve), a second Resolve declaration
/// (DuplicateCapabilityFamily), a
/// table path that is not absolute, `./` or `~/`, and a Resolve Table with
/// no path; the same header with `Resolve Table "./t.hosts"` checks.
/// CLAIMED: the parser admits exactly the ruled spelling. THE GAP: only
/// the header is varied; the body is a fixed one-line main.
#[test]
fn px11_resolver_declaration_admits_only_the_table_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let body = "\nimport Capability.Process.Exit (host_pure)\n\n\
        fn main (input : ProcessInput) (caps : ProgramCaps APartial)\n    \
        : HostIO APartial ExitCode =\n  host_pure APartial ExitCode ExitCode.Success\n";
    let check = |header: &str| {
        let path = dir.path().join("header.ken");
        std::fs::write(&path, format!("{header}\n{body}")).unwrap();
        ken(dir.path(), &["check", path.to_str().unwrap()])
    };
    let accepted = check(r#"program capabilities FS APartial, Resolve Table "./t.hosts""#);
    assert_eq!(accepted.status.code(), Some(0), "{}", describe(&accepted));
    for (header, expected) in [
        (
            r#"program capabilities FS APartial, Resolve System "./t.hosts""#,
            r#"InvalidCapabilityAuthority { family: "Resolve", authority: "System""#,
        ),
        (
            r#"program capabilities FS APartial, Resolve Table "./a", Resolve Table "./b""#,
            r#"DuplicateCapabilityFamily { family: "Resolve""#,
        ),
        (
            r#"program capabilities FS APartial, Resolve Table "t.hosts""#,
            "Resolve table path must be absolute or begin with './' or '~/'",
        ),
        (r#"program capabilities FS APartial, Resolve Table"#, "Resolve Table needs a table path"),
    ] {
        let output = check(header);
        assert_ne!(output.status.code(), Some(0), "{header}: {}", describe(&output));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{header}: expected {expected:?}: {}",
            describe(&output)
        );
    }
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (Native refusal).
/// Promise class: durable invariant. MEASURED: native-building the granted
/// admission twin, whose only native gap is `resolve_name`, fails with
/// N0001 "unsupported runtime-IR lowering: Effect: effect
/// <owner>::FSOp.2049 is a represented unavailable lane" and leaves no
/// artifact; native-building the declaration-only program succeeds and its
/// artifact runs with exit 0. CLAIMED: the native lane refuses resolution
/// at build time by a typed cause, and merely declaring Resolve still
/// builds and runs natively. THE GAP: the owner spelling is incidental and
/// is not pinned. The table program is not this row's subject: its argv
/// decimal parse is refused natively first, by an unrelated N0003
/// BoundaryCarrier cause.
#[test]
fn px11_resolver_program_refuses_native_build_by_typed_cause() {
    let work = tempfile::tempdir().unwrap();
    let (output, build_dir) = native_build("px11_resolver_no_grant_twin.ken", work.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{}", describe(&output));
    let refusal = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("no diagnostic: {stderr}"));
    assert!(refusal.starts_with("error[N0001]"), "typed lowering code: {refusal}");
    let reason = refusal
        .split_once("unsupported runtime-IR lowering: Effect: effect ")
        .unwrap_or_else(|| panic!("construct Effect: {refusal}"))
        .1;
    assert!(
        reason.ends_with("::FSOp.2049 is a represented unavailable lane"),
        "the refusal names ResolveName, 0x0801: {refusal}"
    );
    let produced = std::fs::read_dir(&build_dir).map(|entries| entries.count()).unwrap_or(0);
    assert_eq!(produced, 0, "a refused build emits no artifact");

    let (declared, declared_dir) = native_build("px11_resolver_declared_only.ken", work.path());
    assert_eq!(declared.status.code(), Some(0), "{}", describe(&declared));
    let artifact = PathBuf::from(String::from_utf8(declared.stdout.clone()).unwrap().trim());
    assert!(artifact.starts_with(&declared_dir) && artifact.is_file(), "{artifact:?}");
    let ran = Command::new(&artifact).current_dir(work.path()).output().unwrap();
    assert_eq!(ran.status.code(), Some(0), "{}", describe(&ran));
}
