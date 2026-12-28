//! RT-NATIVE-TAIL-CALL-CYCLE-CONSTANT-STACK: a loop whose tail calls pass
//! through several units runs natively in constant stack, and gives the
//! interpreter's result.
//!
//! Every program loops through `serve_loop`, `run_actions` and the closure
//! `run_actions` calls when it is done, once per program argument.
//!
//! **MEASURED:** exit status, stdout and end of both lanes; and the cycles the
//! build made into loops, with every call it kept between their members.
//! **CLAIMED:** a tail call to another unit of the cycle leaves no native frame
//! behind, whether or not the loop runs a bracket, and passes on its arguments,
//! its result and a fault. **GAP:** four programs. `rt_native_loop_node_release`
//! pins the other thing a long loop needs: that its iterations' nodes are
//! released.
//!
//! **Promise class:** durable invariants. Each exit status and output is a
//! normative compatibility vector, computed from the program.

#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::boundary_resource_profile::{
    BoundaryRegionLimitsV1, BoundaryResourceProfileV3, InvocationCallLimitsV3,
    RuntimeResourceLimitsV2,
};
use ken_runtime::TailCallCycleObservation;

/// The starter profile: 65,536 invocation nodes.
fn profile() -> BoundaryResourceProfileV3 {
    let region = BoundaryRegionLimitsV1 {
        nodes: 65_536,
        words: 262_144,
        data_bytes: 1_048_576,
        native_int_limbs: 65_536,
    };
    BoundaryResourceProfileV3 {
        runtime: RuntimeResourceLimitsV2 { invocation_epochs: u64::MAX },
        call_events: InvocationCallLimitsV3 {
            event_generations: u64::MAX,
            live_pending_slots: 256,
        },
        invocation: region,
        persistent: region,
    }
}

/// Linux's default soft limit, stated so that no row depends on the shell it
/// starts from (`agent/playbooks/tools/stated-stacks.md`).
const DEFAULT_STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

const CYCLE: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

proc run_actions
      (actions : List Unit) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind AFull Unit ExitCode (host_pure AFull Unit MkUnit) (λ_. run_actions rest next)
  }

proc serve_loop (requests : List Bytes) : HostIO AFull ExitCode visits [FS] =
  match requests {
    Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
    Cons _ rest ↦ run_actions (Cons Unit MkUnit (Nil Unit)) (λ_. serve_loop rest)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ serve_loop arguments }
"#;

/// `CYCLE` with a buffer bracket in every turn.
const CYCLE_WITH_BUFFER: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Process.Exit (host_bind, host_pure)

import Capability.System.Buffer (BufferHandle, thaw)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    withBuffer)

proc run_actions
      (actions : List Unit) (next : Unit → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS] =
  match actions {
    Nil ↦ next MkUnit;
    Cons _ rest ↦
      host_bind
        AFull
        (Result ResourceError (ResourceBracketResult Unit Unit))
        ExitCode
        (withBuffer
          AFull
          Unit
          Unit
          (16 : Int)
          (λbuffer.
            host_bind
              AFull
              (Result ResourceError BufferSpan)
              (ResourceBodyResult Unit Unit)
              (thaw AFull buffer (2 : Int) (bytes_encode "hello"))
              (λanswer.
                match answer {
                  Ok _ ↦ host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit);
                  Err _ ↦
                    host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyErr Unit Unit MkUnit)
                })))
        (λ_. run_actions rest next)
  }

