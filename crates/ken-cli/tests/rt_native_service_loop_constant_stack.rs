//! RT-NATIVE-SERVICE-LOOP-THROUGH-A-STEP-CONSTANT-STACK: a loop that a program
//! enters after a few setup steps runs natively in constant stack and a bounded
//! number of invocation nodes, and gives the interpreter's result.
//!
//! Every program registers two event counters in a readiness set, one after the
//! other, and then serves its arguments, one per turn. The first registration
//! returns the second one as a step for its owner to perform, so each frame of
//! the loop has a record for a returned step. A call with such a frame was never
//! made a turn of a loop: each turn left its frames on the stack, and its nodes
//! were not released either.
//!
//! **MEASURED:** exit status, stdout and stderr of both lanes, at a number of
//! turns that ended the native program before, by its stack and, with more
//! stack, by its nodes; and the calls between the loop's units that the build
//! kept. **CLAIMED:** a service loop behind setup steps leaves neither frames
//! nor nodes behind. **GAP:** no turn returns a step out of its loop here; the
//! unit rows of `tail_call_cycle` and `self_tail_call` do that. Three loops and
//! one bracket; the peak stack is not measured, only that the default suffices.
//!
//! **Promise class:** durable invariants. Each exit status and output is a
//! normative compatibility vector, computed from the program.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::{CycleCallObservation, SelfTailCallObservation, TailCallCycleObservation};

/// Linux's default soft limit, stated so that no row depends on the shell it
/// starts from.
const DEFAULT_STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

/// A native build runs on a thread with this stack, whatever stack libtest or
/// `RUST_MIN_STACK` gives. Measured with `ken native-build` on the four
/// programs of this file, by lowering its worker's stack until one no longer
/// built: all of them build with 2,240 KiB in a build without optimization, and
/// with 672 KiB at level 2, as in CI. The larger number is the peak; 5,952 KiB
/// of headroom make 8 MiB. The size is a provision, not a claim about depth.
const BUILD_STACK_MEASURED_PEAK_BYTES: usize = 2_240 * 1024;
const BUILD_STACK_HEADROOM_BYTES: usize = 5_952 * 1024;
const BUILD_STACK_BYTES: usize = BUILD_STACK_MEASURED_PEAK_BYTES + BUILD_STACK_HEADROOM_BYTES;

/// The helpers of every program.
const PRELUDE: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.IO (spanBytes)

import Capability.System.Readiness
  (with_readiness_set, readiness_register, ReadableInterest, LevelTriggered, with_event_counter)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError,
    withBuffer)

const Set : Type = Resource ResourceKind.ReadinessSet

const Counter : Type = Resource ResourceKind.EventCounter

const Body : Type = ResourceBodyResult UInt8 Unit

fn failed (r : Type) (code : UInt8) : HostIO AFull (ResourceBodyResult UInt8 r) =
  host_pure AFull (ResourceBodyResult UInt8 r) (ResourceBodyErr UInt8 r code)

fn succeeded (r : Type) (value : r) : HostIO AFull (ResourceBodyResult UInt8 r) =
  host_pure AFull (ResourceBodyResult UInt8 r) (ResourceBodyOk UInt8 r value)

proc checked
      (t : Type)
      (r : Type)
      (action : HostIO AFull (Result ResourceError t))
      (code : UInt8)
      (next : t → HostIO AFull (ResourceBodyResult UInt8 r))
    : HostIO AFull (ResourceBodyResult UInt8 r)
    visits [FS, Console] =
  host_bind
    AFull
    (Result ResourceError t)
    (ResourceBodyResult UInt8 r)
    action
    (λoutcome. match outcome { Ok value ↦ next value; Err _ ↦ failed r code })

proc settled
      (t : Type)
      (r : Type)
      (action : HostIO AFull (Result ResourceError (ResourceBracketResult UInt8 t)))
      (code : UInt8)
      (next : t → HostIO AFull (ResourceBodyResult UInt8 r))
    : HostIO AFull (ResourceBodyResult UInt8 r)
    visits [FS, Console] =
  checked
    (ResourceBracketResult UInt8 t)
    r
    action
    code
    (λoutcome.
      match outcome {
        ResourceBracketOk value ↦ next value;
        ResourceBracketBodyError err ↦ failed r err;
        ResourceBracketReleaseError _ ↦ failed r code;
        ResourceBracketBodyAndReleaseError _ _ ↦ failed r code
      })

proc say
      (r : Type) (text : Bytes) (next : HostIO AFull (ResourceBodyResult UInt8 r))
    : HostIO AFull (ResourceBodyResult UInt8 r)
    visits [FS, Console] =
  host_bind
    AFull
    (Result IOError Unit)
    (ResourceBodyResult UInt8 r)
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text))
    (λ_. next)

