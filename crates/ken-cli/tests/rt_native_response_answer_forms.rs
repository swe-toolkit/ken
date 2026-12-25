//! RT-NATIVE-CARRIED-ANSWER-AT-A-RESPONSE-OWNER: a program that uses the answer
//! of a directory read, a name lookup or the wall clock directly in a bracket
//! body builds natively.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes. **CLAIMED:** the
//! native lane accepts the form in which each of these operations answers, and
//! hands that answer on unchanged. **GAP:** no program here reaches the check of
//! a response that its handler performs, or that of a unit-less one; they ask
//! the same table.
//!
//! **Promise class:** durable invariants. Each output is a normative
//! compatibility vector, read off the program.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// The program opens the directory its first argument names, runs `BODY` in
/// that bracket, and prints the text the body gives.
const PROGRAM: &str = r#"program capabilities FS APartial, Resolve Table "./hosts.table"

import Capability.Console.Text (write)

import Capability.Filesystem.Authority (withDirectory)

import Capability.Net.Resolve (resolve_name)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.System.IO (readDirectoryBatch)

import Capability.System.Resource
  (ResourceBodyOk,
    ResourceBodyResult,
    ResourceBracketBodyAndReleaseError,
    ResourceBracketBodyError,
    ResourceBracketOk,
    ResourceBracketReleaseError,
    ResourceBracketResult)

import Capability.Time.WallClock (wall_now)

const Body : Type = ResourceBodyResult Unit Bytes

const Batch : Type = Result ResourceError DirectoryProgress

const Lookup : Type = Result ResourceError (List SocketAddress)

const Written : Type = Result IOError Unit

const Inner : Type = ResourceBracketResult Unit DirectoryHandle

fn batch (answer : Batch) : Bytes =
  match answer {
    Err _ ↦ bytes_encode "failed\n";
    Ok progress ↦
      match progress {
        DirectoryProgress.DirectoryEntries _ ↦ bytes_encode "entries\n";
        DirectoryProgress.DirectoryEnd ↦ bytes_encode "end\n"
      }
  }

fn lookup (answer : Lookup) : Bytes =
  match answer {
    Err _ ↦ bytes_encode "failed\n";
    Ok all ↦ match all { Nil ↦ bytes_encode "none\n"; Cons _ _ ↦ bytes_encode "found\n" }
  }

fn written (answer : Written) : Bytes =
  match answer { Err _ ↦ bytes_encode "not written\n"; Ok _ ↦ bytes_encode "written\n" }

fn between (low : Int) (high : Int) (now : Instant) : Bytes =
  match now {
    Instant.MkInstant stamp ↦
      match leq_int low stamp {
        False ↦ bytes_encode "early\n";
        True ↦
          match leq_int stamp high {
            True ↦ bytes_encode "in range\n";
            False ↦ bytes_encode "late\n"
          }
      }
  }

proc say (text : Bytes) : HostIO APartial Written visits [Console] =
  host_console APartial Written (write ConsoleStream.Stdout text)

fn stop (code : UInt8) : HostIO APartial ExitCode =
  host_pure APartial ExitCode (ExitCode.Failure code)

proc go (cap : Cap APartial) (path : Bytes) (name : Bytes)
    : HostIO APartial ExitCode visits [FS, Resolve, Clock, Console] =
  host_bind
    APartial
    (Result FileError (ResourceBracketResult Unit Bytes))
    ExitCode
    (withDirectory APartial Unit Bytes cap path (λdir. BODY))
    (λopened.
      match opened {
        Err _ ↦ stop 4;
        Ok bracket ↦
          match bracket {
            ResourceBracketOk text ↦
              host_bind
                APartial
                Written
                ExitCode
                (say text)
                (λ_. host_pure APartial ExitCode ExitCode.Success);
            ResourceBracketBodyError _ ↦ stop 5;
            ResourceBracketReleaseError _ ↦ stop 6;
            ResourceBracketBodyAndReleaseError _ _ ↦ stop 7
          }
      })

proc main (input : ProcessInput) (caps : ProgramCaps APartial)
    : HostIO APartial ExitCode visits [FS, Resolve, Clock, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      match input {
        MkProcessInput arguments _ _ ↦
          match arguments {
            Nil ↦ stop 2;
            Cons path rest ↦
              match rest { Nil ↦ go cap path (bytes_encode ""); Cons name _ ↦ go cap path name }
          }
      }
  }
"#;

fn then(result: &str, first: &str, binder: &str, rest: &str) -> String {
    format!("(host_bind APartial {result} Body {first} (λ{binder}. {rest}))")
}

fn give(text: &str) -> String {
    format!("(host_pure APartial Body (ResourceBodyOk Unit Bytes {text}))")
}

const READ: &str = "(readDirectoryBatch APartial dir)";
const SAY: &str = r#"(say (bytes_encode "said\n"))"#;

struct Built {
    directory: tempfile::TempDir,
    program: PathBuf,
    starter: PathBuf,
}

