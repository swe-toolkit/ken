//! RT-NATIVE-CHOSEN-ACTION-AS-A-LATER-STEP: what later code does with the answer
//! of a step that was chosen by a match and performed where it stands.
//!
//! Such an answer reaches later code as the host gave it, not as a word that the
//! handler carried. Two readers did not take that form, and the native build
//! ended with a compiler message (Architect `evt_5rp6456px2cr6`): the join after
//! a match on a host result, when an arm's answer is a carried `Bool`, and the
//! address operand of a send.
//!
//! Promise class: durable invariant. The interpreter is the oracle for a native
//! program (`spec/40-runtime/45-native-backend.md` section 4). MEASURED: each
//! program builds, and both lanes end with the stated code, print nothing and
//! end without a trap. The two arms of a comparison have different codes. A send
//! ends with 77 only if the sender then receives the text that was sent. It ends
//! with 78 if the sender receives a later text instead, which a row shows by
//! sending to another valid address, and with 33 if the send would block.
//! CLAIMED: the bytes and the address are the ones that the host answered. THE
//! GAP: no row makes a send block; other readers of a host answer may still lack
//! a form.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::Path;
use std::process::{Command, Output};

const PROFILE: &str = include_str!("fixtures/rt_native_result_join_phase/profile.json");
const BUFFER: &str =
    include_str!("fixtures/rt_native_answer_of_a_performed_choice/buffer_bytes.ken");
const FILE: &str = include_str!("fixtures/rt_native_answer_of_a_performed_choice/file_bytes.ken");
const SENDER: &str =
    include_str!("fixtures/rt_native_answer_of_a_performed_choice/answer_to_a_sender.ken");
const SENDER_NONBLOCKING: &str = include_str!(
    "fixtures/rt_native_answer_of_a_performed_choice/answer_to_a_sender_nonblocking.ken"
);

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

fn ends_with(lane: &str, output: &Output, exit: i32) {
    assert!(
        output.status.code() == Some(exit) && output.stdout.is_empty() && output.stderr.is_empty(),
        "{lane}: {output:?}"
    );
}

/// Both lanes end with `exit`, in a directory whose `file` holds `text`.
fn both_lanes_end_with(source: &str, text: &str, exit: i32) {
    // Inside the package, so that the compiler finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), source).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::write(path("file"), text).unwrap();
    let run = |mut command: Command| command.current_dir(directory.path()).output().unwrap();
    let mut interpret = ken();
    interpret.args(["run", "program.ken"]);
    ends_with("ken run", &run(interpret), exit);
    let mut build = ken();
    build.args(["native-build", "program.ken", "native", "profile.json"]);
    let built = run(build);
    assert!(built.status.success(), "{built:?}");
    let program: &Path = &path("native/ken-starter");
    ends_with("native", &run(Command::new(program)), exit);
}

#[test]
fn the_bytes_of_a_buffer_are_compared() {
    both_lanes_end_with(BUFFER, "", 0);
}

#[test]
fn other_bytes_of_a_buffer_are_told_apart() {
    let (rest, compared) = BUFFER.rsplit_once("\"abcd\"").unwrap();
    both_lanes_end_with(&format!("{rest}\"abce\"{compared}"), "", 20);
}

#[test]
fn the_bytes_of_a_read_are_compared() {
    both_lanes_end_with(FILE, "abcd", 0);
}

#[test]
fn other_bytes_of_a_read_are_told_apart() {
    both_lanes_end_with(FILE, "abce", 20);
}

#[test]
fn a_datagram_is_sent_to_the_address_in_a_receipt() {
    both_lanes_end_with(SENDER, "", 77);
}

#[test]
fn a_datagram_is_sent_without_waiting_to_the_address_in_a_receipt() {
    both_lanes_end_with(SENDER_NONBLOCKING, "", 77);
}

/// The receiver sends to its own address instead, which succeeds too. The
/// sender does not get that text.
#[test]
fn a_datagram_sent_to_another_address_is_told_apart() {
    for source in [SENDER, SENDER_NONBLOCKING] {
        let (before, after) = source.split_once("receiver address buffer got").unwrap();
        both_lanes_end_with(&format!("{before}receiver peer buffer got{after}"), "", 78);
    }
}