proc register
      (set : Set) (counter : Counter) (tag : UInt16) (next : Unit → HostIO AFull Body)
    : HostIO AFull Body
    visits [FS, Console] =
  checked
    Unit
    Unit
    (readiness_register
      AFull
      set
      ResourceKind.EventCounter
      counter
      ReadableInterest
      LevelTriggered
      tag)
    30
    next
"#;

/// Register both counters, then serve.
const SETUP: &str = r#"
proc members
      (set : Set) (one : Counter) (two : Counter) (buffer : BufferHandle) (texts : List Bytes)
    : HostIO AFull Body
    visits [FS, Console] =
  register
    set
    one
    (1 : UInt16)
    (λ_. register set two (2 : UInt16) (λ_. say Unit (bytes_encode "<") (serve buffer texts)))
"#;

/// The same, but the second registration's failure is answered with another
/// step, so one arm returns a step and the other enters the loop.
const SETUP_WITH_A_STEP_ON_FAILURE: &str = r#"
proc members
      (set : Set) (one : Counter) (two : Counter) (buffer : BufferHandle) (texts : List Bytes)
    : HostIO AFull Body
    visits [FS, Console] =
  register
    set
    one
    (1 : UInt16)
    (λ_.
      host_bind
        AFull
        (Result ResourceError Unit)
        Body
        (readiness_register
          AFull
          set
          ResourceKind.EventCounter
          two
          ReadableInterest
          LevelTriggered
          (2 : UInt16))
        (λoutcome.
          match outcome {
            Ok _ ↦ serve buffer texts;
            Err _ ↦ say Unit (bytes_encode "refused") (failed Unit 31)
          }))
"#;

/// Open the resources, and exit 7 when all was served.
const MAIN: &str = r#"
proc run (texts : List Bytes) : HostIO AFull Body visits [FS, Console] =
  settled
    Unit
    Unit
    (with_event_counter
      AFull
      UInt8
      Unit
      (λone.
        settled
          Unit
          Unit
          (with_event_counter
            AFull
            UInt8
            Unit
            (λtwo.
              settled
                Unit
                Unit
                (with_readiness_set
                  AFull
                  UInt8
                  Unit
                  (λset.
                    settled
                      Unit
                      Unit
                      (withBuffer
                        AFull
                        UInt8
                        Unit
                        (16 : Int)
                        (λbuffer. members set one two buffer texts))
                      40
                      (succeeded Unit)))
                41
                (succeeded Unit)))
          42
          (succeeded Unit)))
    43
    (succeeded Unit)

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match input {
    MkProcessInput arguments _ _ ↦
      host_bind
        AFull
        Body
        ExitCode
        (run arguments)
        (λoutcome.
          match outcome {
            ResourceBodyOk _ ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
            ResourceBodyErr code ↦ host_pure AFull ExitCode (ExitCode.Failure code)
          })
  }
"#;

/// The loop is one procedure that calls itself.
const ONE_PROCEDURE: &str = r#"
proc serve (buffer : BufferHandle) (texts : List Bytes) : HostIO AFull Body visits [FS, Console] =
  match texts {
    Nil ↦ succeeded Unit MkUnit;
    Cons text rest ↦
      checked
        BufferSpan
        Unit
        (thaw AFull buffer (0 : Int) text)
        20
        (λspan.
          checked
            Bytes
            Unit
            (spanBytes AFull buffer span)
            21
            (λbytes. say Unit bytes (serve buffer rest)))
  }
"#;

/// The loop of an event-driven server. A turn passes through `turns`, `events`,
/// `receive` and `replies`, and hands the next turn on as an argument. It writes
/// its text and the one before it.
const EVENTS: &str = r#"
proc replies
      (buffer : BufferHandle) (texts : List Bytes) (next : HostIO AFull Body)
    : HostIO AFull Body
    visits [FS, Console] =
  match texts {
    Nil ↦ next;
    Cons text rest ↦
      checked
        BufferSpan
        Unit
        (thaw AFull buffer (0 : Int) text)
        20
        (λspan.
          checked
            Bytes
            Unit
            (spanBytes AFull buffer span)
            21
            (λbytes. say Unit bytes (replies buffer rest next)))
  }

proc receive
      (buffer : BufferHandle) (text : Bytes) (before : Bytes) (next : Bytes → HostIO AFull Body)
    : HostIO AFull Body
    visits [FS, Console] =
  checked
    BufferSpan
    Unit
    (thaw AFull buffer (0 : Int) text)
    22
    (λspan.
      checked
        Bytes
        Unit
        (spanBytes AFull buffer span)
        23
        (λbytes. replies buffer (Cons Bytes bytes (Cons Bytes before (Nil Bytes))) (next bytes)))

