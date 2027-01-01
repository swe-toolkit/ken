//! RT-NATIVE-BRACKET-RESULT-MATCH-WRITING-ARMS: a match on a bracket's result
//! may write to the console in more than one arm.
//!
//! Each writing arm is one transport of the continuation, and the transports of
//! one match are one issued alternative set. The planner used to read them
//! through a reader that allows a single transport, and refused the program.
//!
//! Promise class, every row: durable invariant. Exit status and both output
//! streams agree with `ken run`.
//!
//! MEASURED: one build and one run per outcome. The arms print different words,
//! so the output names the arm that ran.
//! CLAIMED: the program builds, and whichever arm runs, the native program
//! continues with that arm's own continuation.
//! THE GAP: no row reaches the arm for a failed release, or the `Err` arm of
//! the nonblocking accept. Those arms are built and never run.
//!
//! These rows do not pin which member's transport is chosen. Native code emits
//! a switch on the slot's label for that choice, and builds of six outcomes
//! with a trap at every such switch still agreed, so a wrong choice changes no
//! output here. `issued_set_transport_reader_mismatch_refuses_at_planning`
//! pins the choice in the planner.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::Path;
use std::process::Command;

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const WILDCARD_ARM: &str = include_str!("fixtures/native_writing_arms/wildcard_arm.ken");
const EVERY_ARM: &str = include_str!("fixtures/native_writing_arms/every_arm.ken");
const TWO_WRITES: &str = include_str!("fixtures/native_writing_arms/two_writes_per_arm.ken");
const NESTED: &str = include_str!("fixtures/native_writing_arms/nested_brackets.ken");
const NO_PEER: &str = include_str!("fixtures/native_writing_arms/accept_without_peer.ken");
const FROM_PEER: &str = include_str!("fixtures/native_writing_arms/accept_from_peer.ken");

/// The inner bracket's body succeeds, as the fixture is written.
const SUCCEEDS: Option<(&str, &str)> = None;
/// The inner bracket's body returns an error, and its release succeeds.
const BODY_FAILS: Option<(&str, &str)> = Some((
    "const inner_body : HostIO FullAccess Body = passed",
    "const inner_body : HostIO FullAccess Body = failed",
));
/// The inner bracket never acquires its buffer.
const ACQUIRE_FAILS: Option<(&str, &str)> = Some((
    "const inner_size : Int = 8",
    "const inner_size : Int = sub_int 0 1",
));

fn agrees(source: &str, outcome: Option<(&str, &str)>, status: i32, stdout: &str) {
    let source = match outcome {
        None => source.to_owned(),
        Some((from, to)) => {
            assert_eq!(source.matches(from).count(), 1, "the fixture lost `{from}`");
            source.replace(from, to)
        }
    };
    let root = tempfile::tempdir().unwrap();
    let path = |name: &str| root.path().join(name);
    fs::write(path("main.ken"), source).unwrap();
    fs::write(path("profile.json"), PROFILE).unwrap();
    fs::create_dir(path("build")).unwrap();
    // Imports are found in catalog/packages beside an ancestor of the source.
    let packages = path("catalog/packages");
    fs::create_dir_all(packages.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages"),
        packages,
    )
    .unwrap();
    let ken = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .args(args)
            .current_dir(root.path())
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap()
    };

    let interpreted = ken(&["run", "main.ken"]);
    assert_eq!(interpreted.status.code(), Some(status), "{interpreted:?}");
    assert_eq!(String::from_utf8_lossy(&interpreted.stdout), stdout);

    let built = ken(&["native-build", "main.ken", "build", "profile.json"]);
    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    let native = Command::new(root.path().join(executable.trim()))
        .current_dir(root.path())
        .output()
        .unwrap();
    assert_eq!(native.status.code(), Some(status), "{native:?}");
    assert_eq!(String::from_utf8_lossy(&native.stdout), stdout);
    assert_eq!(native.stderr, interpreted.stderr);
}

/// `Ok _` stands for three constructors, so its one write is three transports.
#[test]
fn a_wildcard_arm_that_writes_agrees_when_the_body_succeeds() {
    agrees(WILDCARD_ARM, SUCCEEDS, 0, "");
}

#[test]
fn a_wildcard_arm_that_writes_agrees_when_the_body_fails() {
    agrees(WILDCARD_ARM, BODY_FAILS, 19, "x");
}

#[test]
fn a_wildcard_arm_that_writes_agrees_when_the_acquire_fails() {
    agrees(WILDCARD_ARM, ACQUIRE_FAILS, 19, "");
}

#[test]
fn a_write_in_every_arm_agrees_when_the_body_succeeds() {
    agrees(EVERY_ARM, SUCCEEDS, 0, "a");
}

#[test]
fn a_write_in_every_arm_agrees_when_the_body_fails() {
    agrees(EVERY_ARM, BODY_FAILS, 19, "b");
}

#[test]
fn a_write_in_every_arm_agrees_when_the_acquire_fails() {
    agrees(EVERY_ARM, ACQUIRE_FAILS, 19, "c");
}

/// The second word is printed by the arm's continuation, so a continuation
/// taken from another arm prints the wrong one.
#[test]
fn two_writes_in_an_arm_agree_when_the_body_succeeds() {
    agrees(TWO_WRITES, SUCCEEDS, 0, "aA");
}

#[test]
fn two_writes_in_an_arm_agree_when_the_body_fails() {
    agrees(TWO_WRITES, BODY_FAILS, 19, "bB");
}

/// One bracket's writing match runs inside another's body.
#[test]
fn a_writing_match_inside_a_writing_match_agrees() {
    agrees(NESTED, None, 19, "bb");
}

#[test]
fn an_accept_that_would_block_prints_its_own_word() {
    agrees(NO_PEER, None, 0, "idle");
}

#[test]
fn an_accept_whose_body_succeeds_prints_its_own_word() {
    agrees(FROM_PEER, None, 0, "served");
}

#[test]
fn an_accept_whose_body_fails_prints_its_own_word() {
    agrees(
        FROM_PEER,
        Some((
            "const peer_body : HostIO FullAccess Body = passed",
            "const peer_body : HostIO FullAccess Body = failed",
        )),
        0,
        "broken",
    );
}
