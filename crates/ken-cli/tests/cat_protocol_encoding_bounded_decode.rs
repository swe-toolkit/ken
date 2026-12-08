//! Spec 73 §1.5: the capped Varint read refuses an oversized length in
//! bounded time, observed in the interpreter. The rows follow the two timed
//! cases of seed-bounded-decode.md as landed in 6dc437073
//! (bounded-decode-rejected-length-budget and
//! uncapped-decode-comparison-budget-control) and the Architect AC-0
//! measurement (evt_nfwk09g3t5zd); no seed file is read at runtime. The value
//! rows and the passthrough rows are kernel rows in the ken-elaborator
//! cat_protocol_encoding_varint and cat_protocol_encoding_frame tests.

#![cfg(target_os = "linux")]

use std::fs::{self, File};
use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// The shared wall-clock deadline for every run, module loading included.
/// The seed's 10 seconds is the AC-0 harness sentinel on the Architect's
/// machine. MEASURED on this candidate in a debug build: the capped read of
/// the ten-octet length printed its refusal in 5.7 s alone and in 6.6 to
/// 7.7 s with eight copies running at once on eight cores. Nearly all of
/// that is loading and checking Varint. The uncapped twin printed nothing
/// and exhausted the native stack after 31 s. The deadline is 30 s so a
/// slower CI host does not fail the capped arm on load time; the
/// discrimination does not depend on it, because the uncapped arm passes
/// only by producing no label (killed at the deadline or exhausted), which
/// no deadline can turn into a label.
const DEADLINE: Duration = Duration::from_secs(30);

const COMMON: &str = r#"
import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_program)

import Core.Classes.LawfulClasses (leq_nat)

import Data.Numeric.Nat.Arithmetic (add)

import Protocol.Encoding.Varint
  (Octet, MkOctet, VarintResult, VarintValue, VarintIncomplete, VarintMalformed,
   VarintBounded, VarintWithin, VarintOverCap, decode, decode_within)

const n1 : Nat = Suc Zero
const n2 : Nat = Suc n1
const n4 : Nat = add n2 n2
const n8 : Nat = add n4 n4
const n16 : Nat = add n8 n8
const n32 : Nat = add n16 n16
const n64 : Nat = add n32 n32
const n128 : Nat = add n64 n64

const x01 : Octet = MkOctet True False False False False False False False
const x80 : Octet = MkOctet False False False False False False False True

const len128 : List Octet = Cons Octet x80 (Cons Octet x01 (Nil Octet))

const big : List Octet =
  Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80
    (Cons Octet x80 (Cons Octet x80 (Cons Octet x80 (Cons Octet x80
      (Cons Octet x01 (Nil Octet))))))))))

fn capped (b : VarintBounded) : String =
  match b {
    VarintWithin r ↦ "within";
    VarintOverCap ↦ "over cap"
  }

fn compare (ok : Bool) : String =
  match ok {
    True ↦ "within";
    False ↦ "over cap"
  }

fn uncapped (r : VarintResult) : String =
  match r {
    VarintValue n rest ↦ compare (leq_nat n n128);
    VarintIncomplete ↦ "incomplete";
    VarintMalformed ↦ "malformed"
  }
"#;