proc events
      (buffer : BufferHandle)
      (list : List Bytes)
      (before : Bytes)
      (next_wait : Bytes → HostIO AFull Body)
    : HostIO AFull Body
    visits [FS, Console] =
  match list {
    Nil ↦ next_wait before;
    Cons text rest ↦ receive buffer text before (λlatest. events buffer rest latest next_wait)
  }

proc turns
      (buffer : BufferHandle) (texts : List Bytes) (before : Bytes)
    : HostIO AFull Body
    visits [FS, Console] =
  match texts {
    Nil ↦ succeeded Unit MkUnit;
    Cons text rest ↦ events buffer (Cons Bytes text (Nil Bytes)) before (turns buffer rest)
  }

proc serve (buffer : BufferHandle) (texts : List Bytes) : HostIO AFull Body visits [FS, Console] =
  turns buffer texts (bytes_encode "-")
"#;

/// Each turn opens a buffer, runs a loop of its own over it inside the bracket,
/// and hands the buffer's name out. After the bracket the buffer must be gone.
const A_LOOP_INSIDE_A_BRACKET: &str = r#"
proc inside
      (held : BufferHandle) (answer : BufferHandle) (texts : List Bytes)
    : HostIO AFull (ResourceBodyResult UInt8 BufferHandle)
    visits [FS, Console] =
  match texts {
    Nil ↦ succeeded BufferHandle answer;
    Cons text rest ↦
      checked
        BufferSpan
        BufferHandle
        (thaw AFull held (0 : Int) text)
        20
        (λspan.
          checked
            Bytes
            BufferHandle
            (spanBytes AFull held span)
            21
            (λbytes. say BufferHandle bytes (inside held answer rest)))
  }

proc serve (buffer : BufferHandle) (texts : List Bytes) : HostIO AFull Body visits [FS, Console] =
  match texts {
    Nil ↦ succeeded Unit MkUnit;
    Cons text rest ↦
      settled
        BufferHandle
        Unit
        (withBuffer
          AFull
          UInt8
          BufferHandle
          (8 : Int)
          (λheld. inside held held (Cons Bytes text (Cons Bytes (bytes_encode ".") (Nil Bytes)))))
        24
        (λreleased.
          host_bind
            AFull
            (Result ResourceError BufferSpan)
            Body
            (thaw AFull released (0 : Int) text)
            (λlate.
              match late {
                Ok _ ↦ failed Unit 25;
                Err _ ↦ serve buffer rest
              }))
  }
"#;

/// What the build made of the calls between units.
struct Calls {
    itself: Vec<SelfTailCallObservation>,
    cycles: Vec<TailCallCycleObservation>,
    kept_in_a_loop: Vec<CycleCallObservation>,
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
    calls: Calls,
}

/// Build the program in process, as `ken native-build` does, to observe it.
fn build(parts: [&str; 2]) -> Built {
    let [serve, setup] = parts;
    let program = [PRELUDE, serve, setup, MAIN].concat();
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, &program).unwrap();
    let artifact = directory.path().join("artifact");
    std::fs::create_dir(&artifact).unwrap();
    let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
    for region in [&mut profile.invocation, &mut profile.persistent] {
        region.nodes = 65_536;
        region.words = 262_144;
        region.data_bytes = 1_048_576;
        region.native_int_limbs = 65_536;
    }
    let calls = std::thread::Builder::new()
        .stack_size(BUILD_STACK_BYTES)
        .spawn(move || {
            let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
            let build = || {
                ken_cli::build_native_program_with_roots(
                    &program,
                    ken_cli::SourceFormat::Ken,
                    &[catalog],
                    "native-program",
                    &artifact,
                    profile,
                )
            };
            let (((built, kept_in_a_loop), cycles), itself) =
                ken_runtime::with_self_tail_call_observations(|| {
                    ken_runtime::with_tail_call_cycle_observations(|| {
                        ken_runtime::with_kept_loop_call_observations(build)
                    })
                });
            built.unwrap_or_else(|error| panic!("native build: {error}"));
            Calls {
                itself,
                cycles,
                kept_in_a_loop,
            }
        })
        .unwrap()
        .join()
        .unwrap();
    Built {
        directory,
        source,
        calls,
    }
}

fn is(declaration: Option<&String>, name: &str) -> bool {
    declaration.is_some_and(|symbol| *symbol == format!("decl:native-program::{name}"))
}

/// Exit status, stdout and stderr.
type Answer = (Option<i32>, String, String);

fn answer(command: &mut Command) -> Answer {
    let output = command.env_remove("RUST_MIN_STACK").output().unwrap();
    let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
    (
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    )
}

impl Built {
    fn native(&self, arguments: &[&str]) -> Answer {
        let mut command = Command::new(self.directory.path().join("artifact/ken-starter"));
        command.args(arguments);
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
                limit.rlim_cur = DEFAULT_STACK_BYTES;
                if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        answer(&mut command)
    }

