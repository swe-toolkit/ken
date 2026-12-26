//! Two or three resource brackets in a row inside a listener's body, through
//! the interpreter and as a linked native binary.
//!
//! Durable invariant for every row here. MEASURED: both lanes print the stated
//! text and exit 0. CLAIMED: the native lane knows every effect that a pending
//! bracket can hand on to the enclosing one, so the program goes on past the
//! second bracket. THE GAP: loopback addresses and one file only; the rows for
//! connections, listeners and three accepts print `end` alone, so they show
//! that the program went on, not what each bracket answered.
//!
//! Ten of the rows built and then stopped with "ken native trap: malformed
//! borrowed process input". `a_peer_at_the_second_accept` answers since the code
//! after a bracket is compiled once (RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH), the
//! other nine since a relay copy leaves the number that its reader knows
//! (RT-NATIVE-WRAPPED-EFFECT-KEEPS-ITS-NUMBER). The control and
//! `a_peer_at_both_accepts` answered before too.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rt_native_second_bracket_in_listener")
        .join(file)
}

fn assert_prints(name: &str, expected: &str) {
    let source = fixture(name);
    let out = tempfile::tempdir().unwrap();
    std::fs::write(out.path().join("in.txt"), "octets\n").unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(out.path())
        .arg(fixture("profile.json"))
        .output()
        .unwrap();
    assert!(built.status.success(), "{name}: {built:?}");
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.arg("run").arg(&source);
    let native = Command::new(out.path().join("ken-starter"));
    for (lane, mut command) in [("ken run", interpreter), ("native", native)] {
        let output = command.current_dir(out.path()).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{name} {lane}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{name} {lane}: {output:?}"
        );
    }
}

macro_rules! rows {
    ($($name:ident: $file:literal, $expected:literal;)*) => {$(
        #[test]
        fn $name() {
            assert_prints($file, $expected);
        }
    )*};
}

rows! {
    control_one_accept: "one_accept.ken", "end";
    two_accepts: "two_accepts.ken", "end";
    a_peer_at_the_first_accept: "peer_at_first.ken", "served idle end";
    a_peer_at_the_second_accept: "peer_at_second.ken", "idle served end";
    a_peer_at_both_accepts: "peer_at_both.ken", "served served end";
    two_connections: "two_connections.ken", "end";
    two_listeners: "two_listeners.ken", "end";
    three_accepts: "three_accepts.ken", "end";
    two_files: "two_files.ken", "served served end";
    two_buffers: "two_buffers.ken", "served served end";
    a_file_and_a_buffer: "file_then_buffer.ken", "served served end";
    a_file_and_an_accept: "file_then_accept.ken", "served idle end";
}
