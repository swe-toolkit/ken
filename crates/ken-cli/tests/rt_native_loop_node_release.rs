//! RT-NATIVE-PER-ITERATION-NODE-RELEASE: a native loop releases what its
//! finished iterations made, so how long it runs does not depend on the
//! profile, and it gives the interpreter's result.
//!
//! **MEASURED:** exit status, stdout and stderr of native runs on the starter
//! profile, on Linux's default stack. **CLAIMED:** a loop with bounded live data
//! runs on bounded storage, and a value it still reaches is kept. **GAP:** three
//! programs. Work nested in an open bracket is not an iteration and keeps its
//! nodes. The unit rows of `ken_runtime_support::loop_release` pin what no
//! program here reaches: field names, a cycle, and malformed words.
//!
//! **Promise class:** durable invariants. Each exit status and output is a
//! normative compatibility vector, computed from the program.

#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// Linux's default soft limit, stated so that no row depends on the shell it
/// starts from (`agent/playbooks/tools/stated-stacks.md`).
const STACK_BYTES: libc::rlim_t = 8 * 1024 * 1024;

const TURNS: usize = 20_000;

/// One buffer bracket for every program argument.
const BRACKETS: &str = r#"program capabilities FS AFull, RootExecution Allow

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
          (128 : Int)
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

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      run_actions
        (units arguments)
        (λ_. host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8)))
  }

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }
"#;

/// Every turn keeps one more entry: the argument before it joined to its own,
/// and a wide `Int`. At the end it prints the text of the first entry it made,
/// and reads every `Int`: their sum is a multiple of 1000003 only when there is
/// none.
const COLLECT: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

data Entry = MkEntry Bytes Int

fn entries_sum (kept : List Entry) (total : Int) : Int =
  match kept {
    Nil ↦ total;
    Cons entry older ↦ match entry { MkEntry _ wide ↦ entries_sum older (add_int total wide) }
  }

fn entries_oldest (kept : List Entry) (newest : Bytes) : Bytes =
  match kept {
    Nil ↦ newest;
    Cons entry older ↦ match entry { MkEntry text _ ↦ entries_oldest older text }
  }

proc report (kept : List Entry) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind
    AFull
    (Result IOError Unit)
    ExitCode
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stdout (entries_oldest kept (bytes_encode "none"))))
    (λ_.
      match (eq_int (mod_int (entries_sum kept (0 : Int)) (1000003 : Int)) (0 : Int)) {
        True ↦ host_pure AFull ExitCode (ExitCode.Failure (9 : UInt8));
        False ↦ host_pure AFull ExitCode (ExitCode.Failure (7 : UInt8))
      })

proc collect (requests : List Bytes) (before : Bytes) (kept : List Entry)
    : HostIO AFull ExitCode visits [FS, Console] =
  match requests {
    Nil ↦ report kept;
    Cons request rest ↦
      host_bind
        AFull
        Unit
        ExitCode
        (host_pure AFull Unit MkUnit)
        (λ_.
          collect
            rest
            request
            (Cons
              Entry
              (MkEntry
                (bytes_concat before request)
                (mul_int (18446744073709551616 : Int) (bytes_length request)))
              kept))
  }

proc main
      (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode
    visits [FS, Console] =
  match input {
    MkProcessInput arguments _ _ ↦ collect arguments (bytes_encode "start") (Nil Entry)
  }
"#;

struct Built {
    directory: tempfile::TempDir,
    executable: PathBuf,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

fn build(program: &str) -> Built {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), program).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let output = ken()
        .arg("native-build")
        .args([path("program.ken"), path("artifact"), path("profile.json")])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "native build: {stderr}");
    let executable = path("artifact/ken-starter");
    Built { directory, executable }
}

/// Exit status, stdout and stderr.
type End = (Option<i32>, String, String);

fn end(command: &mut Command) -> End {
    let output = command.output().unwrap();
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (output.status.code(), text(&output.stdout), text(&output.stderr))
}

