//! RT-NATIVE-BRACKET-BODY-INPUT-MATCH-TRAP: a bracket's body may match the
//! program's input and write in the arm.
//!
//! The input reaches such a match in borrowed form. Its arms used to be lowered
//! as values, with the bracket's continuation applied to the finished answer.
//! An arm that writes then handed that continuation a stored `Vis`, and the
//! program built and died: with SIGILL, or with "malformed borrowed process
//! input".
//!
//! Promise class, unless a row says otherwise: durable invariant.
//!
//! MEASURED: each program is built once, and run with no argument and with one.
//! Exit status and both output streams are compared with `ken run`. Two
//! programs also compare the ordered effect trace of both engines.
//! CLAIMED: an arm's effect runs in the bracket's continuation, between the
//! acquire and the release, whichever arm the input selects.
//! THE GAP: no program was found that still reaches either trap, which is a
//! search and not a proof. The sealed trap stays in the lowering as a run-time
//! backstop, and working programs contain it.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// `HELPERS` and `ACTION` are replaced by each row. `ACTION` is the bracket
/// itself, so a body is written in the bracket's own closure.
const PROGRAM: &str = r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_pure, host_console)

import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyOk, ResourceBodyErr, ResourceBracketResult,
    ResourceBracketOk, withBuffer)

const Body : Type = ResourceBodyResult Unit Unit

const Bracket : Type = Result ResourceError (ResourceBracketResult Unit Unit)

const passed : HostIO AFull Body = host_pure AFull Body (ResourceBodyOk Unit Unit MkUnit)

const failed : HostIO AFull Body = host_pure AFull Body (ResourceBodyErr Unit Unit MkUnit)

fn t (text : String) : Bytes = bytes_encode text

proc say (text : Bytes) (next : HostIO AFull Body) : HostIO AFull Body visits [FS, Console] =
  host_bind AFull (Result IOError Unit) Body
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)) (λ_. next)

HELPERS

proc main (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match caps {
    ProgramCaps.MkProgramCaps cap ↦
      host_bind AFull Bracket ExitCode
        (ACTION)
        (λobserved.
          match observed {
            Ok (ResourceBracketOk _) ↦ host_pure AFull ExitCode ExitCode.Success;
            Ok _ ↦ host_pure AFull ExitCode (ExitCode.Failure (19 : UInt8));
            Err _ ↦ host_pure AFull ExitCode (ExitCode.Failure (20 : UInt8))
          })
  }
"#;

/// Runs a bracket inside another's body and continues with `z`.
const THEN_Z: &str = r#"proc then_z (action : HostIO AFull Bracket) : HostIO AFull Body visits [FS, Console] =
  host_bind AFull Bracket Body action
    (λobserved. match observed { Ok (ResourceBracketOk _) ↦ say (t "z") passed; Ok _ ↦ failed; Err _ ↦ failed })"#;

/// The body reads nothing but the input's constructor.
const MATCH_AND_WRITE: &str = r#"match input { MkProcessInput _ _ _ ↦ say (t "y") passed }"#;

/// The body writes, and ends in failure when there is an argument.
const FAIL_AFTER_WRITE: &str = r#"match input { MkProcessInput args _ _ ↦
    match args { Nil ↦ say (t "n") passed; Cons _ _ ↦ say (t "y") failed } }"#;

fn bracket(body: &str) -> String {
    format!("withBuffer AFull Unit Unit (8 : Int) (λ_. {body})")
}

/// A match on the argument list, with one body per constructor.
fn on_arguments(none: &str, some: &str) -> String {
    format!(
        "match input {{ MkProcessInput args _ _ ↦ match args {{ Nil ↦ {none}; Cons a _ ↦ {some} }} }}"
    )
}

fn program(helpers: &str, action: &str) -> String {
    PROGRAM
        .replace("HELPERS", helpers)
        .replace("ACTION", action)
}

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// A directory holding one program, its profile and the catalog.
struct Stage(tempfile::TempDir);

