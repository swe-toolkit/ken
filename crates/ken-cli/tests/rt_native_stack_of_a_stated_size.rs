//! RT-NATIVE-STACK-OF-A-STATED-SIZE: a native program runs on a stack whose size its
//! profile states, or on 1 GiB, and not on what the shell happens to give.
//!
//! **MEASURED:** how native programs end, and what they write: recursions of 106,496
//! and 491,520 calls under two limits of the shell; one that needs more than the
//! stated stack; a start without room for the stack; and a trap while a claimed signal
//! is pending. The recursions run by `ken run` too. **CLAIMED:** the shell's limit does
//! not matter; the end of the stack is guarded; a program that cannot have its stack
//! says so and does nothing; and the switch to the stack leaves the signals to the
//! program. **GAP:** a compiled library runs on its caller's stack. That a frame cannot
//! step over the guard is a unit row, `a_frame_that_could_pass_the_guard_is_probed`.
//!
//! **Promise class:** durable invariants. Each exit status is a normative
//! compatibility vector, computed from the program.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::io::{Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// Room for the lists, and no word about the stack.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Writes its first argument. Then it makes a list of `n` times two to the `n`
/// elements, `n` being the number of the others, and takes its length or copies it by
/// plain recursion. It ends with 7 if the number is right.
const DEEP: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Data.Collections.List (length)

fn doubled (left : List Bytes) (made : List Bytes) : List Bytes =
  match left { Nil ↦ made; Cons one rest ↦ doubled rest (Cons Bytes one (Cons Bytes one made)) }

fn times (rounds : List Bytes) (made : List Bytes) : List Bytes =
  match rounds { Nil ↦ made; Cons _ rest ↦ times rest (doubled made (Nil Bytes)) }

fn copied (left : List Bytes) : List Bytes =
  match left { Nil ↦ Nil Bytes; Cons one rest ↦ Cons Bytes one (copied rest) }

fn counted (left : List Bytes) (seen : Int) : Int =
  match left { Nil ↦ seen; Cons _ rest ↦ counted rest (add_int seen 1) }

fn number (left : Nat) (seen : Int) : Int =
  match left { Zero ↦ seen; Suc rest ↦ number rest (add_int seen 1) }

fn expected (rounds : List Bytes) (many : Int) : Int =
  match rounds { Nil ↦ many; Cons _ rest ↦ expected rest (add_int many many) }

fn found (what : Bytes) (many : List Bytes) : Int =
  match eq_int (bytes_length what) 6 {
    True ↦ number (length Bytes many) 0;
    False ↦ counted (copied many) 0
  }

fn ends (what : Bytes) (words : List Bytes) : ExitCode =
  match eq_int (found what (times words words)) (expected words (counted words 0)) {
    True ↦ ExitCode.Failure 7;
    False ↦ ExitCode.Failure 9
  }

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure FullAccess ExitCode (ExitCode.Failure 9);
        Cons what words ↦
          host_bind FullAccess (Result IOError Unit) ExitCode
            (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout what))
            (λ_. host_pure FullAccess ExitCode (ends what words))
      }
  }
"#;

/// Claims a signal, says so, waits for the end of standard input, and then divides by
/// the number of octets that it has read, which is zero.
const TRAP: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Readiness (Signal, with_signal_claim)

import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult)

const Body : Type = ResourceBodyResult Unit Unit

fn asked (answer : Result IOError ReadResult) : Int =
  match answer {
    Err _ ↦ 1;
    Ok ReadResult.Eof ↦ 0;
    Ok (ReadResult.Chunk octets) ↦ bytes_length octets
  }

proc held (_claim : Resource ResourceKind.SignalClaim) : HostIO FullAccess Body visits [Console] =
  host_bind FullAccess (Result IOError Unit) Body
    (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode "held\n")))
    (λ_.
      host_bind FullAccess (Result IOError ReadResult) Body
        (host_console FullAccess (Result IOError ReadResult) (read ConsoleStream.Stdin 16))
        (λanswer.
          match eq_int (div_int 8 (asked answer)) 8 {
            True ↦ host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit);
            False ↦
              host_bind FullAccess (Result IOError Unit) Body
                (host_console FullAccess (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode "more\n")))
                (λ_. host_pure FullAccess Body (ResourceBodyOk Unit Unit MkUnit))
          }))

proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess (Result ResourceError (ResourceBracketResult Unit Unit)) ExitCode
    (with_signal_claim FullAccess Unit Unit (Cons Signal Signal.Terminate (Nil Signal)) held)
    (λ_. host_pure FullAccess ExitCode (ExitCode.Failure 7))
"#;

