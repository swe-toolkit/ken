//! RT-NATIVE-LOOP-RELEASE-WALKS-ALL-IT-KEEPS: a native program needs memory for
//! what it uses, and not for what its profile would allow it.
//!
//! **MEASURED:** exit status and most resident memory of one program that makes
//! a few nodes, with limits whose tables would fill about 1.9 GB. **CLAIMED:** a
//! high limit costs a program that does not reach it nothing. **GAP:** one
//! program. The unit rows of `ken_runtime_support::boundary_value` hold that the
//! tables are zero, and that a refused reservation is a typed failure.
//!
//! **Promise class:** durable invariant.

#![cfg(target_os = "linux")]

#[path = "support/peak_memory.rs"]
mod peak_memory;

use std::path::Path;
use std::process::Command;

/// 4,194,304 nodes and room for as much as they can need, in each region.
const PROFILE: &str = r#"{"stack":{"bytes":8388608},"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304},"persistent":{"nodes":4194304,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304}}"#;

/// Counts its arguments through a list of its own.
const PROGRAM: &str = r#"program capabilities FS FullAccess, RootExecution Allow

import Capability.Process.Exit (host_pure)

fn lengths (words : List Bytes) : List Int =
  match words { Nil ↦ Nil Int; Cons word rest ↦ Cons Int (bytes_length word) (lengths rest) }

fn sum (numbers : List Int) (total : Int) : Int =
  match numbers { Nil ↦ total; Cons number rest ↦ sum rest (add_int total number) }

fn main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode =
  match input {
    MkProcessInput arguments _ _ ↦
      match eq_int (sum (lengths arguments) (0 : Int)) (6 : Int) {
        True ↦ host_pure FullAccess ExitCode (ExitCode.Failure (7 : UInt8));
        False ↦ host_pure FullAccess ExitCode (ExitCode.Failure (9 : UInt8))
      }
  }
"#;

/// In KiB.
const MOST: i64 = 32 * 1024;

/// AC-3.
#[test]
fn a_program_that_uses_few_nodes_stays_small_under_a_high_limit() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), PROGRAM).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "native build: {stderr}");

    let program = path("artifact/ken-starter");
    let input = Path::new("/dev/null");
    let peak = peak_memory::most_memory(&program, directory.path(), &["a", "bb", "ccc"], input);
    eprintln!("{peak} KiB at most");
    assert!(peak < MOST, "{peak} KiB");
}