/// The program prints `label` and exits normally. Only `label` differs
/// between the four runs.
fn program(label: &str) -> String {
    format!(
        "program capabilities FS APartial\n{COMMON}\n\
         proc main\n      (_input : ProcessInput) (_caps : ProgramCaps APartial)\n    \
         : HostIO APartial ExitCode\n    visits [Console] =\n  \
         host_program APartial (print_line ({label}))\n"
    )
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Observation {
    /// `None` when the run was still going at the deadline and was killed.
    status: Option<ExitStatus>,
    stdout: String,
    stderr: String,
    elapsed: Duration,
}

/// Runs `ken run` on the program in its own process group with core dumps
/// off, and kills the whole group (the CLI and its elaboration worker) at
/// the deadline.
fn observe(name: &str, label: &str) -> Observation {
    let dir = repository().join("target/cat-protocol-encoding-bounded-decode");
    fs::create_dir_all(&dir).expect("create the program directory");
    let source = dir.join(format!("{name}.ken"));
    fs::write(&source, program(label)).expect("write the program");
    let stdout_path = dir.join(format!("{name}.stdout"));
    let stderr_path = dir.join(format!("{name}.stderr"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
    command
        .arg("run")
        .arg(&source)
        .current_dir(repository())
        .stdin(Stdio::null())
        .stdout(File::create(&stdout_path).expect("create stdout"))
        .stderr(File::create(&stderr_path).expect("create stderr"))
        .process_group(0);
    // SAFETY: the closure makes one async-signal-safe call in the child.
    unsafe {
        command.pre_exec(|| {
            let none = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let start = Instant::now();
    let mut child = command.spawn().expect("spawn `ken run`");
    let group = child.id() as libc::pid_t;
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll `ken run`") {
            break Some(status);
        }
        if start.elapsed() >= DEADLINE {
            break None;
        }
        thread::sleep(Duration::from_millis(20));
    };
    let elapsed = start.elapsed();
    // SAFETY: plain syscall; the group is ours and may already be gone.
    unsafe {
        libc::killpg(group, libc::SIGKILL);
    }
    child.wait().expect("reap `ken run`");
    let observation = Observation {
        status,
        stdout: fs::read_to_string(&stdout_path).expect("read stdout"),
        stderr: fs::read_to_string(&stderr_path).expect("read stderr"),
        elapsed,
    };
    eprintln!(
        "{name}: status {:?} after {:?}; stdout {:?}",
        observation.status, observation.elapsed, observation.stdout
    );
    observation
}

fn assert_prints(observation: &Observation, name: &str, expected: &str) {
    let Some(status) = observation.status else {
        panic!(
            "{name} must finish within {DEADLINE:?}; stderr: {}",
            observation.stderr
        );
    };
    assert!(
        status.success(),
        "{name} must exit normally, got {status:?}; stderr: {}",
        observation.stderr
    );
    assert_eq!(observation.stdout, expected, "{name} must print its label");
}

/// SOURCE: spec 73 §1.5 (the conformance discriminator paragraph);
/// seed-bounded-decode.md bounded-decode-rejected-length-budget and
/// uncapped-decode-comparison-budget-control; Architect AC-0 evt_nfwk09g3t5zd.
/// PROMISE CLASS: transition sentinel for the timed pair, as the seed labels
/// it. It retires or is re-baselined if the interpreter, the `Nat`
/// representation or this harness changes so that the uncapped twin finishes
/// within the deadline. The small-input controls are durable.
/// MEASURED: with the input, cap 128, interpreter, program and deadline held
/// fixed, and only the operation and input varied:
/// - controls: on `[0x80, 0x01]` (128) the capped read and the uncapped
///   decode-and-compare both print `within` and exit normally, so both
///   programs load, run and print;
/// - capped: on the ten-octet 2^63 length the capped read prints `over cap`
///   and exits normally within the deadline;
/// - uncapped twin: on the same input the uncapped decode, with `leq_nat`
///   forced to choose the label, prints no label by the deadline. It is
///   either still running when killed, or ends in resource exhaustion: the
///   CLI's native-stack diagnostic C0023 or death by signal. Any label, or
///   any other error, fails.
/// CLAIMED: the cap, not the input, bounds the capped read's work on this
/// input in this harness.
/// THE GAP: one interpreter observation on one input. It is not a checked
/// complexity bound or a portable time, stack or allocation guarantee.
#[test]
fn capped_read_refuses_in_time_and_uncapped_twin_does_not_finish() {
    let capped_control = observe("capped_small", "capped (decode_within n128 len128)");
    assert_prints(&capped_control, "the capped control", "within\n");
    let uncapped_control = observe("uncapped_small", "uncapped (decode len128)");
    assert_prints(&uncapped_control, "the uncapped control", "within\n");

    let capped = observe("capped_big", "capped (decode_within n128 big)");
    assert_prints(&capped, "the capped read of 2^63", "over cap\n");

    let twin = observe("uncapped_big", "uncapped (decode big)");
    assert!(
        twin.stdout.is_empty(),
        "the uncapped twin must print no label, printed {:?}",
        twin.stdout
    );
    if let Some(status) = twin.status {
        let exhausted = twin.stderr.contains("error[C0023]") || status.signal().is_some();
        assert!(
            !status.success() && exhausted,
            "an uncapped twin that ends before the deadline must end in resource \
             exhaustion, got {status:?}; stderr: {}",
            twin.stderr
        );
    }
}
