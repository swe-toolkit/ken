//! Interpreter and native parity, with remaining refusals for spec 38 §1.16.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;
const PAIRS: &str = "px12_readiness_pairs.ken";
const CHILD: &str = "px12_readiness_child.ken";
const RELEASED_MEMBER: &str = "px12_readiness_released_member.ken";
const MODES: &str = "px12_readiness_modes.ken";
const MODES_FIRST_EVENTS: &str = "px12_readiness_modes_first_events.ken";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn assert_success(name: &str, output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{name}: {output:?}"
    );
}

fn run(name: &str, cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd)
        .arg("run")
        .arg(fixture(name))
        .output()
        .unwrap()
}

/// Durable invariant. MEASURED: the listener sees a queued connection, then
/// reports Expired after deregistration and before accept. The idle pairs
/// expire at a deadline already reached on entry, and only tag 2 is ready
/// after sending to pair 2. CLAIMED: dispatch reports registered readiness,
/// not registration order. GAP: no EPOLLERR-only or peer-closed witness.
#[test]
fn listener_and_second_stream_pair_are_selected_not_just_first_registered() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("payload"), b"x").unwrap();
    assert_native_parity(PAIRS, root.path());
}

/// Durable invariant. MEASURED: the program sees the expected child tag
/// and interest, can still wait for exit status, and sees readiness again.
/// GAP: the CLI cannot distinguish the polling and sweep leaves; host rows do.
#[test]
fn child_readiness_preserves_wait_status_and_level_reporting() {
    let root = tempfile::tempdir().unwrap();
    assert_native_parity(CHILD, root.path());
}

/// Durable invariant. MEASURED: an explicitly closed child pipe is refused
/// with exactly Closed by both lanes when registered in a fresh
/// live set. CLAIMED: registration refuses a released member. GAP: this
/// observes the typed outcome, not where admission rejects the token.
#[test]
fn registering_a_released_member_refuses_closed() {
    let root = tempfile::tempdir().unwrap();
    assert_native_parity(RELEASED_MEMBER, root.path());
}

const PIPE_CHILD: &str = r#"
program capabilities FS AFull, Process, RootExecution Allow

import Capability.Process.Child
  (ChildPipe,
    close_pipe_read,
    close_pipe_write,
    read_pipe,
    spawn_plan,
    take_stderr,
    take_stdin,
    take_stdout,
    wait_child,
    withChild,
    with_stderr,
    with_stdin,
    with_stdout,
    write_pipe)

import Capability.Process.Exit (host_bind, host_clock, host_pure)

import Capability.System.Buffer (BufferHandle, BufferWindow, MkBufferWindow)

import Capability.System.IO (spanBytes)

import Capability.System.Readiness
  (LevelTriggered,
    MemberReady,
    MemberReleased,
    PeerClosedInterest,
    ReadableInterest,
    ReadinessExpired,
    ReadinessOutcome,
    ReadinessReady,
    WritableInterest,
    readiness_deregister,
    readiness_register,
    readiness_wait,
    with_readiness_set)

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

import Capability.Time.Monotonic (monotonic_now)

const Body : Type = ResourceBodyResult Unit Unit

const Set : Type = Resource ResourceKind.ReadinessSet

const Reader : Type = Resource ResourceKind.PipeRead

const Writer : Type = Resource ResourceKind.PipeWrite

const Child : Type = Resource ResourceKind.ChildProcess

const failed : HostIO AFull Body = host_pure AFull Body (ResourceBodyErr Unit Unit MkUnit)

const passed : HostIO AFull Body = host_pure AFull Body (ResourceBodyOk Unit Unit MkUnit)

const now_or_expired : Deadline =
  Deadline.MkDeadline (MonotonicInstant.MkMonotonicInstant (0 : Int))

const window : BufferWindow = MkBufferWindow (0 : Int) (1 : Int)

