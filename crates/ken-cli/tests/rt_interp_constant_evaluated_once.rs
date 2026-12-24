//! RT-INTERP-CONSTANT-EVALUATED-ONCE: `ken run` evaluates a constant once in a
//! whole run, however many host operations use it.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A program that writes one octet `writes` times, each write asking whether a
/// constant that takes work to evaluate is zero.
fn program(writes: usize) -> String {
    let count = "Suc (".repeat(writes) + "Zero" + &")".repeat(writes);
    format!(
        "program capabilities FS APartial

import Capability.Console.Text (write)
import Capability.Process.Exit (host_bind, host_console, host_pure)
import Data.Numeric.Nat.Arithmetic (mul)

const eight : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))

const large : Nat = mul (mul eight (mul eight eight)) (mul eight eight)

fn octet (n : Nat) : Bytes =
  match n {{ Zero |-> bytes_encode \"0\"; Suc _ |-> bytes_encode \"+\" }}

proc writes (n : Nat) : HostIO APartial ExitCode visits [Console] =
  match n {{
    Zero |-> host_pure APartial ExitCode ExitCode.Success;
    Suc m |->
      host_bind APartial (Result IOError Unit) ExitCode
        (host_console APartial (Result IOError Unit)
          (write ConsoleStream.Stdout (octet large)))
        (\\_. writes m)
  }}

proc main (_input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [Console] =
  writes ({count})
"
    )
}

/// How long `ken run` of `program(writes)` takes. It is stopped at `limit`.
fn run(writes: usize, limit: Duration) -> Duration {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    let output = directory.path().join("output");
    std::fs::write(&source, program(writes)).unwrap();
    let started = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("run")
        .arg(&source)
        .stdin(Stdio::null())
        .stdout(std::fs::File::create(&output).unwrap())
        .spawn()
        .unwrap();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > limit {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{writes} writes took more than {limit:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let elapsed = started.elapsed();
    assert!(status.success(), "{writes} writes: {status}");
    assert_eq!(std::fs::read(&output).unwrap(), b"+".repeat(writes));
    elapsed
}

/// Durable invariant. MEASURED: the time of a hundred writes against that of one.
/// Evaluating the constant takes longer than the rest of the run, so doing it at
/// every write took about 30 times as long. CLAIMED: one scope spans the run, so
/// the value outlives the host step that first used it. GAP: this compares
/// times; `ken-interp`'s `constant_evaluated_once_tests` counts the work.
#[test]
fn a_hundred_writes_take_about_as_long_as_one() {
    let one = run(1, Duration::from_secs(300));
    run(100, one * 8);
}