impl Stage {
    fn new(source: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = |name: &str| root.path().join(name);
        fs::write(path("main.ken"), source).unwrap();
        fs::write(path("profile.json"), PROFILE).unwrap();
        fs::create_dir(path("build")).unwrap();
        // Imports are found in catalog/packages beside an ancestor of the source.
        let packages = path("catalog/packages");
        fs::create_dir_all(packages.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(catalog(), packages).unwrap();
        Self(root)
    }

    fn run(&self, program: impl AsRef<std::ffi::OsStr>, args: &[&str]) -> Output {
        Command::new(program)
            .args(args)
            .current_dir(self.0.path())
            .env_remove("RUST_MIN_STACK")
            .output()
            .unwrap()
    }

    fn build(&self) -> Output {
        self.run(
            env!("CARGO_BIN_EXE_ken"),
            &["native-build", "main.ken", "build", "profile.json"],
        )
    }
}

/// `expected` is the status and output with no argument, then with `a`.
fn agrees(source: &str, expected: [(i32, &str); 2]) {
    let stage = Stage::new(source);
    let built = stage.build();
    assert_eq!(built.status.code(), Some(0), "{built:?}");
    let executable = String::from_utf8(built.stdout).unwrap();
    let executable = stage.0.path().join(executable.trim());
    let cases: [(&[&str], &[&str]); 2] = [
        (&["run", "main.ken"], &[]),
        (&["run", "main.ken", "--", "a"], &["a"]),
    ];
    for ((run, arguments), (status, stdout)) in cases.into_iter().zip(expected) {
        let interpreted = stage.run(env!("CARGO_BIN_EXE_ken"), run);
        assert_eq!(interpreted.status.code(), Some(status), "{interpreted:?}");
        assert_eq!(String::from_utf8_lossy(&interpreted.stdout), stdout);
        let native = stage.run(&executable, arguments);
        assert_eq!(native.status.code(), Some(status), "{native:?}");
        assert_eq!(String::from_utf8_lossy(&native.stdout), stdout);
        assert_eq!(native.stderr, interpreted.stderr);
    }
}

fn body_agrees(body: &str, expected: [(i32, &str); 2]) {
    agrees(&program("", &bracket(body)), expected);
}

#[test]
fn an_arm_that_writes_agrees() {
    body_agrees(MATCH_AND_WRITE, [(0, "y"), (0, "y")]);
}

#[test]
fn a_write_spelled_out_in_the_arm_agrees() {
    body_agrees(
        r#"match input { MkProcessInput _ _ _ ↦
          host_bind AFull (Result IOError Unit) Body
            (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (t "y"))) (λ_. passed) }"#,
        [(0, "y"), (0, "y")],
    );
}