fn build(body: &str) -> Built {
    // Below the checkout, where the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).expect("isolated directory");
    let root = directory.path();
    std::fs::create_dir(root.join("empty")).unwrap();
    std::fs::create_dir(root.join("full")).unwrap();
    std::fs::write(root.join("full/entry"), b"x").unwrap();
    std::fs::write(root.join("hosts.table"), "127.0.0.1 here\n").unwrap();
    std::fs::write(root.join("profile.json"), PROFILE).unwrap();
    let program = root.join("program.ken");
    std::fs::write(&program, PROGRAM.replace("BODY", body)).unwrap();
    let artifacts = root.join("artifacts");
    std::fs::create_dir(&artifacts).unwrap();
    let built = Command::new(KEN)
        .current_dir(root)
        .arg("native-build")
        .args([&program, &artifacts, &root.join("profile.json")])
        .output()
        .expect("native build");
    assert!(
        built.status.success(),
        "the program does not build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let starter = PathBuf::from(String::from_utf8(built.stdout).unwrap().trim());
    Built {
        directory,
        program,
        starter,
    }
}

impl Built {
    /// Both lanes print `output`, nothing on stderr, and succeed.
    fn assert_prints(&self, arguments: &[&str], output: &str) {
        let mut interpreter = Command::new(KEN);
        interpreter.arg("run").arg(&self.program).arg("--");
        for (lane, mut command) in [
            ("interpreter", interpreter),
            ("native", Command::new(&self.starter)),
        ] {
            let ended = command
                .current_dir(self.directory.path())
                .args(arguments)
                .output()
                .expect("the program runs");
            assert_eq!(
                (
                    ended.status.code(),
                    String::from_utf8_lossy(&ended.stdout).as_ref(),
                    String::from_utf8_lossy(&ended.stderr).as_ref(),
                ),
                (Some(0), output, ""),
                "{lane}, {arguments:?}"
            );
        }
    }
}

#[test]
fn one_directory_read_in_a_bracket_body() {
    let built = build(&then("Batch", READ, "a", &give("(batch a)")));
    built.assert_prints(&["full"], "entries\n");
    built.assert_prints(&["empty"], "end\n");
}

/// The inner bracket gives its handle away and closes, so the read of that
/// handle fails every time.
#[test]
fn a_directory_read_that_fails() {
    let no = give(r#"(bytes_encode "no handle\n")"#);
    let read = then(
        "Batch",
        "(readDirectoryBatch APartial closed)",
        "a",
        &give("(batch a)"),
    );
    let closed = "(withDirectory APartial Unit DirectoryHandle cap path (λinner. host_pure \
                  APartial (ResourceBodyResult Unit DirectoryHandle) (ResourceBodyOk Unit \
                  DirectoryHandle inner)))";
    let opened = format!(
        "match o {{ Err _ ↦ {no}; Ok b ↦ match b {{ ResourceBracketOk closed ↦ {read}; \
         ResourceBracketBodyError _ ↦ {no}; ResourceBracketReleaseError _ ↦ {no}; \
         ResourceBracketBodyAndReleaseError _ _ ↦ {no} }} }}"
    );
    build(&then("(Result FileError Inner)", closed, "o", &opened))
        .assert_prints(&["full"], "failed\n");
}

#[test]
fn two_directory_reads_give_both_answers() {
    let last = then(
        "Batch",
        READ,
        "b",
        &give("(bytes_concat (batch a) (batch b))"),
    );
    let built = build(&then("Batch", READ, "a", &last));
    built.assert_prints(&["full"], "entries\nend\n");
    built.assert_prints(&["empty"], "end\nend\n");
}

#[test]
fn a_directory_read_beside_a_write() {
    let write = then(
        "Written",
        SAY,
        "w",
        &give("(bytes_concat (batch a) (written w))"),
    );
    build(&then("Batch", READ, "a", &write)).assert_prints(&["full"], "said\nentries\nwritten\n");
    let read = then(
        "Batch",
        READ,
        "a",
        &give("(bytes_concat (written w) (batch a))"),
    );
    build(&then("Written", SAY, "w", &read)).assert_prints(&["full"], "said\nwritten\nentries\n");
}

#[test]
fn one_name_lookup_in_a_bracket_body() {
    let built = build(&then(
        "Lookup",
        "(resolve_name APartial cap name (80 : UInt16))",
        "a",
        &give("(lookup a)"),
    ));
    built.assert_prints(&["full", "here"], "found\n");
    built.assert_prints(&["full", "absent"], "failed\n");
}

/// The program compares the stamp with two literals: the time just before the
/// build, and one day later.
#[test]
fn the_wall_clock_in_a_bracket_body() {
    let low = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_nanos();
    let high = low + 24 * 60 * 60 * 1_000_000_000;
    build(&then(
        "Instant",
        "(host_clock APartial Instant wall_now)",
        "now",
        &give(&format!("(between ({low} : Int) ({high} : Int) now)")),
    ))
    .assert_prints(&["full"], "in range\n");
}
