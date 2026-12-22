//! RT-NATIVE-RESOLVE-NAME-CARRIED-NAME AC-1 and AC-2: a native program may look
//! up a name that comes from its arguments, and connect to the address it gets.
//!
//! The test builds one fixture with `ken native-build`, then runs the artifact
//! and `ken run` with the same arguments and compares both with one expected
//! result. The table gives two names different addresses, and a listener on each
//! address shows which one the program reached.
//!
//! **Promise classes.** Agreement between the native and interpreter results is
//! a durable invariant. Each expected result is a normative compatibility vector
//! from `spec/30-surface/38-ffi-io.md` §1.13.3: a name in the table answers its
//! address, a name outside the name rule is `InvalidInput`, and a well-formed
//! name the table does not carry is `NotFound`.
//!
//! **MEASURED:** exit status, stdout, stderr and the listener reached, for a name
//! taken whole from an argument and for one joined from two arguments. **CLAIMED:**
//! the lookup reads the exact octets of a carried name. **GAP:** the longest legal
//! name and names that differ only in case are not here; `ken-host` pins the rule
//! itself.
//!
//! **Control.** With the seat admitting only a specialized operand, the native
//! build stops with "seat Argument(0) of ResolveName needs BytesPointerLength,
//! which it cannot observe in CarriedWord".

#![cfg(target_os = "linux")]

use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Nonblocking listeners at 127.0.0.3:p and 127.0.0.2:p, for one port p that the
/// kernel chose.
fn listener_pair() -> (TcpListener, TcpListener, String) {
    for _ in 0..32 {
        let first = TcpListener::bind("127.0.0.3:0").unwrap();
        let port = first.local_addr().unwrap().port();
        if let Ok(second) = TcpListener::bind(("127.0.0.2", port)) {
            first.set_nonblocking(true).unwrap();
            second.set_nonblocking(true).unwrap();
            return (first, second, port.to_string());
        }
    }
    panic!("no port free on both 127.0.0.3 and 127.0.0.2");
}

/// Whether a connection is queued. The program has already exited, so a queued
/// connection is one it made.
fn reached(listener: &TcpListener) -> bool {
    match listener.accept() {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::WouldBlock => false,
        Err(error) => panic!("accept: {error}"),
    }
}

#[test]
fn a_name_from_an_argument_resolves_as_in_the_interpreter() {
    let source = fixture("carried_host_bytes_resolver_name.ken");
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("px11-resolver.hosts"),
        b"127.0.0.3 svc\n127.0.0.2 web\n",
    )
    .unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(directory.path())
        .arg(fixture("rt_native_result_join_phase/profile.json"))
        .output()
        .unwrap();
    assert_eq!(
        build.status.code(),
        Some(0),
        "native build: {}",
        String::from_utf8_lossy(&build.stderr)
    );

    let (at_three, at_two, port) = listener_pair();
    // (name, optional suffix, exit, reaches 127.0.0.3, reaches 127.0.0.2)
    for (name, suffix, exit, three, two) in [
        ("svc", None, 20, true, false),
        ("web", None, 20, false, true),
        ("we", Some("b"), 20, false, true),
        ("absent", None, 40, false, false),
        ("", None, 45, false, false),
        ("bad name", None, 45, false, false),
    ] {
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&source).arg("--");
        let native = Command::new(directory.path().join("ken-starter"));
        for (lane, mut command) in [("native", native), ("interpreter", interpreter)] {
            let output = command
                .current_dir(directory.path())
                .arg(name)
                .arg(&port)
                .args(suffix)
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            let row = format!("{lane} {name:?} {suffix:?}");
            assert_eq!(output.status.code(), Some(exit), "{row}: {stderr}");
            assert_eq!(output.stdout, b"", "{row}");
            assert_eq!(stderr, "", "{row}");
            assert_eq!(
                (reached(&at_three), reached(&at_two)),
                (three, two),
                "{row}: listeners reached at (127.0.0.3, 127.0.0.2)"
            );
        }
    }
}