/// The inner match has a borrowed pointer as its scrutinee.
#[test]
fn a_match_on_the_argument_list_agrees() {
    body_agrees(
        &on_arguments("passed", r#"say (t "y") passed"#),
        [(0, ""), (0, "y")],
    );
}

#[test]
fn a_branch_on_an_argument_length_agrees() {
    let helpers = r#"proc stage (size : Int) : HostIO AFull Body visits [FS, Console] =
  match eq_int size (0 : Int) { True ↦ passed; False ↦ say (t "y") passed }

proc sized (input : ProcessInput) : HostIO AFull Body visits [FS, Console] =
  match input { MkProcessInput args _ _ ↦ match args { Nil ↦ stage (0 : Int); Cons a _ ↦ stage (bytes_length a) } }"#;
    agrees(
        &program(helpers, &bracket("sized input")),
        [(0, ""), (0, "y")],
    );
}

/// This is the program that died with "malformed borrowed process input".
#[test]
fn an_argument_list_captured_by_the_body_agrees() {
    let helpers = r#"proc hold (o : List Bytes) : HostIO AFull Bracket visits [FS, Console] =
  withBuffer AFull Unit Unit (8 : Int) (λ_. match o { Nil ↦ say (t "n") passed; Cons _ _ ↦ say (t "y") passed })"#;
    agrees(
        &program(
            helpers,
            "match input { MkProcessInput args _ _ ↦ hold args }",
        ),
        [(0, "n"), (0, "y")],
    );
}

#[test]
fn an_arm_that_writes_the_argument_agrees() {
    body_agrees(
        &on_arguments(r#"say (t "n") passed"#, "say a passed"),
        [(0, "n"), (0, "a")],
    );
}

/// The action is chosen outside the bracket and run as its body.
#[test]
fn a_captured_action_run_as_the_body_agrees() {
    let helpers = r#"proc hold (action : HostIO AFull Body) : HostIO AFull Bracket visits [FS, Console] =
  withBuffer AFull Unit Unit (8 : Int) (λ_. action)"#;
    agrees(
        &program(helpers, &format!("hold ({MATCH_AND_WRITE})")),
        [(0, "y"), (0, "y")],
    );
}

#[test]
fn an_arm_that_writes_and_then_fails_agrees() {
    body_agrees(FAIL_AFTER_WRITE, [(0, "n"), (19, "y")]);
}

#[test]
fn an_input_matched_twice_agrees() {
    body_agrees(
        &on_arguments(
            r#"say (t "n") passed"#,
            "match input { MkProcessInput again _ _ ↦ match again { Nil ↦ failed; Cons _ _ ↦ say a passed } }",
        ),
        [(0, "n"), (0, "a")],
    );
}

/// Each further read of the input multiplies the size of the build, so this
/// row stops at two.
#[test]
fn an_input_read_again_by_a_writing_arm_agrees() {
    body_agrees(
        &on_arguments(
            r#"say (t "0") passed"#,
            r#"match input { MkProcessInput again _ _ ↦ match again { Nil ↦ say (t "1") passed; Cons b _ ↦ say b passed } }"#,
        ),
        [(0, "0"), (0, "a")],
    );
}

#[test]
fn a_match_inside_a_nested_bracket_agrees() {
    let helpers = r#"proc nested (action : HostIO AFull Bracket) : HostIO AFull Body visits [FS, Console] =
  host_bind AFull Bracket Body action
    (λobserved. match observed { Ok (ResourceBracketOk _) ↦ passed; Ok _ ↦ failed; Err _ ↦ failed })"#;
    let body = format!("nested ({})", bracket(MATCH_AND_WRITE));
    agrees(&program(helpers, &bracket(&body)), [(0, "y"), (0, "y")]);
}

#[test]
fn a_match_in_each_of_two_brackets_in_turn_agrees() {
    let one = bracket(MATCH_AND_WRITE);
    agrees(
        &program(
            "",
            &format!("host_bind AFull Bracket Bracket ({one}) (λ_. {one})"),
        ),
        [(0, "yy"), (0, "yy")],
    );
}

/// The inner bracket's result is matched by an arm that writes, so the program
/// has a checked transport, and the argument list is matched as one of the
/// composed eliminators instead of by its own producer.
#[test]
fn an_argument_match_in_the_body_of_a_followed_bracket_agrees() {
    let inner = bracket(&on_arguments("passed", "say a passed"));
    agrees(
        &program(THEN_Z, &bracket(&format!("then_z ({inner})"))),
        [(0, "z"), (0, "az")],
    );
}

#[test]
fn an_argument_match_around_a_followed_bracket_agrees() {
    let inner = format!("then_z ({})", bracket("passed"));
    agrees(
        &program(
            THEN_Z,
            &bracket(&on_arguments(&inner, &format!("say a ({inner})"))),
        ),
        [(0, "z"), (0, "az")],
    );
}

/// Each turn of a recursive function opens a bracket, whose arm opens another,
/// and writes when the outer one has ended. The function that settles the outer
/// bracket is not `main`.
#[test]
fn a_bracket_and_a_write_on_every_turn_agree() {
    let turns = r#"proc finish (text : Bytes) (code : ExitCode) : HostIO AFull ExitCode visits [FS, Console] =
  host_bind AFull (Result IOError Unit) ExitCode
    (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout text)) (λ_. host_pure AFull ExitCode code)

proc turns (left : List UInt8) (input : ProcessInput) : HostIO AFull ExitCode visits [FS, Console] =
  match left {
    Nil ↦ finish (t "e") (ExitCode.Failure (7 : UInt8));
    Cons _ rest ↦
      host_bind AFull Bracket ExitCode
        (ACTION)
        (λobserved.
          match observed {
            Ok (ResourceBracketOk _) ↦
              host_bind AFull (Result IOError Unit) ExitCode
                (host_console AFull (Result IOError Unit) (write ConsoleStream.Stdout (t "w")))
                (λ_. turns rest input);
            Ok _ ↦ finish (t "x") (ExitCode.Failure (7 : UInt8));
            Err _ ↦ finish (t "y") (ExitCode.Failure (7 : UInt8))
          })
  }

proc main (input : ProcessInput) (_caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  turns (bytes_to_list b"123") input
"#;
    let inner = format!("then_z ({})", bracket("passed"));
    let outer = bracket(&on_arguments("passed", &format!("say a ({inner})")));
    let (prelude, _) = PROGRAM.split_once("proc main").unwrap();
    let source = format!("{prelude}{turns}")
        .replace("HELPERS", THEN_Z)
        .replace("ACTION", &outer);
    agrees(&source, [(7, "wwwe"), (7, "azwazwazwe")]);
}

// Four programs that built and agreed before the repair.

#[test]
fn an_arm_that_writes_nothing_agrees() {
    body_agrees(
        "match input { MkProcessInput _ _ _ ↦ passed }",
        [(0, ""), (0, "")],
    );
}

#[test]
fn a_write_with_no_match_agrees() {
    body_agrees(r#"say (t "y") passed"#, [(0, "y"), (0, "y")]);
}

#[test]
fn a_match_around_the_bracket_agrees() {
    let action = format!(
        "match input {{ MkProcessInput _ _ _ ↦ {} }}",
        bracket(r#"say (t "y") passed"#)
    );
    agrees(&program("", &action), [(0, "y"), (0, "y")]);
}

#[test]
fn a_match_that_picks_a_number_agrees() {
    let helpers = r#"proc pick (n : Int) : HostIO AFull Body visits [FS, Console] =
  match eq_int n (0 : Int) { True ↦ passed; False ↦ say (t "y") passed }"#;
    let body = "pick (match input { MkProcessInput args _ _ ↦ match args { Nil ↦ (0 : Int); Cons _ _ ↦ (1 : Int) } })";
    agrees(&program(helpers, &bracket(body)), [(0, ""), (0, "y")]);
}

/// Promise class: transition sentinel. It retires when a body can match a
/// captured `Option`; the program must then agree with `ken run`.
#[test]
fn a_match_on_a_captured_option_is_refused_by_name() {
    let helpers = r#"proc hold (o : Option Int) : HostIO AFull Bracket visits [FS, Console] =
  withBuffer AFull Unit Unit (8 : Int) (λ_. match o { None ↦ say (t "n") passed; Some _ ↦ say (t "y") passed })"#;
    let action = "hold (match input { MkProcessInput args _ _ ↦ match args { Nil ↦ None Int; Cons _ _ ↦ Some Int (1 : Int) } })";
    let built = Stage::new(&program(helpers, action)).build();
    let stderr = String::from_utf8_lossy(&built.stderr);
    assert_eq!(built.status.code(), Some(1), "{built:?}");
    assert!(
        stderr.contains("PendingCallAdmission: refused pending call: UnsupportedRouteEdge"),
        "{stderr}"
    );
}

/// Both engines acquire, write and release, in that order, with equal requests and
/// outcomes.
fn traces_agree(source: &str, argument: Option<&str>, status: i32) {
    use ken_runtime::HostOpV1::{BufferAllocate, ConsoleWrite, ResourceRelease};

    let build = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    let built = ken_cli::build_native_program_with_roots(
        source,
        ken_cli::SourceFormat::Ken,
        &[catalog()],
        "rt_native_bracket_body_input_match",
        build.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap();
    let native = ken_runtime::run_bound_process_effect_observation(
        &built.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: argument.into_iter().map(Into::into).collect(),
            environment: Vec::new(),
            cwd: cwd.path().to_owned(),
            plan_hash: built.plan_transport_hash,
        },
    )
    .unwrap();
    let arguments: Vec<Vec<u8>> = argument
        .into_iter()
        .map(|a| a.as_bytes().to_vec())
        .collect();
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &[catalog()],
        &arguments,
        &[],
        cwd.path().as_os_str().as_encoded_bytes(),
        &mut ken_interp::PosixHost::new_at(cwd.path()),
    )
    .unwrap();
    for lane in [&interpreted, &native] {
        assert_eq!(lane.exit_status, status, "{:?}", lane.effect_trace);
        assert_eq!(lane.terminal_error, None);
        let operations: Vec<_> = lane
            .effect_trace
            .iter()
            .map(|event| event.operation)
            .collect();
        assert_eq!(operations, [BufferAllocate, ConsoleWrite, ResourceRelease]);
    }
    assert_eq!(interpreted.effect_trace, native.effect_trace);
}

#[test]
fn the_write_runs_between_the_acquire_and_the_release() {
    traces_agree(&program("", &bracket(MATCH_AND_WRITE)), None, 0);
}

#[test]
fn a_body_that_fails_after_its_write_still_releases_last() {
    traces_agree(&program("", &bracket(FAIL_AFTER_WRITE)), Some("a"), 19);
}