proc on_ok
      (a : Type) (action : HostIO AFull (Result ResourceError a)) (next : a → HostIO AFull Body)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  host_bind
    AFull
    (Result ResourceError a)
    Body
    action
    (λobserved.
      match observed {
        Ok value ↦ next value;
        Err _ ↦ failed
      })

proc as_body
      (action : HostIO AFull (Result ResourceError (ResourceBracketResult Unit Unit)))
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    (ResourceBracketResult Unit Unit)
    action
    (λobserved.
      match observed {
        ResourceBracketOk _ ↦ passed;
        ResourceBracketBodyError _ ↦ failed;
        ResourceBracketReleaseError _ ↦ failed;
        ResourceBracketBodyAndReleaseError _ _ ↦ failed
      })

proc retire_stdout
      (set : Set) (stdout : Reader)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    Unit
    (readiness_deregister AFull set (2 : UInt16))
    (λ_.
      on_ok
        Unit
        (close_pipe_read AFull stdout)
        (λ_.
          on_ok
            ReadinessOutcome
            (readiness_wait AFull set now_or_expired)
            (λreleased.
              match released {
                ReadinessReady (MemberReleased 3) Nil ↦
                  on_ok
                    ReadinessOutcome
                    (readiness_wait AFull set now_or_expired)
                    (λagain.
                      match again {
                        ReadinessExpired ↦ passed;
                        ReadinessReady _ _ ↦ failed
                      });
                ReadinessReady _ _ ↦ failed;
                ReadinessExpired ↦ failed
              })))

proc after_exit
      (set : Set) (buffer : BufferHandle) (stdout : Reader) (stderr : Reader)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    ReadinessOutcome
    (readiness_wait AFull set now_or_expired)
    (λevents.
      match events {
        ReadinessReady
          (MemberReady 2 ReadableInterest)
          (Cons (MemberReady 3 PeerClosedInterest) Nil) ↦
          on_ok
            ReadProgress
            (read_pipe AFull stdout buffer window)
            (λeof.
              match eof {
                ReadProgress.ReadEof ↦
                  on_ok
                    ReadProgress
                    (read_pipe AFull stderr buffer window)
                    (λread.
                      match read {
                        ReadProgress.ReadSome span _ ↦
                          on_ok
                            Bytes
                            (spanBytes AFull buffer span)
                            (λbytes.
                              match bytes_to_list bytes {
                                Cons byte Nil ↦
                                  match eq_int (uint8_to_int byte) (121 : Int) {
                                    True ↦ retire_stdout set stdout;
                                    False ↦ failed
                                  };
                                Cons _ _ ↦ failed;
                                Nil ↦ failed
                              });
                        ReadProgress.ReadEof ↦ failed
                      });
                ReadProgress.ReadSome _ _ ↦ failed
              });
        ReadinessReady _ _ ↦ failed;
        ReadinessExpired ↦ failed
      })

proc send_stdout_back
      (set : Set)
      (child : Child)
      (buffer : BufferHandle)
      (stdout : Reader)
      (stderr : Reader)
      (stdin : Writer)
      (span : BufferSpan)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    Unit
    (readiness_deregister AFull set (1 : UInt16))
    (λ_.
      on_ok
        Unit
        (readiness_register
          AFull
          set
          ResourceKind.PipeRead
          stdout
          PeerClosedInterest
          LevelTriggered
          (3 : UInt16))
        (λ_.
          on_ok
            Unit
            (readiness_register
              AFull
              set
              ResourceKind.PipeWrite
              stdin
              WritableInterest
              LevelTriggered
              (4 : UInt16))
            (λ_.
              on_ok
                ReadinessOutcome
                (readiness_wait AFull set now_or_expired)
                (λevents.
                  match events {
                    ReadinessReady (MemberReady 4 WritableInterest) Nil ↦
                      on_ok
                        WriteProgress
                        (write_pipe AFull stdin buffer span)
                        (λ_.
                          on_ok
                            Unit
                            (readiness_deregister AFull set (4 : UInt16))
                            (λ_.
                              on_ok
                                Unit
                                (close_pipe_write AFull stdin)
                                (λ_.
                                  on_ok
                                    ChildExit
                                    (wait_child AFull child)
                                    (λstatus.
                                      match status {
                                        ChildExit.Exited code ↦
                                          match eq_int (uint8_to_int code) (0 : Int) {
                                            True ↦ after_exit set buffer stdout stderr;
                                            False ↦ failed
                                          };
                                        ChildExit.Signaled _ ↦ failed
                                      }))));
                    ReadinessReady _ _ ↦ failed;
                    ReadinessExpired ↦ failed
                  }))))