proc serve_loop (requests : List Bytes) : HostIO AFull ExitCode visits [FS] =
  match requests {
    Nil ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
    Cons _ rest ↦ run_actions (Cons Unit MkUnit (Nil Unit)) (λ_. serve_loop rest)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input { MkProcessInput arguments _ _ ↦ serve_loop arguments }
"#;

/// `CYCLE_WITH_BUFFER` with a write in the bracket instead of `thaw`. `thaw`
/// checks its operands first, so it is a choice between a step and an answer,
/// which is performed where it stands, and the loop is then one unit that calls
/// itself. The write has nothing to choose, so the loop stays a cycle through
/// several units.
fn cycle_with_a_write_in_a_buffer() -> String {
    let mut source = CYCLE_WITH_BUFFER.to_owned();
    for (old, new) in [
        ("import Capability.Process.Exit (host_bind, host_pure)", "import Capability.Console.Text (write)\n\nimport Capability.Process.Exit (host_bind, host_console, host_pure)"),
        ("\n\nimport Capability.System.Buffer (BufferHandle, thaw)", ""),
        ("(Result ResourceError BufferSpan)", "(Result IOError Unit)"),
        ("(thaw AFull buffer (2 : Int) (bytes_encode \"hello\"))", "(host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (bytes_encode \"h\")))"),
        ("λbuffer.", "λ_."),
    ] {
        assert_eq!(source.matches(old).count(), 1, "{old}");
        source = source.replacen(old, new, 1);
    }
    source.replace("visits [FS] =", "visits [FS, Console] =")
}

/// Each turn prints its argument and the one before it, and adds 1000 divided
/// by the length of each. The members of the cycle have different inputs.
const CYCLE_WITH_OUTPUT: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

proc run_actions
      (actions : List Bytes) (total : Int) (next : Int → HostIO AFull ExitCode)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match actions {
    Nil ↦ next total;
    Cons action rest ↦
      host_bind
        AFull
        (Result IOError Unit)
        ExitCode
        (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout action))
        (λ_. run_actions rest (add_int total (div_int (1000 : Int) (bytes_length action))) next)
  }

proc serve_loop (requests : List Bytes) (before : Bytes) (total : Int)
    : HostIO AFull ExitCode visits [FS, Console] =
  match requests {
    Nil ↦
      match (eq_int total (2500 : Int)) {
        True ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8));
        False ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8))
      };
    Cons request rest ↦
      run_actions
        (Cons Bytes request (Cons Bytes before (Nil Bytes)))
        total
        (λsum. serve_loop rest request sum)
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match input {
    MkProcessInput arguments _ _ ↦ serve_loop arguments (bytes_encode "start") (0 : Int)
  }
"#;

#[derive(Debug, PartialEq, Eq)]
enum End {
    /// Completed with this status and an empty stderr.
    Exit(i32),
    /// The interpreter names a zero divisor, or the starter reports a trap.
    Fault,
    Other(String),
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
    cycles: Vec<TailCallCycleObservation>,
}

/// Build `program` in process, as `ken native-build` does, to observe it.
fn build(program: &str) -> Built {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, program).unwrap();
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let roots = [package.join("../../catalog/packages")];
    let artifact = directory.path().join("artifact");
    std::fs::create_dir(&artifact).unwrap();
    let cycles = std::thread::scope(|scope| {
        // The CLI runs native-build on its 256 MiB elaboration worker; this
        // calls the library directly, so it supplies the same stack.
        std::thread::Builder::new()
            .stack_size(256 * 1024 * 1024)
            .spawn_scoped(scope, || {
                let (built, cycles) = ken_runtime::with_tail_call_cycle_observations(|| {
                    ken_cli::build_native_program_with_roots(
                        program,
                        ken_cli::SourceFormat::Ken,
                        &roots,
                        "native-program",
                        &artifact,
                        profile(),
                    )
                });
                built.unwrap_or_else(|error| panic!("native build: {error}"));
                cycles
            })
            .unwrap()
            .join()
            .unwrap()
    });
    Built { directory, source, cycles }
}