struct Built {
    directory: tempfile::TempDir,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

impl Built {
    fn new(program: &str, profile: &str) -> Self {
        let built = Self {
            directory: tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap(),
        };
        std::fs::write(built.path("program.ken"), program).unwrap();
        std::fs::write(built.path("profile.json"), profile).unwrap();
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

    /// The native program under a limit of the shell. It leaves no core file.
    fn under(&self, resource: libc::__rlimit_resource_t, limit: libc::rlim_t) -> Command {
        let mut command = Command::new(self.path("artifact/ken-starter"));
        // With a small stack, Linux gives the arguments and the environment 128 KiB
        // together, and CI's environment alone can take half of that.
        command.env_clear();
        let limits = [(resource, limit), (libc::RLIMIT_CORE, 0)];
        // SAFETY: `setrlimit` may be called between fork and exec.
        unsafe {
            command.pre_exec(move || {
                for (resource, limit) in limits {
                    let limit = libc::rlimit {
                        rlim_cur: limit,
                        rlim_max: limit,
                    };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        command
    }
}

/// `what`, and as many words as make the list of the wanted length.
fn deep(command: &mut Command, what: &str, words: usize) -> Output {
    command.arg(what).args(vec!["w"; words]).output().unwrap()
}

/// AC-1. On the shell's stack of 8 MiB both sizes end in a segmentation fault.
#[test]
fn a_deep_recursion_does_not_depend_on_the_stack_of_the_shell() {
    let built = Built::new(DEEP, PROFILE);
    for what in ["length", "copy"] {
        for words in [13, 15] {
            let mut interpreter = ken();
            interpreter
                .arg("run")
                .arg(built.path("program.ken"))
                .arg("--");
            let limits = [8 * 1024 * 1024, 256 * 1024];
            let natives = limits.map(|limit| built.under(libc::RLIMIT_STACK, limit));
            for (lane, mut command) in std::iter::once(interpreter).chain(natives).enumerate() {
                let ran = deep(&mut command, what, words);
                let of = format!("{what}, {} elements, lane {lane}: {ran:?}", words << words);
                assert_eq!(ran.status.code(), Some(7), "{of}");
                assert_eq!(
                    (&*ran.stdout, &*ran.stderr),
                    (what.as_bytes(), &b""[..]),
                    "{of}"
                );
            }
        }
    }
}

/// AC-3. The guard ends the program, and what it wrote before stands. That the end is
/// the bare signal is the state until RT-NATIVE-STACK-OVERFLOW-DIAGNOSTIC lands.
#[test]
fn a_recursion_that_needs_more_than_the_stated_stack_ends_at_the_guard() {
    let stated = PROFILE.replacen('{', r#"{"stack":{"bytes":8388608},"#, 1);
    let built = Built::new(DEEP, &stated);
    let under = || built.under(libc::RLIMIT_STACK, 256 << 20);
    let fits = deep(&mut under(), "copy", 11);
    assert_eq!(fits.status.code(), Some(7), "{fits:?}");
    let ran = deep(&mut under(), "copy", 13);
    assert_eq!(ran.status.signal(), Some(libc::SIGSEGV), "{ran:?}");
    assert_eq!(ran.stdout, b"copy", "{ran:?}");
}

/// There is no second try with less, and the program does nothing.
#[test]
fn a_program_without_room_for_its_stack_says_so_and_does_nothing() {
    let built = Built::new(DEEP, PROFILE);
    let ran = deep(&mut built.under(libc::RLIMIT_AS, 500 << 20), "copy", 1);
    assert_eq!(ran.status.code(), Some(1), "{ran:?}");
    assert_eq!(ran.stdout, b"", "{ran:?}");
    let told = String::from_utf8_lossy(&ran.stderr);
    let message = "ken native: no room for the program's stack of 1073741824 bytes: ";
    assert!(
        told.starts_with(message) && told.lines().count() == 1,
        "{told}"
    );
}

/// The claim of a program that ends by a trap is still held then. The host takes the
/// pending signal away before it lets signals through again, and nothing may let them
/// through before that: going back to the shell's stack would, and the signal would
/// kill the program.
#[test]
fn a_trap_with_a_claimed_signal_pending_ends_by_the_trap() {
    let built = Built::new(TRAP, PROFILE);
    for pending in [false, true] {
        let mut program = built
            .under(libc::RLIMIT_STACK, 8 * 1024 * 1024)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut held = [0; 5];
        let stdout = program.stdout.as_mut().unwrap();
        stdout.read_exact(&mut held).unwrap();
        assert_eq!(&held, b"held\n");
        if pending {
            let id = libc::pid_t::try_from(program.id()).unwrap();
            // SAFETY: the program is this process's own child, not waited for yet.
            assert_eq!(unsafe { libc::kill(id, libc::SIGTERM) }, 0);
        }
        // The end of its input lets the program go on.
        program.stdin.take().unwrap().flush().unwrap();
        let ran = program.wait_with_output().unwrap();
        assert_eq!(ran.status.code(), Some(1), "pending {pending}: {ran:?}");
        assert_eq!(ran.stdout, b"", "pending {pending}: {ran:?}");
        let told = String::from_utf8_lossy(&ran.stderr);
        assert!(
            told.starts_with("ken native trap: "),
            "pending {pending}: {told}"
        );
    }
}
