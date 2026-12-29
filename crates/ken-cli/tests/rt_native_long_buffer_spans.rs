//! RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET: the span of a buffer has a length that a
//! native program can ask for, however long the span is.
//!
//! The length is counted from the span's budget, a `Nat`. A count that is not a tail
//! call needs a frame for each octet, and ended a native program from about 40,000 on.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes; the native one on
//! Linux's default stack. **CLAIMED:** the length of a span and the number of octets
//! that a read moved are right and take no stack in proportion to them. **GAP:** two
//! programs, and spans from a read of standard input.
//!
//! **Promise class:** durable invariants. Each exit status is a normative
//! compatibility vector, computed from the program.

#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

/// The most that a buffer holds.
const BUFFER: usize = 1_048_576;

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Linux's default soft limit. The rows are about the stack, so they state it and do
/// not depend on the shell they start from (`agent/playbooks/tools/stated-stacks.md`):
/// a frame for each of 65,536 octets does not fit in it.
const STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// Holds standard input and a buffer of 1 MiB, and gives both to `filled`. The program
/// ends with 7 if the body went well.
const HELD: &str = r#"proc main
      (_input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  host_bind
    AFull
    (Result IOError (ResourceBracketResult Unit Unit))
    ExitCode
    (withStandardStream AFull Unit Unit ConsoleStream.Stdin held)
    (λreturned.
      match returned {
        Ok (ResourceBracketOk _) ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
        Ok (ResourceBracketBodyError _) ↦
          host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
        Ok (ResourceBracketReleaseError _) ↦
          host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
        Ok (ResourceBracketBodyAndReleaseError _ _) ↦
          host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
        Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8))
      })

proc held
      (file : Resource ResourceKind.FsHandle)
    : HostIO AFull (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError (ResourceBracketResult Unit Unit))
    (ResourceBodyResult Unit Unit)
    (withBuffer AFull Unit Unit (1048576 : Int) (λbuffer. filled file buffer))
    (λreturned.
      match returned {
        Ok (ResourceBracketOk _) ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
        Ok (ResourceBracketBodyError _) ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok (ResourceBracketReleaseError _) ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok (ResourceBracketBodyAndReleaseError _ _) ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Err _ ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
      })
"#;

/// Reads as much as the buffer holds, takes it out again and writes it.
const BACK: [&str; 2] = [
    r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, freeze)

import Capability.System.IO (readAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withStandardStream)
"#,
    r#"proc filled
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO AFull (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError ReadProgress)
    (ResourceBodyResult Unit Unit)
    (readAt AFull file (0 : Int) buffer (MkBufferWindow (0 : Int) (1048576 : Int)))
    (λgot.
      match got {
        Err _ ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok ReadProgress.ReadEof ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok (ReadProgress.ReadSome span _) ↦
          host_bind
            AFull
            (Result ResourceError Bytes)
            (ResourceBodyResult Unit Unit)
            (freeze AFull buffer span)
            (λfrozen.
              match frozen {
                Err _ ↦
                  host_pure
                    AFull
                    (ResourceBodyResult Unit Unit)
                    (ResourceBodyErr Unit Unit MkUnit);
                Ok octets ↦
                  host_bind
                    AFull
                    (Result IOError Unit)
                    (ResourceBodyResult Unit Unit)
                    (host_console
                      AFull
                      (Result IOError Unit)
                      (write ConsoleStream.Stdout octets))
                    (λ_.
                      host_pure
                        AFull
                        (ResourceBodyResult Unit Unit)
                        (ResourceBodyOk Unit Unit MkUnit))
              })
      })
"#,
];

/// Reads as much as the buffer holds, and is content with 1,048,576 octets only.
const COUNT: [&str; 2] = [
    r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, MkBufferWindow, transfer_count_int)

import Capability.System.IO (readAt)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer,
    withStandardStream)
"#,
    r#"proc filled
      (file : Resource ResourceKind.FsHandle) (buffer : BufferHandle)
    : HostIO AFull (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError ReadProgress)
    (ResourceBodyResult Unit Unit)
    (readAt AFull file (0 : Int) buffer (MkBufferWindow (0 : Int) (1048576 : Int)))
    (λgot.
      match got {
        Err _ ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok ReadProgress.ReadEof ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok (ReadProgress.ReadSome _ count) ↦
          match eq_int (transfer_count_int count) (1048576 : Int) {
            True ↦
              host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
            False ↦
              host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
          }
      })
"#,
];

struct Built {
    directory: tempfile::TempDir,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

impl Built {
    fn new([imports, filled]: [&str; 2]) -> Self {
        let built = Self {
            directory: tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap(),
        };
        let program = [imports, HELD, filled].join("\n");
        std::fs::write(built.path("program.ken"), program).unwrap();
        std::fs::write(built.path("profile.json"), PROFILE).unwrap();
        std::fs::create_dir(built.path("artifact")).unwrap();
        let output = ken()
            .arg("native-build")
            .args(["program.ken", "artifact", "profile.json"].map(|name| built.path(name)))
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "native build: {stderr}");
        built
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn native(&self) -> Command {
        let mut command = Command::new(self.path("artifact/ken-starter"));
        // SAFETY: the forked process alone gets the stated stack, through two
        // async-signal-safe calls.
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
                if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        command
    }

    /// Both lanes read `input` from a file and end with status 7 and `expected`.
    fn assert_writes(&self, input: &[u8], expected: &[u8]) {
        std::fs::write(self.path("input"), input).unwrap();
        let mut interpreter = ken();
        interpreter.arg("run").arg(self.path("program.ken"));
        for (lane, mut command) in [("native", self.native()), ("interpreter", interpreter)] {
            let output = command
                .stdin(File::open(self.path("input")).unwrap())
                .output()
                .unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            let of = format!("{lane}, {} octets: {} {stderr}", input.len(), output.status);
            assert_eq!((output.status.code(), &*stderr), (Some(7), ""), "{of}");
            // Not `assert_eq!`: it would print megabytes.
            assert!(output.stdout == expected, "{of}: other octets");
        }
    }
}

/// Octets that do not repeat with a power of two.
fn octets(count: usize) -> Vec<u8> {
    (0..count)
        .map(|at| ((at * 7 + at / 251) % 256) as u8)
        .collect()
}

/// `freeze` asks for the length of the span that the read made.
#[test]
fn a_long_span_of_a_read_can_be_taken_out_of_the_buffer() {
    let built = Built::new(BACK);
    for count in [65_536, BUFFER] {
        let octets = octets(count);
        built.assert_writes(&octets, &octets);
    }
}

/// The other count that is made of a `Nat`: how many octets a read moved.
#[test]
fn the_count_of_a_long_read_is_its_number_of_octets() {
    Built::new(COUNT).assert_writes(&octets(BUFFER), b"");
}
