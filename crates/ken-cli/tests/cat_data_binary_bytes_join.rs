//! CAT-DATA-BINARY-BYTES-JOIN: what `bytes_join` of `Data.Binary.BytesJoin` gives
//! when it runs, under `ken run` and in a native program. Its law is checked in
//! `ken-elaborator`'s test of the same name.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Writes its arguments, joined. It is inside the checkout, so it finds the
/// catalog.
fn program() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cat_data_binary_bytes_join/join_arguments.ken")
}

/// The parts of each row. The last part is never empty, so a lost one is seen.
fn rows() -> Vec<Vec<String>> {
    let given = |parts: &[&str]| parts.iter().map(|part| part.to_string()).collect();
    vec![
        given(&[]),
        given(&["one"]),
        given(&["one", "two"]),
        given(&["", "two"]),
        given(&["one", "two", "three"]),
        given(&["one", "", "three"]),
        // Every seventh part is empty, and the others tell their places.
        (1..=1000)
            .map(|place| match place % 7 {
                0 => String::new(),
                _ => format!("{place};"),
            })
            .collect(),
    ]
}

/// Runs `command` with each row's parts as its last arguments.
fn joins(command: impl Fn() -> Command) {
    for parts in rows() {
        let output = command().args(&parts).output().unwrap();
        let errors = String::from_utf8_lossy(&output.stderr);
        let count = parts.len();
        assert_eq!(output.status.code(), Some(0), "{count} parts: {errors}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            parts.concat(),
            "{count} parts"
        );
    }
}

fn limited(seconds: &str, program: &Path) -> Command {
    let mut command = Command::new("timeout");
    command.arg(seconds).arg(program);
    command
}

/// AC-3. Promise class: durable invariant.
///
/// MEASURED: the octets written for 0, 1, 2, 3 and 1,000 parts, some of them
/// empty, against the same parts joined by Rust. CLAIMED: `bytes_join` keeps every
/// octet, in order, when it is evaluated. THE GAP: the parts are arguments, so none
/// holds a NUL octet.
#[test]
fn the_interpreter_joins_the_parts_in_order() {
    joins(|| {
        let mut command = limited("240s", Path::new(env!("CARGO_BIN_EXE_ken")));
        command.arg("run").arg(program()).arg("--");
        command
    });
}

/// AC-3. Promise class: durable invariant. The same rows on the native program.
#[test]
fn the_native_program_joins_the_parts_in_order() {
    let scratch = tempfile::tempdir().unwrap();
    let profile = scratch.path().join("profile.json");
    let artifact = scratch.path().join("native");
    std::fs::write(&profile, PROFILE).unwrap();
    let build = limited("900s", Path::new(env!("CARGO_BIN_EXE_ken")))
        .arg("native-build")
        .args([&program(), &artifact, &profile])
        .output()
        .unwrap();
    let errors = String::from_utf8_lossy(&build.stderr);
    assert_eq!(build.status.code(), Some(0), "native-build: {errors}");
    joins(|| limited("60s", &artifact.join("ken-starter")));
}
