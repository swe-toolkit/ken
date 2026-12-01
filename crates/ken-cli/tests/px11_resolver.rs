//! Spec 38 §1.13.3, PX11 injected name resolver. Each interpreter row reaches
//! the checked Ken surface, the runner's grant-time table read, the reference
//! interpreter and the shared host dispatcher. Listeners are held by this
//! harness, outside the program, so the row observes which address a
//! program-side connection reached. The native table rows exercise carried
//! CarriedConstructorDispatch at NetConnect Argument(0): address_at passes
//! the resolver's own address, not a rebuilt or substituted address.
//! THE GAP: directly passing the head of a Cons as a specialized dynamic
//! constructor still fails closed at NetConnect; that shape is out of scope.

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
    run_source(&fixture(name), cwd, arguments)
}

fn run_source(source: &Path, cwd: &Path, arguments: &[&str]) -> Output {
    let mut all = vec!["run", source.to_str().unwrap(), "--"];
    all.extend_from_slice(arguments);
    ken(cwd, &all)
}

fn native_build(name: &str, work: &Path) -> (Output, PathBuf) {
    native_build_source(&fixture(name), work)
}

fn native_build_source(source: &Path, work: &Path) -> (Output, PathBuf) {
    let build_dir = tempfile::tempdir_in(work).expect("private native output directory");
    let profile = work.join("px11-profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(source)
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
#[test]
fn px11_resolver_table_answers_in_file_order_and_reaches_the_head_listener() {
    let (_root, cwd) = root_with_table("px11-resolver.hosts", AC1_TABLE);
    let (head, second, port) = listener_pair();
    let port = port.to_string();
    for (index, at_head) in [("0", true), ("1", false)] {
        let output = run("px11_resolver_table.ken", &cwd, &[index, &port, "SVC"]);
        assert_eq!(
            output.status.code(),
            Some(22),
            "element {index}: {}",
            describe(&output)
        );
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
#[test]
fn px11_resolver_absent_name_is_not_found() {
    let (_root, cwd) = root_with_table("px11-resolver.hosts", AC1_TABLE);
    let (head, second, port) = listener_pair();
    let output = run(
        "px11_resolver_table.ken",
        &cwd,
        &["0", &port.to_string(), "nosuch"],
    );
    assert_eq!(output.status.code(), Some(40), "{}", describe(&output));
    assert!(
        !reached(&head) && !reached(&second),
        "no connection was made"
    );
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
    assert_eq!(
        admitted.status.code(),
        Some(22),
        "the twin reaches main: {}",
        describe(&admitted)
    );
    assert!(
        !String::from_utf8_lossy(&admitted.stderr).contains("X0008"),
        "{}",
        describe(&admitted)
    );

    // The opposite authority axis: a Net class does not stand in for the
    // Resolve family. Byte-identical to the no-grant program but for
    // `, Net Loopback`, and refused at admission the same way.
    let net_only = run("px11_resolver_net_no_resolve.ken", &cwd, &[]);
    let net_stderr = String::from_utf8_lossy(&net_only.stderr);
    assert_eq!(
        net_only.status.code(),
        Some(1),
        "Net only: {}",
        describe(&net_only)
    );
    assert!(
        net_stderr.contains("error[X0008]") && net_stderr.contains("invalid entrypoint 'main'"),
        "Net without Resolve is refused by entrypoint admission: {}",
        describe(&net_only)
    );

    std::fs::remove_file(cwd.join("t.hosts")).unwrap();
    let missing = run("px11_resolver_no_grant_twin.ken", &cwd, &[]);
    assert_eq!(
        missing.status.code(),
        Some(40),
        "missing table: {}",
        describe(&missing)
    );
    std::fs::write(cwd.join("t.hosts"), b"10.0.0.1 svc\n10.0.0.01 other\n").unwrap();
    let malformed = run("px11_resolver_no_grant_twin.ken", &cwd, &[]);
    assert_eq!(
        malformed.status.code(),
        Some(41),
        "malformed table: {}",
        describe(&malformed)
    );
}

/// SOURCE: spec/30-surface/38-ffi-io.md §1.13.3 (the declaration).
/// Promise class: durable invariant. MEASURED: `ken check` refuses a header
/// whose Resolve source word is not `Table` (InvalidCapabilityAuthority for
/// family Resolve), a second Resolve declaration
/// (DuplicateCapabilityFamily), a
/// table path that is not absolute, `./` or `~/`, and a Resolve Table with
/// no path; the same header with `Resolve Table "./t.hosts"` checks.
/// CLAIMED: the parser admits exactly the ruled spelling. THE GAP: only
/// the header is varied; the body uses just the prelude and does not test
/// entrypoint admission or catalog discovery.
#[test]
fn px11_resolver_declaration_admits_only_the_table_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let body = "const declaration_probe : Nat = Zero\n";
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
        (
            r#"program capabilities FS APartial, Resolve Table"#,
            "Resolve Table needs a table path",
        ),
    ] {
        let output = check(header);
        assert_ne!(
            output.status.code(),
            Some(0),
            "{header}: {}",
            describe(&output)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{header}: expected {expected:?}: {}",
            describe(&output)
        );
    }
}

fn built_artifact((build, dir): (Output, PathBuf)) -> PathBuf {
    assert_eq!(build.status.code(), Some(0), "{}", describe(&build));
    let artifact = PathBuf::from(std::str::from_utf8(&build.stdout).unwrap().trim());
    assert!(
        artifact.starts_with(&dir) && artifact.is_file(),
        "{artifact:?}"
    );
    artifact
}

fn run_native(artifact: &Path, cwd: &Path, arguments: &[&str]) -> Output {
    Command::new(artifact)
        .current_dir(cwd)
        .args(arguments)
        .output()
        .unwrap()
}

fn observe(output: &Output) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    (
        output.status.code(),
        output.stdout.clone(),
        output.stderr.clone(),
    )
}

fn assert_source_parity(source: &str, cwd: &Path, expected: i32) {
    let reference = run(source, cwd, &[]);
    let artifact = built_artifact(native_build(source, cwd));
    let native = run_native(&artifact, cwd, &[]);
    assert_eq!(observe(&reference), (Some(expected), vec![], vec![]));
    assert_eq!(observe(&native), observe(&reference), "{source}");
}

/// Spec 38 §1.13.3; durable invariant. MEASURED: the formerly refusing
/// caller counts three answers on both lanes. CLAIMED: Resolve permits
/// calls without Net. THE GAP: the connection test observes the addresses.
#[test]
fn px11_resolver_granted_caller_has_native_parity() {
    let (_root, cwd) = root_with_table("t.hosts", NATIVE_TABLE);
    assert_source_parity("px11_resolver_no_grant_twin.ken", &cwd, 23);
}

/// Spec 38 §1.13.3; durable invariant. MEASURED: a declaration-only program
/// runs on both lanes with its table absent. CLAIMED: load failure does not
/// fail init. THE GAP: no ResolveName operation consumes the load result.
#[test]
fn px11_resolver_declaration_only_survives_missing_table_on_both_lanes() {
    let root = tempfile::tempdir().unwrap();
    assert_source_parity("px11_resolver_declared_only.ken", root.path(), 0);
}

const NATIVE_TABLE: &[u8] = b"127.0.0.3 svc\n::1 svc\n127.0.0.2 svc alias\n";
const TABLE_NAME: &str = "px11-resolver.hosts";

fn parity_listeners() -> ([TcpListener; 4], u16) {
    for _ in 0..32 {
        let head = TcpListener::bind("127.0.0.3:0").unwrap();
        let port = head.local_addr().unwrap().port();
        let (Ok(ipv6), Ok(last), Ok(decoy)) = (
            TcpListener::bind(("::1", port)),
            TcpListener::bind(("127.0.0.2", port)),
            TcpListener::bind(("127.0.0.1", port)),
        ) else {
            continue;
        };
        // The decoy also makes the fixed-loopback mutant observable as
        // exit 21 (one answer) rather than a connection failure.
        let listeners = [head, ipv6, last, decoy];
        for listener in &listeners {
            listener.set_nonblocking(true).unwrap();
        }
        return (listeners, port);
    }
    panic!("no port free across the IPv4 and IPv6 loopback listeners");
}

/// Spec 38 §1.13.3; durable invariant. MEASURED: exact exit and stdout on
/// both lanes, and which listener was reached, for each of the three
/// addresses and each refusal. CLAIMED: file order, IPv4/IPv6 addresses
/// and requested port, and the same typed errors. THE GAP: address bytes
/// are observed through delivery; raw wire bytes are pinned in ken-host.
#[test]
fn px11_resolver_native_table_preserves_answers_and_errors() {
    let (listeners, port) = parity_listeners();
    // Keep the generated source under the repo for catalog-root discovery,
    // but run both lanes in a fresh directory with the case's own table.
    let sources = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let source = sources.path().join("resolver.ken");
    let template = include_str!("fixtures/px11_resolver_native_table.ken");
    std::fs::write(&source, template.replace("__PORT__", &port.to_string())).unwrap();
    let build = tempfile::tempdir().unwrap();
    let mut cases = Vec::new();
    for (label, table, argc, status, index) in [
        ("first IPv4", Some(NATIVE_TABLE), 1, 23, Some(0)),
        ("IPv6", Some(NATIVE_TABLE), 2, 23, Some(1)),
        ("last IPv4", Some(NATIVE_TABLE), 3, 23, Some(2)),
        ("absent name", Some(NATIVE_TABLE), 4, 40, None),
        ("invalid name", Some(NATIVE_TABLE), 5, 45, None),
        (
            "malformed table",
            Some(&b"bad-address svc\n"[..]),
            1,
            45,
            None,
        ),
        ("IsDirectory read error", None, 1, 46, None),
    ] {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(TABLE_NAME);
        match table {
            Some(bytes) => std::fs::write(path, bytes).unwrap(),
            None => std::fs::create_dir(path).unwrap(),
        }
        let args = vec!["select"; argc];
        let reference = run_source(&source, root.path(), &args);
        let hits = listeners.each_ref().map(reached);
        let expected = std::array::from_fn(|i| Some(i) == index);
        assert_eq!(
            observe(&reference),
            (Some(status), vec![], vec![]),
            "{label}"
        );
        assert_eq!(hits, expected, "{label}: interpreter listener selection");
        eprintln!("{label}: interpreter exit {status}, listeners {hits:?}");
        cases.push((label, root, args, reference, expected));
    }
    let artifact = built_artifact(native_build_source(&source, build.path()));
    let mut failures = Vec::new();
    for (label, root, args, reference, expected) in cases {
        let native = run_native(&artifact, root.path(), &args);
        let hits = listeners.each_ref().map(reached);
        eprintln!("{label}: native {}, listeners {hits:?}", describe(&native));
        if observe(&native) != observe(&reference) || hits != expected {
            failures.push(format!(
                "{label}: {} listeners {hits:?}; expected {} listeners {expected:?}",
                describe(&native),
                describe(&reference)
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Spec 38 §1.13.3; durable invariant. MEASURED: both lanes write a table
/// without svc, then count three svc answers. CLAIMED: the root grant reads
/// the table before main. THE GAP: this is the execution-start cwd case.
#[test]
fn px11_resolver_native_grant_keeps_table_after_overwrite() {
    let source = "px11_resolver_native_snapshot.ken";
    let build = tempfile::tempdir().unwrap();
    let artifact = built_artifact(native_build(source, build.path()));
    let (reference_root, cwd) = root_with_table(TABLE_NAME, NATIVE_TABLE);
    let reference = run(source, &cwd, &[]);
    let (_native_root, cwd) = root_with_table(TABLE_NAME, NATIVE_TABLE);
    let native = run_native(&artifact, &cwd, &[]);
    assert_eq!(observe(&reference), (Some(23), vec![], vec![]));
    assert_eq!(observe(&native), observe(&reference));
    for root in [reference_root.path(), cwd.as_path()] {
        assert_eq!(
            std::fs::read(root.join(TABLE_NAME)).unwrap(),
            b"127.0.0.9 other"
        );
    }
}