proc watch_pipes
      (child : Child)
      (buffer : BufferHandle)
      (stdout : Reader)
      (stderr : Reader)
      (stdin : Writer)
      (set : Set)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    Unit
    (readiness_register
      AFull
      set
      ResourceKind.PipeRead
      stdout
      ReadableInterest
      LevelTriggered
      (1 : UInt16))
    (λ_.
      on_ok
        Unit
        (readiness_register
          AFull
          set
          ResourceKind.PipeRead
          stderr
          ReadableInterest
          LevelTriggered
          (2 : UInt16))
        (λ_.
          host_bind
            AFull
            MonotonicInstant
            Body
            (host_clock AFull MonotonicInstant monotonic_now)
            (λnow.
              match now {
                MonotonicInstant.MkMonotonicInstant n ↦
                  on_ok
                    ReadinessOutcome
                    (readiness_wait
                      AFull
                      set
                      (Deadline.MkDeadline
                        (MonotonicInstant.MkMonotonicInstant (add_int n (5000000000 : Int)))))
                    (λevents.
                      match events {
                        ReadinessReady (MemberReady 1 ReadableInterest) Nil ↦
                          on_ok
                            ReadProgress
                            (read_pipe AFull stdout buffer window)
                            (λread.
                              match read {
                                ReadProgress.ReadSome span _ ↦
                                  send_stdout_back set child buffer stdout stderr stdin span;
                                ReadProgress.ReadEof ↦ failed
                              });
                        ReadinessReady _ _ ↦ failed;
                        ReadinessExpired ↦ failed
                      })
              })))

proc child_body
      (buffer : BufferHandle) (child : Child)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  on_ok
    Reader
    (take_stdout AFull child)
    (λstdout.
      on_ok
        Reader
        (take_stderr AFull child)
        (λstderr.
          on_ok
            Writer
            (take_stdin AFull child)
            (λstdin.
              as_body
                (with_readiness_set
                  AFull
                  Unit
                  Unit
                  (watch_pipes child buffer stdout stderr stdin)))))

proc buffer_body
      (cap : Cap AFull) (buffer : BufferHandle)
    : HostIO AFull Body
    visits [FS, Process, Clock] =
  as_body
    (withChild
      AFull
      Unit
      Unit
      cap
      (with_stdin
        (with_stdout
          (with_stderr
            (spawn_plan
              (bytes_encode "/bin/sh")
              (Cons
                Bytes
                (bytes_encode "sh")
                (Cons
                  Bytes
                  (bytes_encode "-c")
                  (Cons
                    Bytes
                    (bytes_encode
                      "printf x; IFS= read -r line; test \"$line\" = x || exit 1; exec 1>&-; printf y >&2")
                    (Nil Bytes)))))
            ChildPipe)
          ChildPipe)
        ChildPipe)
      (child_body buffer))

proc main
      (_input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Process, Clock] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      host_bind
        AFull
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (withBuffer AFull Unit Unit (1 : Int) (buffer_body cap))
        (λobserved.
          match observed {
            Ok (ResourceBracketOk _) ↦ host_pure AFull ExitCode ExitCode.Success;
            Ok _ ↦ host_pure AFull ExitCode (ExitCode.Failure 71);
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure 72)
          })
  }
