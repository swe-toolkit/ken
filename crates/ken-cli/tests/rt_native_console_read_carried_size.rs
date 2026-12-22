//! RT-NATIVE-CONSOLE-READ-CARRIED-SIZE AC-1 and AC-2: a native program may pass
//! a console read its size, or a name lookup its port, as an `Int` computed from
//! a program argument.
//!
//! Each test builds one fixture with `ken native-build`, then runs the artifact
//! and `ken run` with the same argument and compares both with one expected
//! result.
//!
//! **Promise classes.** Agreement between the native and interpreter results is
//! a durable invariant. Each expected result is a normative compatibility
//! vector: one read answers at most the requested number of octets, and an
//! answered address carries the requested port
//! (`spec/30-surface/38-ffi-io.md` §1.13.3).
//!
//! **MEASURED:** both programs build, and each argument gives the expected
//! result on both sides. **CLAIMED:** the two seats read a carried `Int` with
//! its exact value. **GAP:** no row passes a size below 0 or above 65536, where
//! the two lanes disagree, for a literal size as well as a computed one. The
//! interpreter clamps the size. A native program does not, and it aborts when
//! the host cannot allocate the size.
//!
//! **Control.** With either seat admitting only a specialized operand, that
//! seat's native build stops with "needs ExactIntU64, which it cannot observe in
//! CarriedWord".

#![cfg(target_os = "linux")]

use std::io::{ErrorKind, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Runs `command` in `directory` with `stdin` as its standard input.
fn run(command: &mut Command, directory: &Path, stdin: &[u8]) -> Output {
    // A file, not a pipe: one read of a file answers every octet it asks for.
    let mut input = tempfile::tempfile().unwrap();
    input.write_all(stdin).unwrap();
    std::io::Seek::rewind(&mut input).unwrap();
    command
        .current_dir(directory)
        .stdin(Stdio::from(input))
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

/// Builds the fixture `name` into `directory` and gives the artifact and the
/// interpreter as two labelled commands, each taking `argument`.
fn build(name: &str, directory: &Path) -> impl Fn(&str) -> [(&'static str, Command); 2] {
    let source = fixture(name);
    let build = run(
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&source)
            .arg(directory)
            .arg(fixture("rt_native_result_join_phase/profile.json")),
        directory,
        b"",
    );
    assert_eq!(
        build.status.code(),
        Some(0),
        "{name}: native build: {}",
        String::from_utf8_lossy(&build.stderr)
    );
    let artifact = directory.join("ken-starter");
    move |argument| {
        let mut native = Command::new(&artifact);
        native.arg(argument);
        let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
        interpreter.arg("run").arg(&source).arg("--").arg(argument);
        [("native", native), ("interpreter", interpreter)]
    }
}

/// AC-1. The input is longer than every size, so the size alone decides how
/// many octets the program prints.
#[test]
fn a_computed_console_read_size_equals_the_interpreter() {
    let directory = tempfile::tempdir().unwrap();
    let commands = build("carried_host_int_console_read.ken", directory.path());
    let input: Vec<u8> = (b'a'..=b'z').cycle().take(70_000).collect();
    for size in [0_usize, 1, 4, 4096, 65536] {
        for (lane, mut command) in commands(&size.to_string()) {
            let output = run(&mut command, directory.path(), &input);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(output.status.code(), Some(0), "{lane} {size}: {stderr}");
            assert_eq!(stderr, "", "{lane} {size}");
            assert!(
                output.stdout == input[..size],
                "{lane} {size}: printed {} octets, not the first {size}",
                output.stdout.len()
            );
        }
    }
}

/// AC-2. The table names `127.0.0.3`, and the program connects to the address
/// the lookup answers, so the listener shows which port the lookup was given.
#[test]
fn a_computed_resolver_port_equals_the_interpreter() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(
        directory.path().join("px11-resolver.hosts"),
        b"127.0.0.3 svc\n",
    )
    .unwrap();
    let commands = build("carried_host_int_resolver_port.ken", directory.path());
    let listener = TcpListener::bind("127.0.0.3:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    // 70000 is not a port: the program stops before the lookup.
    for (argument, exit, connects) in [(port.as_str(), 20, true), ("70000", 76, false)] {
        for (lane, mut command) in commands(argument) {
            let output = run(&mut command, directory.path(), b"");
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert_eq!(
                output.status.code(),
                Some(exit),
                "{lane} {argument}: {stderr}"
            );
            // The program has exited, so a connection it made is queued.
            let connected = match listener.accept() {
                Ok(_) => true,
                Err(error) if error.kind() == ErrorKind::WouldBlock => false,
                Err(error) => panic!("accept: {error}"),
            };
            assert_eq!(connected, connects, "{lane} {argument}");
        }
    }
}
