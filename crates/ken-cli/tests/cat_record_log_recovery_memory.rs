//! APP-KV-SERVICE-RUNS-NATIVELY: `Protocol.Encoding.RecordLog.recover` keeps the records
//! that it found, and nothing else for a record behind it.
//!
//! **MEASURED:** the exit status of one native program that recovers a log of 2,000 records
//! of 14 octets, with room for 131,072 persistent nodes. The program checks the number of
//! records and the offset. **CLAIMED:** `recover` is a loop. One that takes a record off the
//! log and puts it in front of what it recovers afterwards gives the same answer, but keeps
//! the rest of the log of every step until the end. It needs some 380,000 nodes here and
//! exits 1; the loop needs 30,000. **THE GAP:** one log, and no bound on the time.
//!
//! **Promise class:** durable invariant. The limit is a third of what the one form needs and
//! four times what the other does, so it states no number of either.

#![cfg(target_os = "linux")]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;

const PROGRAM: &str = r#"program capabilities FS APartial

import Capability.Process.Exit (host_pure)

import Data.Collections.List (length)

import Data.Numeric.Nat.Arithmetic (nat_to_int)

import Protocol.Encoding.RecordLog (Recovered, Recovery, recover)

import Protocol.Encoding.Varint (from_host, Octet)

fn judged (found : Recovery) (octets : Int) : ExitCode =
  match found {
    Recovered records valid ↦
      match eq_int (nat_to_int valid) octets {
        True ↦
          match eq_int (mul_int (nat_to_int (length (List Octet) records)) (14 : Int)) octets {
            True ↦ ExitCode.Failure (7 : UInt8);
            False ↦ ExitCode.Failure (8 : UInt8)
          };
        False ↦ ExitCode.Failure (9 : UInt8)
      }
  }

fn main (input : ProcessInput) (_caps : ProgramCaps APartial) : HostIO APartial ExitCode =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure (2 : UInt8));
        Cons log _ ↦
          host_pure
            APartial
            ExitCode
            (judged (recover (from_host (bytes_to_list log))) (bytes_length log))
      }
  }
"#;

/// Ample but for the persistent nodes.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":4194304,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304},"persistent":{"nodes":131072,"words":33554432,"data_bytes":67108864,"native_int_limbs":4194304}}"#;

/// The record of the payload `123456789`, as the page of the package writes it out: the
/// length, the checksum 0xCBF43926 from its lowest octet up, and the payload.
const RECORD: &[u8] = b"\x0d\x26\x39\xf4\xcb123456789";

const RECORDS: usize = 2_000;

#[test]
fn recovery_keeps_nothing_for_a_record_behind_it() {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), PROGRAM).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let build = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args(["program.ken", "artifact", "profile.json"].map(path))
        .output()
        .unwrap();
    assert!(build.status.success(), "{build:?}");

    let log = RECORD.repeat(RECORDS);
    let recovered = Command::new(path("artifact/ken-starter"))
        .arg(OsStr::from_bytes(&log))
        .output()
        .unwrap();
    assert_eq!(recovered.status.code(), Some(7), "{recovered:?}");
}
