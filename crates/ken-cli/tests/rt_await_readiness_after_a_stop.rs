//! CAT-SERVICE-GOES-ON-AFTER-A-STOP: `await_readiness` of `Capability.System.Readiness` in a
//! program that is stopped and goes on, as with Ctrl-Z and `fg`. Each row runs through the
//! interpreter and as a native program.
//!
//! SOURCE: `spec/30-surface/38-ffi-io.md` §1.16.3 (the deadline of a wait, and the interrupted
//! wait that the host does not repeat).
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[path = "support/stopped_program.rs"]
mod stopped_program;

use stopped_program::{go_on, stop_the_waiting};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Waits once in a set without a member, until `ALLOWANCE` nanoseconds after its start, and says
/// how the wait has ended.
const PROGRAM: &str = r#"program capabilities FS ReadOnly

import Capability.Console.Text (print_line)

import Capability.Process.Exit (host_bind, host_clock, host_console, host_pure)

import Capability.System.Readiness
  (ReadinessExpired, ReadinessOutcome, ReadinessReady, WAIT, with_readiness_set)

import Capability.System.Resource
  (ResourceBodyOk, ResourceBodyResult, ResourceBracketResult)

import Capability.Time.Monotonic (monotonic_now)

fn told (answer : Result ResourceError ReadinessOutcome) : String =
  match answer {
    Ok ReadinessExpired ↦ "expired";
    Ok (ReadinessReady _ _) ↦ "ready";
    Err (ResourceError.ResourceHostIO IOError.Interrupted) ↦ "interrupted";
    Err _ ↦ "failed"
  }

fn later (start : MonotonicInstant) : Deadline =
  match start {
    MonotonicInstant.MkMonotonicInstant now ↦
      Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant (add_int now ALLOWANCE))
  }

proc wait_in
      (deadline : Deadline) (set : Resource ResourceKind.ReadinessSet)
    : HostIO ReadOnly (ResourceBodyResult Unit Unit)
    visits [FS, Console] =
  host_bind
    ReadOnly
    Unit
    (ResourceBodyResult Unit Unit)
    (host_console ReadOnly Unit (print_line "waiting"))
    (λ_.
      host_bind
        ReadOnly
        (Result ResourceError ReadinessOutcome)
        (ResourceBodyResult Unit Unit)
        (WAIT ReadOnly set deadline)
        (λanswer.
          host_bind
            ReadOnly
            Unit
            (ResourceBodyResult Unit Unit)
            (host_console ReadOnly Unit (print_line (told answer)))
            (λ_.
              host_pure
                ReadOnly
                (ResourceBodyResult Unit Unit)
                (ResourceBodyOk Unit Unit MkUnit))))

proc main
      (_input : ProcessInput) (_caps : ProgramCaps ReadOnly)
    : HostIO ReadOnly ExitCode
    visits [FS, Clock, Console] =
  host_bind
    ReadOnly
    MonotonicInstant
    ExitCode
    (host_clock ReadOnly MonotonicInstant monotonic_now)
    (λstart.
      host_bind
        ReadOnly
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (with_readiness_set ReadOnly Unit Unit (wait_in (later start)))
        (λ_. host_pure ReadOnly ExitCode ExitCode.Success))
"#;

#[derive(Clone, Copy, Debug)]
enum Lane {
    Interpreter,
    Native,
}

/// The program with `wait` as the function that waits, in `folder`.
fn command(lane: Lane, folder: &Path, wait: &str, allowance: Duration) -> Command {
    let source = folder.join("program.ken");
    let program = PROGRAM
        .replace("WAIT", wait)
        .replace("ALLOWANCE", &allowance.as_nanos().to_string());
    std::fs::write(&source, program).unwrap();
    let mut ken = Command::new(env!("CARGO_BIN_EXE_ken"));
    match lane {
        Lane::Interpreter => {
            ken.arg("run").arg(source);
            ken
        }
        Lane::Native => {
            let [profile, native]: [PathBuf; 2] =
                ["profile.json", "native"].map(|name| folder.join(name));
            std::fs::write(&profile, PROFILE).unwrap();
            ken.arg("native-build").args([&source, &native, &profile]);
            let built = ken.output().unwrap();
            assert!(built.status.success(), "{built:?}");
            Command::new(native.join("ken-starter"))
        }
    }
}

