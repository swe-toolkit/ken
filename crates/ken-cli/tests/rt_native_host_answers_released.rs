//! RT-NATIVE-ANSWERS-KEPT-UNTIL-EXIT: a native loop that reads a block, uses it
//! and drops it does not need more memory for more blocks, and a block that the
//! program still uses keeps its octets (ADR 0018 section 3).
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes, and the most
//! memory that the native program had in use. **CLAIMED:** the head of a loop
//! releases the replies that the loop's finished turns received, and no other.
//! **GAP:** seven programs, and only octets. Every other form of a reply is copied
//! by the same rule; `ken_runtime_support::loop_release` has the unit rows, and
//! its stress build spoils a released reply.
//!
//! **Promise class:** durable invariants. Each exit status is a normative
//! compatibility vector, computed from the program.

#![cfg(target_os = "linux")]

use std::fs::File;
use std::path::PathBuf;
use std::process::Command;

/// The most a console read gives at once.
const BLOCK: usize = 65_536;

/// Blocks that a loop reads where the output counts: four times what the replies
/// may count for before a loop's head releases them.
const TURNS: usize = 64;

/// The starter profile, with room for `data` octets in each region.
fn profile(data: usize) -> String {
    let region =
        format!(r#"{{"nodes":65536,"words":262144,"data_bytes":{data},"native_int_limbs":65536}}"#);
    format!(
        r#"{{"runtime":{{"invocation_epochs":18446744073709551615}},"call_events":{{"event_generations":18446744073709551615,"live_pending_slots":256}},"invocation":{region},"persistent":{region}}}"#
    )
}

const STARTER_DATA: usize = 1 << 20;

/// Reads one block for each argument and keeps only how many octets there were.
const DROP: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc turns (rest : List Bytes) (total : Int) : HostIO AFull ExitCode visits [Console] =
  match rest {
    Nil ↦
      match eq_int (mod_int total (65536 : Int)) (0 : Int) {
        True ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
        False ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8))
      };
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦ turns more (add_int total (bytes_length octets))
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦ turns arguments (0 : Int)
  }
"#;

/// Reads 100 octets a turn and drops them. It takes as many turns as the square of the
/// number of its arguments.
const SIP: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc sip
      (rest : List Bytes) (rounds : List Bytes) (all : List Bytes)
    : HostIO AFull ExitCode
    visits [Console] =
  match rounds {
    Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
    Cons _ later ↦
      match rest {
        Nil ↦ sip all later all;
        Cons _ more ↦
          host_bind
            AFull
            (Result IOError ReadResult)
            ExitCode
            (host_console
              AFull
              (Result IOError ReadResult)
              (read ConsoleStream.Stdin (100 : Int)))
            (λanswer.
              match answer {
                Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
                Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
                Ok (ReadResult.Chunk octets) ↦ sip more rounds all
              })
      }
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦ sip arguments arguments arguments
  }
"#;

/// Keeps the first block and writes it when the input is read.
const FIRST: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc put
      (octets : Bytes) (next : HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout octets))
    (λ_. next)

proc turns (rest : List Bytes) (kept : List Bytes) : HostIO AFull ExitCode visits [Console] =
  match rest {
    Nil ↦
      match kept {
        Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (97 : UInt8));
        Cons octets _ ↦ put octets (host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
      };
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦
              match kept {
                Nil ↦ turns more (Cons Bytes octets (Nil Bytes));
                Cons _ _ ↦ turns more kept
              }
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦ turns arguments (Nil Bytes)
  }
"#;

/// Keeps nine octets of every block, from the fourth on.
const SLICE: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc put
      (octets : Bytes) (next : HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout octets))
    (λ_. next)

proc turns (rest : List Bytes) (kept : Bytes) : HostIO AFull ExitCode visits [Console] =
  match rest {
    Nil ↦ put kept (host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)));
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦
              match bytes_slice octets (3 : Int) (9 : Int) {
                None ↦ host_pure AFull ExitCode (ExitCode.Failure (96 : UInt8));
                Some part ↦ turns more (bytes_concat kept part)
              }
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦ turns arguments (bytes_encode "")
  }
"#;

/// Keeps every block in a list and writes them, the last one first.
const LIST: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc put
      (octets : Bytes) (next : HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout octets))
    (λ_. next)

proc pour (kept : List Bytes) : HostIO AFull ExitCode visits [Console] =
  match kept {
    Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
    Cons octets older ↦ put octets (pour older)
  }

proc turns (rest : List Bytes) (kept : List Bytes) : HostIO AFull ExitCode visits [Console] =
  match rest {
    Nil ↦ pour kept;
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦ turns more (Cons Bytes octets kept)
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦ turns arguments (Nil Bytes)
  }
"#;

/// Sends every piece that it reads through a buffer, takes it out of the bracket, and
/// keeps the first one. A piece is 16 KiB: a native program needs a node for each
/// octet that it puts into a buffer, and the starter profile has 65,536.
const BODY: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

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

