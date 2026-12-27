//! CAT-DATA-COLLECTIONS-REVERSE-CONSTANT-STACK: the catalog's `reverse`, which
//! the tools call, turns a list of 20,000 elements round in both lanes.
//!
//! **MEASURED:** the output, stderr and exit status of one program on one argument
//! of 20,000 octets, by `ken run` and as a native program, each on a stated stack
//! of 8 MiB, and the interpreted run within a limit. The native program gets its
//! stack from `RLIMIT_STACK`. `ken run` works on a thread of its own, whose size
//! `KEN_CLI_DEBUG_WORKER_STACK_KIB` states; the same run on a small one ends with
//! C0023. **CLAIMED:** `reverse` takes one step for each element and no stack for
//! it. **THE GAP:** one length, with one element type. A release build has no such
//! variable, so the row of `ken run` is in debug builds alone. A `reverse` that
//! appends at every step has given no answer in `ken run` after 83 s of processor
//! time on this stack, and exits 1 natively.
//!
//! **Promise class:** durable invariant. The expected output is computed from the
//! argument.

#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const PROGRAM: &str = r#"program capabilities FS APartial

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Data.Collections.Derived (reverse)

proc main
      (input : ProcessInput) (_caps : ProgramCaps APartial)
    : HostIO APartial ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure (2 : UInt8));
        Cons text _ ↦
          host_bind
            APartial
            (Result IOError Unit)
            ExitCode
            (host_console
              APartial
              (Result IOError Unit)
              (write ConsoleStream.Stdout (list_to_bytes (reverse UInt8 (bytes_to_list text)))))
            (λwritten.
              match written {
                Ok _ ↦ host_pure APartial ExitCode ExitCode.Success;
                Err _ ↦ host_pure APartial ExitCode (ExitCode.Failure (3 : UInt8))
              })
      }
  }
"#;

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Linux's default soft limit, stated so that no row depends on the shell it
/// starts from (`agent/playbooks/tools/stated-stacks.md`).
const STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

const ELEMENTS: usize = 20_000;

/// Checking the program takes most of an interpreted run: about 5 s of processor
/// time in a debug build. The rest is for a busy machine.
const LIMIT: Duration = Duration::from_secs(90);

/// The program's source in the checkout, so that it resolves the catalog.
fn source() -> (tempfile::TempDir, PathBuf) {
    let scratch = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = scratch.path().join("turned.ken");
    std::fs::write(&source, PROGRAM).unwrap();
    (scratch, source)
}

/// The long argument. No two neighbours are equal, and the ends differ.
fn text() -> Vec<u8> {
    (0..ELEMENTS).map(|i| b'a' + (i % 23) as u8).collect()
}

/// Runs `command` on the long argument, with the stated stack for its first thread.
fn run(mut command: Command) -> Output {
    let text = text();
    command
        .arg(std::str::from_utf8(&text).unwrap())
        .env_remove("RUST_MIN_STACK")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: the forked process alone gets the stated stack, and leaves no core
    // file if it is too small, through three async-signal-safe calls before exec.
    unsafe {
        command.pre_exec(|| {
            let mut limit = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            limit.rlim_cur = STACK_BYTES;
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0
                || libc::setrlimit(libc::RLIMIT_CORE, &none) != 0
            {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn().unwrap();
    let started = Instant::now();
    // The output is shorter than a pipe holds, so the program never waits for it.
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("no answer in {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.wait_with_output().unwrap()
}

/// Runs `command` on the long argument and compares what it writes.
fn turns_the_argument_round(command: Command) {
    let output = run(command);
    let turned: Vec<u8> = text().iter().rev().copied().collect();
    let complaint = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{}: {complaint}", output.status);
    assert!(output.stderr.is_empty(), "{complaint}");
    assert!(output.stdout == turned, "{} octets", output.stdout.len());
}

#[cfg(debug_assertions)]
#[test]
fn ken_run_reverses_a_long_list() {
    let (_scratch, source) = source();
    let on_a_worker_of = |bytes: libc::rlim_t| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command
            .env("KEN_CLI_DEBUG_WORKER_STACK_KIB", (bytes / 1024).to_string())
            .args(["run".as_ref(), source.as_os_str(), "--".as_ref()]);
        command
    };
    turns_the_argument_round(on_a_worker_of(STACK_BYTES));
    // The variable is what sets the stack: this one is too small to check anything.
    let refused = run(on_a_worker_of(64 * 1024));
    let complaint = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && complaint.contains("error[C0023]"),
        "{}: {complaint}",
        refused.status
    );
}

#[test]
fn a_native_program_reverses_a_long_list() {
    let (scratch, source) = source();
    let profile = scratch.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([&source, &scratch.path().join("native"), &profile])
        .output()
        .unwrap();
    let complaint = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{complaint}");
    let artifact = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    turns_the_argument_round(Command::new(artifact));
}