"#;

/// Durable invariant. MEASURED: stdout alone wakes the first wait; its
/// byte goes to the child after Writable, and stderr then delivers its own
/// byte. Stdout reports PeerClosed/EOF, then closes and retires exactly once.
/// CLAIMED: checked pipe kinds reach host readiness and reify the results.
/// GAP: a single child and one-byte writes here; the host fills a real pipe.
#[test]
fn checked_child_pipes_report_data_writable_hangup_and_release() {
    let rooted = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
    std::fs::create_dir_all(&rooted).unwrap();
    let source = tempfile::tempdir_in(rooted).unwrap();
    let path = source.path().join("pipe_child.ken");
    std::fs::write(&path, PIPE_CHILD).unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(cwd.path())
        .env_remove("RUST_MIN_STACK")
        .arg("run")
        .arg(path)
        .output()
        .unwrap();
    assert_success("child pipe readiness", &output);
}

/// Durable invariant: the checked modes dispatch distinctly, and re-arm
/// restores a one-shot event on the same still-writable stream socket.
/// GAP: the host rows separately observe readability after new bytes.
#[test]
fn checked_edge_and_one_shot_dispatch_and_rearm() {
    let root = tempfile::tempdir().unwrap();
    let observed = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root.path())
        .arg("run")
        .arg(fixture(MODES))
        .arg("--")
        .arg(root.path().join("mode.sock"))
        .output()
        .unwrap();
    assert_success(MODES, &observed);
}

fn native_build(name: &str, out: &Path, profile: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .args(["native-build"])
        .arg(fixture(name))
        .arg(out)
        .arg(profile)
        .output()
        .unwrap()
}

fn assert_native_parity(name: &str, cwd: &Path) {
    assert_native_parity_with_args(name, cwd, &[], || {});
}

fn assert_native_parity_with_args(
    name: &str,
    cwd: &Path,
    args: &[&std::ffi::OsStr],
    reset_between_lanes: impl FnOnce(),
) {
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.current_dir(cwd).arg("run").arg(fixture(name));
    if !args.is_empty() {
        interpreter.arg("--").args(args);
    }
    assert_success(name, &interpreter.output().unwrap());
    reset_between_lanes();
    let profile = cwd.join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let out = tempfile::tempdir_in(cwd).unwrap();
    let native = native_build(name, out.path(), &profile);
    assert_eq!(native.status.code(), Some(0), "{name}: {}", String::from_utf8_lossy(&native.stderr));
    let executable = PathBuf::from(String::from_utf8(native.stdout).unwrap().trim());
    assert!(executable.starts_with(out.path()) && executable.is_file());
    assert_success(
        name,
        &Command::new(executable).current_dir(cwd).args(args).output().unwrap(),
    );
}

/// Durable invariant. MEASURED: on both lanes a writable stream reports
/// once and then expires for EdgeTriggered and again for OneShot.
/// CLAIMED: registration preserves each mode, rather than reporting as
/// LevelTriggered. GAP: this row does not exercise rearm or a later edge.
#[test]
fn edge_and_one_shot_report_once_on_both_lanes() {
    let root = tempfile::tempdir().unwrap();
    let socket = root.path().join("mode.sock");
    assert!(socket.is_absolute());
    assert_native_parity_with_args(MODES_FIRST_EVENTS, root.path(), &[socket.as_os_str()], || {
        // Closing the listener does not unlink its path. Give both lanes
        // the same absolute argument and a fresh bind at that path.
        std::fs::remove_file(&socket).unwrap();
    });
}