    fn interpreted(&self, arguments: &[&str]) -> Answer {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&self.source).arg("--");
        answer(command.args(arguments))
    }

    /// Both lanes serve `turns` arguments, exit 7 and write `stdout`.
    #[track_caller]
    fn assert_serves(&self, turns: usize, stdout: impl Fn(&[&str]) -> String) {
        let arguments: Vec<&str> = ["a", "b", "c"].into_iter().cycle().take(turns).collect();
        let expected = (Some(7), stdout(&arguments), String::new());
        assert!(self.interpreted(&arguments) == expected, "the interpreter");
        let native = self.native(&arguments);
        let wrote = native.1.len();
        assert_eq!(
            (native.0, &native.2),
            (Some(7), &String::new()),
            "the native program ended after it wrote {wrote} bytes of {}",
            expected.1.len()
        );
        assert!(native == expected, "the native program's output");
    }

    /// `name` called itself as emitted, and no longer does.
    #[track_caller]
    fn assert_calls_itself_no_more(&self, name: &str) {
        let itself = self.calls.itself.iter();
        let units: Vec<_> = itself
            .filter(|unit| is(unit.declaration.as_ref(), name))
            .collect();
        assert!(!units.is_empty(), "{name} calls itself as emitted");
        for unit in units {
            assert_eq!(unit.kept, Vec::<String>::new(), "{unit:?}");
        }
    }
}

/// AC-1 and AC-3. Without the record in the loop the program dies of SIGSEGV
/// after 174 turns, and with 4 GiB of stack it exits 1 after 2,338, out of nodes.
#[test]
fn an_event_loop_after_setup_steps_runs_in_constant_stack_and_nodes() {
    let built = build([EVENTS, SETUP]);
    let holds = |cycle: &&TailCallCycleObservation, name: &str| {
        let mut members = cycle.members.iter();
        members.any(|(_, declaration)| is(declaration.as_ref(), name))
    };
    let cycles = built.calls.cycles.iter();
    let cycles: Vec<_> = cycles.filter(|cycle| holds(cycle, "turns")).collect();
    let [cycle] = cycles[..] else {
        panic!("one loop has `turns`: {:?}", built.calls.cycles)
    };
    for name in ["events", "replies"] {
        assert!(holds(&cycle, name), "`{name}` is on the loop: {cycle:?}");
    }
    let member = |unit: u32| cycle.members.iter().any(|(number, _)| *number == unit);
    let kept = built.calls.kept_in_a_loop.iter();
    let kept: Vec<_> = kept
        .filter(|call| member(call.caller) || member(call.callee))
        .collect();
    assert!(kept.is_empty(), "calls of the loop that stay: {kept:?}");
    built.assert_serves(3_000, |arguments| {
        let before = std::iter::once(&"-").chain(arguments);
        let turns = arguments.iter().zip(before);
        turns.fold("<".to_string(), |text, (now, before)| text + now + before)
    });
}

/// AC-1 and AC-3, for a loop of one procedure, as the client of `datagram_probe`
/// has. Without the record it dies of SIGSEGV after 952 turns, and with 4 GiB of
/// stack it exits 1 after 5,036, out of nodes.
#[test]
fn a_procedure_that_calls_itself_after_setup_steps_runs_in_constant_stack_and_nodes() {
    let built = build([ONE_PROCEDURE, SETUP]);
    built.assert_calls_itself_no_more("serve");
    built.assert_serves(6_000, |arguments| format!("<{}", arguments.concat()));
}

/// The loop is entered from an answer whose other arm returns a step, so its
/// frames would have a record even if the planner gave none to a path without
/// one. The limits are those of the row above.
#[test]
fn a_loop_beside_an_arm_that_returns_a_step_runs_in_constant_stack_and_nodes() {
    let built = build([ONE_PROCEDURE, SETUP_WITH_A_STEP_ON_FAILURE]);
    built.assert_calls_itself_no_more("serve");
    built.assert_serves(6_000, |arguments| arguments.concat());
}

/// AC-4. The call of the inner loop has the buffer's release after it. A release
/// before that loop is done would end the program with 20, and none at all with
/// 25. Without the record the program dies of SIGSEGV after 552 turns, and with
/// 4 GiB of stack it exits 1 after 1,309, out of nodes.
#[test]
fn a_loop_inside_a_bracket_ends_before_the_resource_is_released() {
    let built = build([A_LOOP_INSIDE_A_BRACKET, SETUP]);
    built.assert_serves(2_000, |arguments| {
        let turns = arguments.iter().map(|text| format!("{text}."));
        "<".to_string() + &turns.collect::<String>()
    });
}
