//! NONTAIL diagnostic precedence, first-order drain, and carried-IH return.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Instant;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const FIELD_CLOSURE: &str = include_str!("fixtures/rt_native_nontail_ih/field_closure.ken");
const FIRST_ORDER: &str = include_str!("fixtures/rt_native_nontail_ih/first_order_drain.ken");
const P2: &str = include_str!("fixtures/rt_native_nested_inductive_recursion_trap/p2.ken");
const P9: &str = include_str!("fixtures/rt_native_nested_inductive_recursion_trap/p9.ken");

fn run(root: &Path, program: &Path, args: &[&str]) -> Output {
    Command::new("timeout")
        .args(["--kill-after=5s", "120s"])
        .arg(program)
        .args(args)
        .current_dir(root)
        .env_remove("RUST_MIN_STACK")
        .env_remove("RUST_TEST_THREADS")
        .output()
        .expect("run NONTAIL fixture command")
}

fn write_fixture(root: &Path, source: &str) {
    let source = source.replace(
        "PX10_CHILD_PROBE_PATH",
        env!("CARGO_BIN_EXE_px10-child-probe"),
    );
    fs::write(root.join("main.ken"), source).unwrap();
    fs::write(root.join("profile.json"), PROFILE).unwrap();
    fs::create_dir(root.join("artifacts")).unwrap();
}

fn ken(root: &Path, args: &[&str]) -> Output {
    run(root, Path::new(env!("CARGO_BIN_EXE_ken")), args)
}

fn native_build(root: &Path) -> Output {
    ken(
        root,
        &["native-build", "main.ken", "artifacts", "profile.json"],
    )
}

/// Transition sentinel for B2F: a stored continuation callee is still
/// unsupported. While it refuses, report the underlying Call diagnostic,
/// never a recursive-marker cleanup error in its place.
#[test]
fn stored_continuation_call_reports_the_lowering_error() {
    let started = Instant::now();
    let root = tempfile::tempdir().unwrap();
    write_fixture(root.path(), FIELD_CLOSURE);
    let output = native_build(root.path());
    eprintln!("stored continuation diagnostic: {:?}", started.elapsed());
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("error[N0001]"), "{stderr}");
    assert!(stderr.contains("Call: callee is not a closure"), "{stderr}");
    assert!(
        !stderr.contains("recursive invocation marker was not consumed"),
        "{stderr}"
    );
    assert!(fs::read_dir(root.path().join("artifacts"))
        .unwrap()
        .next()
        .is_none());
}

fn assert_drain_parity(fuel: &str, status: i32, expected_log: &[u8]) {
    let started = Instant::now();
    let root = tempfile::tempdir().unwrap();
    write_fixture(
        root.path(),
        &FIRST_ORDER.replace("NONTAIL_WITNESS_FUEL", fuel),
    );
    let checked = ken(root.path(), &["check", "main.ken"]);
    assert!(checked.status.success(), "{checked:?}");
    let interpreted = ken(root.path(), &["run", "main.ken"]);
    let built = native_build(root.path());
    assert!(built.status.success(), "{built:?}");
    let native = run(root.path(), &root.path().join("artifacts/ken-starter"), &[]);
    eprintln!("first-order drain fuel {fuel}: {:?}", started.elapsed());
    assert_eq!(interpreted.status.code(), Some(status), "{interpreted:?}");
    assert_eq!(
        interpreted.stdout, expected_log,
        "wrong operation order or count"
    );
    assert_eq!(
        (native.status, &native.stdout, &native.stderr),
        (interpreted.status, &interpreted.stdout, &interpreted.stderr),
    );
}

/// Durable invariant for this deterministic drain: the recursive fold logs
/// each read/freeze before handling it, and success distinguishes EOF from
/// an error or fuel exhaustion. This tests first-order state, not a carried IH.
#[test]
fn first_order_logging_fold_observes_eof() {
    assert_drain_parity(
        "(Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))",
        0,
        b"read\nfreeze\nread\n",
    );
}

fn assert_carried_ih_return(source: &str) {
    let root = tempfile::tempdir().unwrap();
    write_fixture(root.path(), source);
    let interpreted = ken(root.path(), &["run", "main.ken"]);
    let built = native_build(root.path());
    assert!(built.status.success(), "{built:?}");
    let native = run(root.path(), &root.path().join("artifacts/ken-starter"), &[]);
    assert_eq!(interpreted.status.code(), Some(12), "{interpreted:?}");
    assert_eq!(
        (native.status, &native.stdout, &native.stderr),
        (interpreted.status, &interpreted.stdout, &interpreted.stderr),
    );
}

/// Durable invariant, NONTAIL AC-1: the P2 caller must construct `Suc`
/// around the returned IH value. A tail jump loses that pending work.
#[test]
fn carried_ih_returns_to_pending_constructor_p2() {
    assert_carried_ih_return(P2);
}

/// Same obligation with the P9 constructor order. This is an independent
/// run through source preparation, object emission, and the executable.
#[test]
fn carried_ih_returns_to_pending_constructor_p9() {
    assert_carried_ih_return(P9);
}

/// Same program and child, changing only fold fuel: no EOF has been handled.
#[test]
fn first_order_logging_fold_refuses_exhaustion_before_eof() {
    assert_drain_parity("(Suc Zero)", 73, b"read\n");
}
