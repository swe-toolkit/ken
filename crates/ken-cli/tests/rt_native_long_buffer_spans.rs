//! RT-NATIVE-THAW-USES-A-CELL-FOR-EACH-OCTET: the span of a buffer has a length that a
//! native program can ask for, however long the span is.
//!
//! The length is counted from the span's budget, a `Nat`. A count that is not a tail
//! call needs a frame for each octet, and ended a native program from about 40,000 on.
//! The budget itself comes with the answer of the host, for a `thaw` as for a read: a
//! `Nat` that a program builds takes a node for each octet, and the starter profile
//! has 65,536.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes; the native one on
//! Linux's default stack; and the most memory it had in use for a `thaw`. **CLAIMED:**
//! the length of a span and the number of octets that a read moved are right, and
//! neither they nor a `thaw` take stack or nodes in proportion to them. **GAP:** three
//! programs. `thaw` gets its octets where the file is read: octets that a function or a
//! closure passes on are copied each time, and the profile's data ends that well below
//! 1 MiB. Refusals and a start other than 0 are rows of
//! `linux_abi_buffer_thaw_stream_release`.
//!
//! **Promise class:** durable invariants. Each exit status is a normative
//! compatibility vector, computed from the program.

#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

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

/// Reads the file that the first argument names, puts it into a buffer with one `thaw`,
/// takes it out and writes it. With a second argument it puts one `x` in instead.
const THAWED: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (readFile)

import Capability.Process.Exit (host_bind, host_console, host_fs, host_pure)

import Capability.System.Buffer (BufferHandle, freeze, thaw)

import Capability.System.Resource
  (ResourceBodyErr,
    ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult,
    withBuffer)

proc main
      (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput arguments _ _ ↦
          match arguments {
            Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (8 : UInt8));
            Cons path others ↦
              host_bind
                AFull
                (Result ResourceError (ResourceBracketResult Unit Unit))
                ExitCode
                (withBuffer
                  AFull
                  Unit
                  Unit
                  (1048576 : Int)
                  (λbuffer. filled cap path others buffer))
                (λreturned.
                  match returned {
                    Ok (ResourceBracketOk _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
                    Ok (ResourceBracketBodyError _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
                    Ok (ResourceBracketReleaseError _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
                    Ok (ResourceBracketBodyAndReleaseError _ _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
                    Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8))
                  })
          }
      }
  }

proc filled
      (cap : Cap AFull) (path : Bytes) (others : List Bytes) (buffer : BufferHandle)
    : HostIO AFull (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  host_bind
    AFull
    (Result FileError Bytes)
    (ResourceBodyResult Unit Unit)
    (host_fs AFull (Result FileError Bytes) (readFile AFull cap path))
    (λgot.
      match got {
        Err _ ↦
          host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
        Ok octets ↦
          match others {
            Nil ↦
              host_bind
                AFull
                (Result ResourceError BufferSpan)
                (ResourceBodyResult Unit Unit)
                (thaw AFull buffer (0 : Int) octets)
                (λput. emptied buffer put);
            Cons _ _ ↦
              host_bind
                AFull
                (Result ResourceError BufferSpan)
                (ResourceBodyResult Unit Unit)
                (thaw AFull buffer (0 : Int) (bytes_encode "x"))
                (λput. emptied buffer put)
          }
      })

proc emptied
      (buffer : BufferHandle) (put : Result ResourceError BufferSpan)
    : HostIO AFull (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  match put {
    Err _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
    Ok span ↦
      host_bind
        AFull
        (Result ResourceError Bytes)
        (ResourceBodyResult Unit Unit)
        (freeze AFull buffer span)
        (λfrozen.
          match frozen {
            Err _ ↦
              host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit);
            Ok back ↦
              host_bind
                AFull
                (Result IOError Unit)
                (ResourceBodyResult Unit Unit)
                (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout back))
                (λ_.
                  host_pure
                    AFull
                    (ResourceBodyResult Unit Unit)
                    (ResourceBodyOk Unit Unit MkUnit))
          })
  }
"#;

struct Built {
    directory: tempfile::TempDir,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

impl Built {
    fn holding([imports, filled]: [&str; 2]) -> Self {
        Self::new(&[imports, HELD, filled].join("\n"))
    }

    fn new(program: &str) -> Self {
        let built = Self {
            directory: tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap(),
        };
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

    /// Both lanes read `input` from a file, which is their standard input and their
    /// first argument, and end with status 7 and `expected`.
    fn assert_writes(&self, input: &[u8], expected: &[u8]) {
        std::fs::write(self.path("input"), input).unwrap();
        let mut interpreter = ken();
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        for (lane, mut command) in [("native", self.native()), ("interpreter", interpreter)] {
            let output = command
                .current_dir(self.directory.path())
                .arg("input")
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

    /// The most memory, in KiB, that the native program had in use with these arguments.
    fn most_memory(&self, arguments: &[&str]) -> i64 {
        let child = self
            .native()
            .current_dir(self.directory.path())
            .args(arguments)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let id = libc::pid_t::try_from(child.id()).unwrap();
        let mut status = 0;
        // SAFETY: a `rusage` of zeros is valid. The child is this process's own and is
        // waited for only here, and every pointer is valid for its call.
        let usage = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            assert_eq!(libc::wait4(id, &mut status, 0, &mut usage), id);
            usage
        };
        assert!(libc::WIFEXITED(status), "{arguments:?}: status {status}");
        assert_eq!(libc::WEXITSTATUS(status), 7, "{arguments:?}");
        // The kernel starts a child's peak at that of the memory of the process that
        // made it, so the number is the program's own only if this process has needed
        // less. `getrusage` would not do here: it also counts what cargo needed.
        let own = std::fs::read_to_string("/proc/self/status").unwrap();
        let own = own.lines().find_map(|line| line.strip_prefix("VmHWM:"));
        let own = own.and_then(|own| own.trim().strip_suffix(" kB")?.parse().ok());
        let own: i64 = own.expect("the peak of this process");
        assert!(
            own < usage.ru_maxrss,
            "this process itself used {own} KiB: run the row alone or with --test-threads=1"
        );
        usage.ru_maxrss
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
    let built = Built::holding(BACK);
    for count in [65_536, BUFFER] {
        let octets = octets(count);
        built.assert_writes(&octets, &octets);
    }
}

/// The other count that is made of a `Nat`: how many octets a read moved.
#[test]
fn the_count_of_a_long_read_is_its_number_of_octets() {
    Built::holding(COUNT).assert_writes(&octets(BUFFER), b"");
}

/// AC-1. One `thaw` of any length that the buffer holds.
#[test]
fn one_thaw_fills_the_buffer() {
    let built = Built::new(THAWED);
    for count in [40_000, 65_536, BUFFER] {
        let octets = octets(count);
        built.assert_writes(&octets, &octets);
    }
}

/// AC-2. The same file is read into the same program each time.
#[test]
fn a_long_thaw_takes_little_more_memory_than_a_short_one() {
    let built = Built::new(THAWED);
    File::create(built.path("input"))
        .unwrap()
        .set_len(BUFFER as u64)
        .unwrap();
    let short = built.most_memory(&["input", "one"]);
    let long = built.most_memory(&["input"]);
    eprintln!("one octet: {short} KiB, 1 MiB: {long} KiB");
    assert!(long < short + 8 * 1024, "{short} KiB, then {long} KiB");
}