/// Durable parity witnesses for carried deadlines and response ownership.
/// MEASURED: the four checked fixtures return success with empty streams on
/// both lanes. CLAIMED: constant and runtime deadlines and infallible clock
/// answers work inside the bracket paths exercised here. GAP: v2 is a
/// single-family control; these rows do not prove a multi-family relay is taken.
#[test]
fn bracket_deadlines_and_clock_response_owners_match_both_lanes() {
    for name in [
        "px12_readiness_wall_v1_noclock.ken",
        "px12_readiness_wall_v4_dyn_deadline.ken",
        "px12_readiness_wall_b4_buffer_clock_then_fs.ken",
        "px12_readiness_wall_v2_fsonly_relay.ken",
    ] {
        let root = tempfile::tempdir().unwrap();
        assert_native_parity(name, root.path());
    }
}

/// Durable error-precedence invariant. MEASURED: the escaped, settled set
/// returns Closed even with an out-of-domain deadline, on both lanes.
/// CLAIMED: set admission takes precedence over the deadline check.
/// GAP: the exit status checks the error, not the absence of an epoll wait.
#[test]
fn settled_set_refuses_before_checking_the_deadline_domain() {
    let root = tempfile::tempdir().unwrap();
    assert_native_parity("px12_readiness_closed_deadline.ken", root.path());
}

/// Transition sentinel until native rearm parity: the mode values themselves
/// are admitted; the fixture refuses at ReadinessRearm and emits no artifact.
#[test]
fn readiness_modes_program_refuses_native_by_typed_cause() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let output = native_build(MODES, out.path(), &profile);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{MODES}: {output:?}");
    let refusal = stderr.lines().find(|line| line.starts_with("error[N0001]"))
        .unwrap_or_else(|| panic!("{MODES}: {stderr}"));
    assert!(refusal.ends_with("::FSOp.2309 is a represented unavailable lane"), "{MODES}: {refusal}");
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

/// A stream-only control for the remaining rearm, counter, timer and signal
/// represented-unavailable witnesses.
#[test]
fn stream_only_native_control_builds_and_exchanges_bytes() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let build = tempfile::tempdir_in(root.path()).unwrap();
    let native = native_build("px11_stream_exchange.ken", build.path(), &profile);
    assert_eq!(native.status.code(), Some(0), "{native:?}");
    let artifact = PathBuf::from(String::from_utf8(native.stdout).unwrap().trim());
    assert!(artifact.starts_with(build.path()) && artifact.is_file());
    std::fs::write(root.path().join("px11-payload.bin"), b"PX11ok!").unwrap();
    assert_success(
        "stream-only native control",
        &Command::new(artifact)
            .current_dir(root.path())
            .args(["4", "unused"])
            .output()
            .unwrap(),
    );
}

const COUNTER: &str = "px12_event_counter.ken";
const COUNTER_ONLY: &str = "px12_event_counter_only.ken";
const TIMER: &str = "px12_monotonic_timer.ken";
const TIMER_ONLY: &str = "px12_monotonic_timer_only.ken";
const SIGNAL_ONLY: &str = "px12_signal_claim_only.ken";
#[cfg(target_os = "linux")]
#[path = "px12_readiness_wait/signal_acceptance.rs"]
mod signal_acceptance;

/// Durable invariant. MEASURED: checked code observes Level expiry, arrival,
/// exact small take, empty take, expiry and the overflow outcome shapes.
/// CLAIMED: the interpreter carries the checked readiness and Nonblocking
/// identities. GAP: the host test, not Ken arithmetic, checks the large value.
#[test]
fn checked_event_counter_level_and_overflow_outcomes() {
    let root = tempfile::tempdir().unwrap();
    for name in [COUNTER, "px12_event_counter_overflow.ken"] {
        assert_success(name, &run(name, root.path()));
    }
}