/// A program that leads a group of its own, which ends with the test.
struct Started(Child);

impl Drop for Started {
    fn drop(&mut self) {
        // SAFETY: the child leads this group and has not been reaped, or the group is gone.
        unsafe { libc::kill(-(self.0.id() as i32), libc::SIGKILL) };
        let _ = self.0.wait();
    }
}

/// Runs the program, stops it for `pause` while it waits, and lets it go on. Returns how the
/// wait has ended, and the time from the start of the program to its end and from the moment
/// that it waits.
fn stopped_for(
    pause: Duration,
    lane: Lane,
    wait: &str,
    allowance: Duration,
) -> (String, Duration, Duration) {
    // Under the workspace: `ken run` looks for the catalog above the program.
    let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let mut program = command(lane, folder.path(), wait, allowance);
    program
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped());
    let begun = Instant::now();
    let mut started = Started(program.spawn().unwrap());
    let mut output = BufReader::new(started.0.stdout.take().unwrap());
    let mut line = String::new();
    output.read_line(&mut line).unwrap();
    assert_eq!(line, "waiting\n", "{lane:?}");
    let waiting = Instant::now();
    let leader = started.0.id();
    stop_the_waiting(leader);
    thread::sleep(pause);
    go_on(leader);
    let mut told = String::new();
    output.read_to_string(&mut told).unwrap();
    let (from_start, from_wait) = (begun.elapsed(), waiting.elapsed());
    assert_eq!(started.0.wait().unwrap().code(), Some(0), "{lane:?}");
    (told, from_start, from_wait)
}

/// The stop is long enough that a wait for the whole allowance from there, or a deadline that
/// moves by the length of the stop, would end after `TOO_LATE`.
const ALLOWANCE: Duration = Duration::from_secs(15);
const PAUSE: Duration = Duration::from_secs(12);
const TOO_LATE: Duration = Duration::from_secs(25);

fn the_deadline_stays(lane: Lane) {
    let (told, from_start, from_wait) = stopped_for(PAUSE, lane, "await_readiness", ALLOWANCE);
    eprintln!("{lane:?}: {from_start:?} from the start, {from_wait:?} from the wait");
    assert_eq!(told, "expired\n", "{lane:?}");
    assert!(from_start >= ALLOWANCE, "{lane:?}: {from_start:?}");
    assert!(from_wait < TOO_LATE, "{lane:?}: {from_wait:?}");
}

/// Durable invariant. MEASURED: what the program says, and when, if it is stopped for 12 s of a
/// wait of 15 s. CLAIMED: an interrupted wait goes on to the same point in time. THE GAP: one
/// stop, and a set without a member; the rows of the services stop one that has some.
#[test]
fn the_deadline_stays_where_it_was() {
    the_deadline_stays(Lane::Interpreter);
}

/// As `the_deadline_stays_where_it_was`.
#[test]
fn the_deadline_stays_where_it_was_natively() {
    the_deadline_stays(Lane::Native);
}

/// Durable invariant, and the control of the two rows above. MEASURED: with `readiness_wait` in
/// place of `await_readiness` the same program says `interrupted`. CLAIMED: the stop reaches the
/// wait, and the host hands the interruption on. THE GAP: an interruption by a stop only.
#[test]
fn the_wait_of_the_host_ends_at_a_stop() {
    for lane in [Lane::Interpreter, Lane::Native] {
        let (told, ..) = stopped_for(Duration::ZERO, lane, "readiness_wait", ALLOWANCE);
        assert_eq!(told, "interrupted\n", "{lane:?}");
    }
}