impl Built {
    fn native(&self, turns: usize) -> End {
        let mut command = Command::new(&self.executable);
        command.args(vec!["x"; turns]).env_remove("RUST_MIN_STACK");
        // SAFETY: the forked process alone gets the stated stack, through two
        // async-signal-safe calls.
        unsafe {
            command.pre_exec(|| {
                let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                if libc::getrlimit(libc::RLIMIT_STACK, &mut limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                limit.rlim_cur = STACK_BYTES;
                if libc::setrlimit(libc::RLIMIT_STACK, &limit) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        end(&mut command)
    }

    fn interpreted(&self, turns: usize) -> End {
        let source = self.directory.path().join("program.ken");
        end(ken().arg("run").arg(source).arg("--").args(vec!["x"; turns]))
    }
}

/// AC-1 and AC-4. The interpreter takes about half an hour for this many
/// brackets, so it runs beside the native build at a count both do at once; the
/// program's result does not depend on the count.
fn assert_brackets_run_on(program: &str) {
    let built = build(program);
    let expected: End = (Some(7), String::new(), String::new());
    assert_eq!(built.interpreted(20), expected, "interpreter");
    assert_eq!(built.native(20), expected, "native, 20 turns");
    assert_eq!(built.native(TURNS), expected, "native, {TURNS} turns");
}

/// AC-1. A turn makes 27 invocation nodes and 12 persistent ones that nothing
/// reaches afterwards, so without a release the first run out after about 2,260
/// turns, and the second after about 5,040.
#[test]
fn a_long_loop_does_not_use_up_its_nodes() {
    assert_brackets_run_on(BRACKETS);
}

/// AC-4. The turns make 2 MB of bytes, and the profile has room for 1 MiB.
#[test]
fn a_long_loop_does_not_use_up_its_data_bytes() {
    let hundred = "0123456789".repeat(10);
    assert_eq!(BRACKETS.matches("\"hello\"").count(), 1);
    assert_brackets_run_on(&BRACKETS.replace("hello", &hundred));
}

/// AC-2. What the accumulator reaches is kept, from the first turn on, with the
/// bytes and limbs it owns. Without a release the nodes run out after about
/// 16,000 turns, so the releases between have to happen, and to keep it all.
#[test]
fn a_long_loop_keeps_what_its_accumulator_reaches() {
    let built = build(COLLECT);
    for (turns, exit, stdout) in [(0, 9, "none"), (3, 7, "startx"), (TURNS, 7, "startx")] {
        let expected = (Some(exit), stdout.to_string(), String::new());
        assert_eq!(built.interpreted(turns), expected, "interpreter, {turns} turns");
        assert_eq!(built.native(turns), expected, "native, {turns} turns");
    }
}

/// An observed run is not refused because its loops release more than a region
/// holds. The record keeps the two counts apart: what is live is within the
/// limit, and what was released is above it.
#[test]
fn an_observed_loop_may_release_more_than_its_region_holds() {
    const TURNS: usize = 200;
    // A stated provision for the build, as `rt_native_invocation_arena_cost` has.
    let worker = std::thread::Builder::new().stack_size(16 * 1024 * 1024).spawn(|| {
        let root = tempfile::tempdir().unwrap();
        let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
        for region in [&mut profile.invocation, &mut profile.persistent] {
            region.nodes *= 64;
            region.words *= 64;
            region.data_bytes *= 64;
            region.native_int_limbs *= 64;
        }
        profile.invocation.nodes = 1024;
        let packages =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let built = ken_cli::build_native_program_with_roots(
            BRACKETS,
            ken_cli::SourceFormat::Ken,
            &[packages],
            "rt_native_loop_observed",
            root.path().join("native"),
            profile,
        )
        .unwrap();
        let options = ken_runtime::NativeEffectRunOptionsV1 {
            arguments: vec!["x".into(); TURNS],
            environment: Vec::new(),
            cwd: root.path().to_owned(),
            plan_hash: built.plan_transport_hash,
        };
        ken_runtime::run_bound_process_effect_observation_with_region_end(
            &built.artifact,
            &options,
            &[],
        )
    });
    let (observed, end) = worker.unwrap().join().unwrap().unwrap();
    assert_eq!((observed.exit_status, observed.terminal_error), (7, None));
    let end = end.unwrap().invocation;
    assert!(end.live.nodes <= 1024, "{end:?}");
    assert!(end.released.nodes > 1024, "{end:?}");
}