proc put
      (octets : Bytes) (next : HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout octets))
    (λ_. next)

proc copied
      (octets : Bytes) (buffer : BufferHandle)
    : HostIO AFull (ResourceBodyResult Unit Bytes)
    visits [FS] =
  host_bind
    AFull
    (Result ResourceError BufferSpan)
    (ResourceBodyResult Unit Bytes)
    (thaw AFull buffer (0 : Int) octets)
    (λanswer.
      match answer {
        Err _ ↦
          host_pure AFull (ResourceBodyResult Unit Bytes) (ResourceBodyErr Unit Bytes MkUnit);
        Ok span ↦
          host_bind
            AFull
            (Result ResourceError Bytes)
            (ResourceBodyResult Unit Bytes)
            (freeze AFull buffer span)
            (λfrozen.
              match frozen {
                Err _ ↦
                  host_pure
                    AFull
                    (ResourceBodyResult Unit Bytes)
                    (ResourceBodyErr Unit Bytes MkUnit);
                Ok back ↦
                  host_pure
                    AFull
                    (ResourceBodyResult Unit Bytes)
                    (ResourceBodyOk Unit Bytes back)
              })
      })

proc turns
      (rest : List Bytes) (kept : List Bytes)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match rest {
    Nil ↦
      match kept {
        Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (97 : UInt8));
        Cons octets _ ↦ put octets (host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
      };
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (16384 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦
              host_bind
                AFull
                (Result ResourceError (ResourceBracketResult Unit Bytes))
                ExitCode
                (withBuffer AFull Unit Bytes (16384 : Int) (copied octets))
                (λreturned.
                  match returned {
                    Ok (ResourceBracketOk back) ↦
                      match kept {
                        Nil ↦ turns more (Cons Bytes back (Nil Bytes));
                        Cons _ _ ↦ turns more kept
                      };
                    Ok (ResourceBracketBodyError _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (94 : UInt8));
                    Ok (ResourceBracketReleaseError _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (94 : UInt8));
                    Ok (ResourceBracketBodyAndReleaseError _ _) ↦
                      host_pure AFull ExitCode (ExitCode.Failure (94 : UInt8));
                    Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (94 : UInt8))
                  })
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match input {
    MkProcessInput arguments _ _ ↦ turns arguments (Nil Bytes)
  }
"#;

/// Reads a block, then the others in a loop of its own, and then writes the first
/// block. No node and no input of the loop has it: the call around the loop reads
/// it where the host put it.
const HELD: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (read, write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc put
      (octets : Bytes) (next : HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout octets))
    (λ_. next)

proc skim (rest : List Bytes) (total : Int) : HostIO AFull Int visits [Console] =
  match rest {
    Nil ↦ host_pure AFull Int total;
    Cons _ more ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        Int
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull Int (0 : Int);
            Ok ReadResult.Eof ↦ host_pure AFull Int (0 : Int);
            Ok (ReadResult.Chunk octets) ↦ skim more (add_int total (bytes_length octets))
          })
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [Console] =
  match input {
    MkProcessInput arguments _ _ ↦
      host_bind
        AFull
        (Result IOError ReadResult)
        ExitCode
        (host_console
          AFull
          (Result IOError ReadResult)
          (read ConsoleStream.Stdin (65536 : Int)))
        (λanswer.
          match answer {
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok ReadResult.Eof ↦ host_pure AFull ExitCode (ExitCode.Failure (98 : UInt8));
            Ok (ReadResult.Chunk octets) ↦
              host_bind
                AFull
                Int
                ExitCode
                (skim arguments (0 : Int))
                (λtotal.
                  match eq_int total (0 : Int) {
                    True ↦ host_pure AFull ExitCode (ExitCode.Failure (95 : UInt8));
                    False ↦ put octets (host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
                  })
          })
  }
"#;

struct Built {
    directory: tempfile::TempDir,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

/// Exit status, stdout and stderr.
type End = (Option<i32>, Vec<u8>, String);

impl Built {
    fn new(program: &str, data: usize) -> Self {
        let built = Self {
            directory: tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap(),
        };
        std::fs::write(built.path("program.ken"), program).unwrap();
        std::fs::write(built.path("profile.json"), profile(data)).unwrap();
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

    /// Both lanes read `blocks` in as many turns as they have arguments, and end
    /// with `expected` on stdout.
    fn assert_writes(&self, blocks: &[Vec<u8>], turns: usize, expected: &[u8]) {
        std::fs::write(self.path("input"), blocks.concat()).unwrap();
        let mut interpreter = ken();
        interpreter
            .arg("run")
            .arg(self.path("program.ken"))
            .arg("--");
        let native = Command::new(self.path("artifact/ken-starter"));
        for (lane, mut command) in [("interpreter", interpreter), ("native", native)] {
            let output = command
                .args(vec!["x"; turns])
                .stdin(File::open(self.path("input")).unwrap())
                .output()
                .unwrap();
            let end: End = (
                output.status.code(),
                output.stdout,
                String::from_utf8_lossy(&output.stderr).into_owned(),
            );
            assert_eq!((end.0, end.2), (Some(7), String::new()), "{lane}");
            // Not `assert_eq!`: it would print megabytes.
            let first = end
                .1
                .iter()
                .zip(expected)
                .position(|(left, right)| left != right);
            assert_eq!(
                (end.1.len(), first),
                (expected.len(), None),
                "{lane}: first difference"
            );
        }
    }

    /// The most memory the native program had in use while it read `octets` with
    /// `arguments` arguments.
    fn most_memory(&self, arguments: usize, octets: usize) -> usize {
        let input = self.path(&format!("zeros-{octets}"));
        File::create(&input)
            .unwrap()
            .set_len(octets as u64)
            .unwrap();
        let child = Command::new(self.path("artifact/ken-starter"))
            .args(vec!["x"; arguments])
            .stdin(File::open(&input).unwrap())
            .spawn()
            .unwrap();
        let id = libc::pid_t::try_from(child.id()).unwrap();
        let mut status = 0;
        // SAFETY: a `rusage` of zeros is valid. The child is this process's own and
        // is waited for only here, and both pointers are valid for the call.
        let (waited, usage) = unsafe {
            let mut usage: libc::rusage = std::mem::zeroed();
            (libc::wait4(id, &mut status, 0, &mut usage), usage)
        };
        assert_eq!(waited, id, "wait4: {}", std::io::Error::last_os_error());
        assert!(libc::WIFEXITED(status), "{octets} octets: status {status}");
        assert_eq!(libc::WEXITSTATUS(status), 7, "{octets} octets");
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
        usize::try_from(usage.ru_maxrss).unwrap() * 1024
    }
}

/// Blocks that all differ from each other, and in almost every octet, so that one
/// read in the place of another shows.
fn blocks(count: usize) -> Vec<Vec<u8>> {
    let octet = |block: usize, at: usize| ((block * 37 + at * (2 * block + 1)) % 251) as u8;
    (0..count)
        .map(|block| (0..BLOCK).map(|at| octet(block, at)).collect())
        .collect()
}

/// AC-1. A dropped block makes no node, so only what the replies count for can
/// bring the head of this loop to release them.
#[test]
fn a_loop_that_drops_its_blocks_needs_no_more_memory_for_more_of_them() {
    let built = Built::new(DROP, STARTER_DATA);
    let [few, many] = [50, 500].map(|turns| built.most_memory(turns, turns * BLOCK));
    eprintln!("50 blocks: {few} octets, 500 blocks: {many}");
    assert!(many < few + 8 * 1024 * 1024, "{few} octets, then {many}");
}

/// AC-1, where an answer costs more to keep than its octets: 160,000 of them.
#[test]
fn a_loop_that_drops_many_short_answers_needs_no_more_memory_for_them() {
    let built = Built::new(SIP, STARTER_DATA);
    let [few, many] = [50, 400].map(|side| built.most_memory(side, side * side * 100));
    eprintln!("2,500 answers: {few} octets, 160,000 answers: {many}");
    assert!(many < few + 8 * 1024 * 1024, "{few} octets, then {many}");
}

/// AC-2.
#[test]
fn the_first_block_is_kept_and_written_last() {
    let blocks = blocks(TURNS);
    Built::new(FIRST, STARTER_DATA).assert_writes(&blocks, TURNS, &blocks[0]);
}

/// AC-2.
#[test]
fn a_slice_of_every_block_is_kept() {
    let blocks = blocks(TURNS);
    let slices = blocks
        .iter()
        .flat_map(|block| &block[3..12])
        .copied()
        .collect::<Vec<_>>();
    Built::new(SLICE, STARTER_DATA).assert_writes(&blocks, TURNS, &slices);
}

/// AC-2.
#[test]
fn every_block_is_kept_in_a_list() {
    let blocks = blocks(TURNS);
    let backwards = blocks.iter().rev().flatten().copied().collect::<Vec<_>>();
    Built::new(LIST, 2 * TURNS * BLOCK).assert_writes(&blocks, TURNS, &backwards);
}

/// AC-2.
#[test]
fn a_block_that_a_resource_body_returns_is_kept() {
    let blocks = blocks(TURNS);
    // It reads a quarter of a block at a time. The host answers twice in a turn.
    Built::new(BODY, STARTER_DATA).assert_writes(&blocks, TURNS, &blocks[0][..BLOCK / 4]);
}

/// AC-2, and the row that AC-3's mutation turns red: a block read before a loop
/// began is not that loop's to release.
#[test]
fn a_block_read_before_a_loop_is_written_after_it() {
    let blocks = blocks(TURNS + 1);
    Built::new(HELD, STARTER_DATA).assert_writes(&blocks, TURNS, &blocks[0]);
}