impl Built {
    fn native(&self, stack: libc::rlim_t, arguments: &[&str]) -> (String, End) {
        let mut command = Command::new(self.directory.path().join("artifact/ken-starter"));
        command.args(arguments).env_remove("RUST_MIN_STACK");
        // SAFETY: the forked process alone gets the stated stack, through two
        // async-signal-safe calls.
        unsafe {
            command.pre_exec(move || {
                let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                limit.rlim_cur = stack;
                if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        observe(&mut command, 1, |stderr| stderr.starts_with("ken native trap: "))
    }

    fn interpreted(&self, arguments: &[&str]) -> (String, End) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ken"));
        command.arg("run").arg(&self.source).arg("--").args(arguments);
        observe(&mut command, 101, |stderr| stderr.contains("_int has zero divisor"))
    }

    #[track_caller]
    fn assert_lanes(&self, stack: libc::rlim_t, arguments: &[&str], stdout: &str, end: End) {
        let expected = (stdout.to_string(), end);
        assert_eq!(self.interpreted(arguments), expected, "interpreter");
        assert_eq!(self.native(stack, arguments), expected, "native");
    }

    /// One loop holds both declarations, and no call between its members is
    /// still a call.
    #[track_caller]
    fn assert_one_loop_without_kept_calls(&self) {
        let holds = |cycle: &&TailCallCycleObservation, name: &str| {
            let symbol = format!("decl:native-program::{name}");
            let mut members = cycle.members.iter();
            members.any(|(_, declaration)| declaration.as_deref() == Some(&symbol))
        };
        let cycles = self.cycles.iter().filter(|cycle| holds(cycle, "serve_loop"));
        let [cycle] = cycles.collect::<Vec<_>>()[..] else {
            panic!("serve_loop is on one cycle: {:?}", self.cycles)
        };
        assert!(cycle.members.len() >= 2, "a cycle through several units: {cycle:?}");
        assert!(!cycle.calls.is_empty(), "the members call each other: {cycle:?}");
        for call in &cycle.calls {
            assert_eq!(call.kept, None, "a call between members was kept: {cycle:?}");
        }
    }
}

fn observe(command: &mut Command, fault: i32, is_fault: impl Fn(&str) -> bool) -> (String, End) {
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let end = match output.status.code() {
        Some(code) if code == fault && is_fault(&stderr) => End::Fault,
        Some(code) if stderr.is_empty() => End::Exit(code),
        _ => End::Other(format!("{}: {stderr}", output.status)),
    };
    (stdout, end)
}

/// AC-1. A call per turn dies of SIGSEGV after about 8,496 turns here.
#[test]
fn a_cycle_of_tail_calls_runs_in_constant_native_stack() {
    let built = build(CYCLE);
    built.assert_one_loop_without_kept_calls();
    built.assert_lanes(DEFAULT_STACK_BYTES, &vec!["x"; 12_000], "", End::Exit(7));
}

/// AC-2. The stack is stated below the default because the interpreter takes
/// about 20 s for 100 turns of this program. The native run alone then takes
/// 5,000 turns: that leaves 104 bytes of the 512 KiB for a turn, and a call per
/// turn took about 6,800.
#[test]
fn a_loop_with_a_bracket_in_it_runs_in_constant_native_stack() {
    const STACK_BYTES: libc::rlim_t = 512 * 1024;
    let built = build(CYCLE_WITH_BUFFER);
    built.assert_lanes(STACK_BYTES, &["x"; 20], "", End::Exit(7));
    let expected = (String::new(), End::Exit(7));
    assert_eq!(built.native(STACK_BYTES, &vec!["x"; 5_000]), expected, "native");
}

/// AC-2, where the loop is a cycle through several units.
#[test]
fn a_cycle_with_a_bracket_in_it_runs_in_constant_native_stack() {
    const STACK_BYTES: libc::rlim_t = 512 * 1024;
    let built = build(&cycle_with_a_write_in_a_buffer());
    built.assert_one_loop_without_kept_calls();
    built.assert_lanes(STACK_BYTES, &["x"; 20], &"h".repeat(20), End::Exit(7));
    let expected = ("h".repeat(5_000), End::Exit(7));
    assert_eq!(built.native(STACK_BYTES, &vec!["x"; 5_000]), expected, "native");
}

/// The total is 2500, so a word that reached the wrong input exits 9 or prints
/// another order. An empty argument divides by zero inside the cycle, after
/// the first turn has printed.
#[test]
fn a_cycle_passes_on_its_arguments_and_a_fault() {
    let built = build(CYCLE_WITH_OUTPUT);
    built.assert_one_loop_without_kept_calls();
    let printed = "abcdstartefghiabcdjklmnefghiojklmn";
    let arguments = ["abcd", "efghi", "jklmn", "o"];
    built.assert_lanes(DEFAULT_STACK_BYTES, &arguments, printed, End::Exit(7));
    built.assert_lanes(DEFAULT_STACK_BYTES, &["abcd", "", "ef"], "abcdstart", End::Fault);
}