/// Transition sentinel until native counter parity. MEASURED: the mixed
/// program refuses at a readiness-family code. The counter-only program runs
/// under the interpreter and refuses natively at a counter code. Neither
/// refusal emits an artifact. CLAIMED: the counter lane is unavailable in
/// native execution. THE GAP: the planner reports one unavailable operation
/// per build; the ABI test independently checks all three counter codes. The
/// stream-only native control is the test
/// `stream_only_native_control_builds_and_exchanges_bytes`.
#[test]
fn event_counter_program_refuses_native_by_typed_cause() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    assert_success(COUNTER_ONLY, &run(COUNTER_ONLY, root.path()));
    for (name, codes) in [(COUNTER, 2309..=2312), (COUNTER_ONLY, 2310..=2312)] {
        let out = tempfile::tempdir_in(root.path()).unwrap();
        let output = native_build(name, out.path(), &profile);
        assert_eq!(output.status.code(), Some(1), "{name}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        let refusal = stderr.lines().find(|line| line.starts_with("error["))
            .unwrap_or_else(|| panic!("{name}: {stderr}"));
        assert!(refusal.starts_with("error[N0001]"), "{name}: {refusal}");
        let reason = refusal.split_once("unsupported runtime-IR lowering: Effect: effect ")
            .unwrap_or_else(|| panic!("{name}: {refusal}")).1;
        assert!(codes.into_iter().any(|code| reason.ends_with(&format!("::FSOp.{code} is a represented unavailable lane"))), "{name}: {refusal}");
        assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
    }
}

/// Durable invariant. Measured: the checked program visits the timer's
/// empty, armed, drained, disarmed, periodic and invalid-operand cases on
/// one Level set. Gap: the positive waits bound the harness, not latency.
#[test]
fn checked_monotonic_timer_expiry_counts_and_invalid_operands() {
    let root = tempfile::tempdir().unwrap();
    assert_success(TIMER, &run(TIMER, root.path()));
}

/// Transition sentinel until native timer parity. Measured: a program using
/// only timer operations and native-supported companions succeeds interpreted
/// and refuses native lowering without an artifact. Gap: the native planner
/// reports just one timer operation; the ABI and inventory gates pin all four.
#[test]
fn monotonic_timer_program_refuses_native_by_typed_cause() {
    let root = tempfile::tempdir().unwrap();
    assert_success(TIMER_ONLY, &run(TIMER_ONLY, root.path()));
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let output = native_build(TIMER_ONLY, out.path(), &profile);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let refusal = stderr
        .lines()
        .find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(refusal.starts_with("error[N0001]"), "{refusal}");
    let (_, reason) = refusal
        .split_once("unsupported runtime-IR lowering: Effect: effect ")
        .unwrap_or_else(|| panic!("{refusal}"));
    assert!(
        (2313..=2316).any(|code| reason
            .ends_with(&format!("::FSOp.{code} is a represented unavailable lane"))),
        "{refusal}"
    );
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}

/// Transition sentinel, retired by native signal parity. MEASURED: the
/// checked signal-only program runs interpreted and refuses native before
/// emitting artifacts. CLAIMED: refusal is signal-specific, not planner
/// order among unrelated lanes. GAP: the planner reports one signal operation;
/// the ABI and inventory gates pin both.
#[test]
fn signal_claim_program_refuses_native_by_typed_cause() {
    let root = tempfile::tempdir().unwrap();
    assert_success(SIGNAL_ONLY, &run(SIGNAL_ONLY, root.path()));
    let profile = root.path().join("profile.json");
    std::fs::write(&profile, PROFILE).unwrap();
    let out = tempfile::tempdir_in(root.path()).unwrap();
    let output = native_build(SIGNAL_ONLY, out.path(), &profile);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let refusal = stderr.lines().find(|line| line.starts_with("error["))
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(refusal.starts_with("error[N0001]"), "{refusal}");
    let (_, reason) = refusal.split_once("unsupported runtime-IR lowering: Effect: effect ")
        .unwrap_or_else(|| panic!("{refusal}"));
    assert!((2317..=2318).any(|code| reason
        .ends_with(&format!("::FSOp.{code} is a represented unavailable lane"))), "{refusal}");
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);
}
