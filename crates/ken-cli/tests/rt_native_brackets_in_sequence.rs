//! RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH: native lowering compiles the code
//! after a resource bracket once, for both results of its acquire.
//!
//! **MEASURED:** object sizes of programs that differ only in how many brackets
//! they open one after another; exit status, stdout and stderr of both lanes;
//! and, for one program, both ordered host-effect traces. **CLAIMED:** each
//! further bracket costs about what the last one did, and a bracket's outcome
//! still selects what runs after it, after its release. **GAP:** brackets whose
//! body branches at run time still copy the code after them, and each step
//! still grows by the transfer of one more captured value (about 48 KB). The
//! unit row `a_region_without_a_row_does_not_join_at_its_acquire` pins the
//! condition that no program here reaches.
//!
//! **Promise class:** durable invariants. Each output and exit status is a
//! normative compatibility vector, read off the program.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What the programs share: outcomes as text and as a number, and the bodies.
const SHARED: &str = r#"program capabilities FS AFull

import Capability.Console.Text (write, is_terminal)

import Capability.Process.Exit (host_bind, host_pure, host_console)

import Capability.System.Resource
  (ResourceBodyResult,
    ResourceBodyOk,
    ResourceBodyErr,
    ResourceBracketResult,
    ResourceBracketOk,
    ResourceBracketBodyError,
    ResourceBracketReleaseError,
    ResourceBracketBodyAndReleaseError,
    withBuffer,
    withResource)

const Body : Type = ResourceBodyResult Int Int

const Bracket : Type = ResourceBracketResult Int Int

const Out : Type = Result ResourceError Bracket

const FileOut : Type = Result FileError Bracket

fn code (n : Int) : ExitCode = ExitCode.Failure (int_to_uint8_raw n)

fn num (outcome : Out) : Int =
  match outcome {
    Err _ ↦ (3 : Int);
    Ok bracket ↦
      match bracket {
        ResourceBracketOk value ↦ value;
        ResourceBracketBodyError error ↦ error;
        ResourceBracketReleaseError _ ↦ (5 : Int);
        ResourceBracketBodyAndReleaseError _ _ ↦ (6 : Int)
      }
  }

fn settled (bracket : Bracket) : String =
  match bracket {
    ResourceBracketOk _ ↦ "ok\n";
    ResourceBracketBodyError _ ↦ "body error\n";
    ResourceBracketReleaseError _ ↦ "release error\n";
    ResourceBracketBodyAndReleaseError _ _ ↦ "both\n"
  }

fn word (outcome : Out) : String =
  match outcome { Err _ ↦ "acquire failed\n"; Ok bracket ↦ settled bracket }

fn file_word (outcome : FileOut) : String =
  match outcome { Err _ ↦ "acquire failed\n"; Ok bracket ↦ settled bracket }

proc say (text : String) : HostIO AFull Unit visits [Console] =
  host_bind
    AFull
    (Result IOError Unit)
    Unit
    (host_console
      AFull
      (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode text)))
    (λ_. host_pure AFull Unit MkUnit)

proc gives (value : Int) : HostIO AFull Body visits [FS, Console] =
  host_pure AFull Body (ResourceBodyOk Int Int value)

proc fails : HostIO AFull Body visits [FS, Console] =
  host_pure AFull Body (ResourceBodyErr Int Int (12 : Int))

proc says : HostIO AFull Body visits [FS, Console] =
  host_bind AFull Unit Body (say "body\n") (λ_. gives (10 : Int))

const three : Nat = Suc (Suc (Suc Zero))

proc counts (turns : Nat) : HostIO AFull Body visits [FS, Console] =
  match turns {
    Zero ↦ gives (10 : Int);
    Suc rest ↦ host_bind AFull Unit Body (say "turn\n") (λ_. counts rest)
  }

proc branches (_input : ProcessInput) : HostIO AFull Body visits [FS, Console] =
  host_bind
    AFull
    Bool
    Body
    (host_console AFull Bool (is_terminal ConsoleStream.Stdin))
    (λterminal. match terminal { True ↦ says; False ↦ gives (10 : Int) })

proc rounds (turns : Nat) (total : Int) : HostIO AFull Int visits [FS, Console] =
  match turns {
    Zero ↦ host_pure AFull Int total;
    Suc rest ↦
      host_bind
        AFull
        Out
        Int
        (withBuffer AFull Int Int (8 : Int) (λ_. gives (add_int total (1 : Int))))
        (λoutcome. rounds rest (num outcome))
  }

proc main (input : ProcessInput) (caps : ProgramCaps AFull)
    : HostIO AFull ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦ "#;

fn program(main: &str) -> String {
    format!("{SHARED}{main} }}\n")
}

fn then(result: &str, answer: &str, first: &str, binder: &str, rest: &str) -> String {
    format!("(host_bind AFull {result} {answer} {first} (λ{binder}. {rest}))")
}

fn buffer(size: &str, body: &str) -> String {
    format!("(withBuffer AFull Int Int ({size} : Int) (λ_. {body}))")
}

fn end_with(value: &str) -> String {
    let exit = format!("(host_pure AFull ExitCode (code {value}))");
    then("Unit", "ExitCode", "(say \"end\\n\")", "_", &exit)
}

/// `count` brackets one after another whose outcomes nothing reads.
fn dropped(count: usize) -> String {
    let main = (0..count).fold(end_with("(7 : Int)"), |rest, _| {
        then(
            "Out",
            "ExitCode",
            &buffer("8", "gives (1 : Int)"),
            "_",
            &rest,
        )
    });
    program(&main)
}

/// `count` brackets, each body adding one to the outcome before it.
fn summed(count: usize) -> String {
    let main = (1..=count)
        .rev()
        .fold(end_with(&format!("(num o{count})")), |rest, index| {
            let before = match index {
                1 => "(0 : Int)".to_owned(),
                _ => format!("(num o{})", index - 1),
            };
            let body = format!("gives (add_int (1 : Int) {before})");
            then(
                "Out",
                "ExitCode",
                &buffer("8", &body),
                &format!("o{index}"),
                &rest,
            )
        });
    program(&main)
}

/// Three brackets around `middle`; each outcome is written before the next
/// bracket opens.
fn reported(first: &str, middle: (&str, String, &str), last: &str) -> String {
    let (kind, middle, word) = middle;
    let last = then(
        "Out",
        "ExitCode",
        &buffer("8", last),
        "o3",
        &then(
            "Unit",
            "ExitCode",
            "(say (word o3))",
            "_",
            &end_with("(num o3)"),
        ),
    );
    let middle = then(
        kind,
        "ExitCode",
        &middle,
        "o2",
        &then(
            "Unit",
            "ExitCode",
            &format!("(say ({word} o2))"),
            "_",
            &last,
        ),
    );
    program(&then(
        "Out",
        "ExitCode",
        &buffer("8", first),
        "o1",
        &then("Unit", "ExitCode", "(say (word o1))", "_", &middle),
    ))
}

fn file(name: &str, body: &str) -> (&'static str, String, &'static str) {
    let bracket = format!(
        "(withResource AFull Int Int cap (bytes_encode \"{name}\") \
         ResourceOpenMode.ResourceRead (λ_. {body}))"
    );
    ("FileOut", bracket, "file_word")
}

struct Built {
    directory: tempfile::TempDir,
}

fn ken() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ken"))
}

fn build(program: &str) -> Built {
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| directory.path().join(name);
    std::fs::write(path("program.ken"), program).unwrap();
    std::fs::write(path("profile.json"), PROFILE).unwrap();
    std::fs::write(path("held.txt"), "held\n").unwrap();
    std::fs::create_dir(path("artifact")).unwrap();
    let output = ken()
        .arg("native-build")
        .args([path("program.ken"), path("artifact"), path("profile.json")])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "native build: {stderr}\n{program}");
    Built { directory }
}

/// Exit status, stdout and stderr.
type End = (Option<i32>, String, String);

impl Built {
    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn object_bytes(&self) -> u64 {
        std::fs::metadata(self.path("artifact/ken-entrypoint.o"))
            .unwrap()
            .len()
    }

    /// Runs both lanes, interpreter first, after `shape` has seen each command.
    fn ends(&self, shape: impl Fn(&mut Command, Lane)) -> [End; 2] {
        let mut interpreter = ken();
        interpreter.arg("run").arg(self.path("program.ken"));
        let native = Command::new(self.path("artifact/ken-starter"));
        [(interpreter, Lane::Interpreter), (native, Lane::Native)].map(|(mut command, lane)| {
            command
                .current_dir(self.directory.path())
                .stdin(std::process::Stdio::null());
            shape(&mut command, lane);
            let output = command.output().unwrap();
            let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
            (
                output.status.code(),
                text(&output.stdout),
                text(&output.stderr),
            )
        })
    }

    fn assert_ends(&self, status: i32, stdout: &str) {
        let expected = (Some(status), stdout.to_owned(), String::new());
        let [interpreter, native] = self.ends(|_, _| {});
        assert_eq!(interpreter, expected, "interpreter");
        assert_eq!(native, expected, "native");
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Lane {
    Interpreter,
    Native,
}

/// AC-1 and AC-3. With a copy of the rest of the program in each arm of the
/// acquire, the step from three to four brackets is about 1.5 times the step
/// from two to three. Compiled once, it is about 1.1 times.
#[test]
fn each_bracket_costs_about_what_the_last_one_did() {
    let [two, three, four] = [2, 3, 4].map(|count| {
        let built = build(&dropped(count));
        built.assert_ends(7, "end\n");
        built.object_bytes()
    });
    let (before, last) = (three - two, four - three);
    assert!(
        4 * last < 5 * before,
        "the step to four brackets is {last} bytes and the step to three is {before}"
    );
}

/// AC-1, where each body reads the outcome before it.
#[test]
fn a_bracket_reads_the_outcome_before_it() {
    build(&summed(4)).assert_ends(4, "end\n");
}

/// AC-2. The first body and the last write, so the order of all of it shows.
#[test]
fn a_failing_middle_body_does_not_skip_the_last_bracket() {
    let middle = ("Out", buffer("8", "fails"), "word");
    build(&reported("says", middle, "says"))
        .assert_ends(10, "body\nok\nbody error\nbody\nok\nend\n");
}

/// AC-2. The middle body is never entered: it would write.
#[test]
fn a_failed_middle_acquire_runs_what_follows_and_not_its_body() {
    let middle = ("Out", buffer("0", "says"), "word");
    build(&reported("gives (1 : Int)", middle, "gives (2 : Int)"))
        .assert_ends(2, "ok\nacquire failed\nok\nend\n");
    build(&reported(
        "gives (1 : Int)",
        file("absent.txt", "says"),
        "gives (2 : Int)",
    ))
    .assert_ends(2, "ok\nacquire failed\nok\nend\n");
}

/// AC-2, where a body branches at run time and another loops.
#[test]
fn bodies_that_branch_and_loop_keep_their_place() {
    let middle = ("Out", buffer("8", "branches input"), "word");
    build(&reported("says", middle, "counts three"))
        .assert_ends(10, "body\nok\nok\nturn\nturn\nturn\nok\nend\n");
}

/// AC-2. No program can make a release fail by itself, so `fail_close.c` makes
/// the close of `held.txt` report EIO. The run without it is the control.
#[test]
#[cfg(target_arch = "x86_64")]
fn a_failed_release_is_reported_and_the_last_bracket_runs() {
    for (body, released, failed) in [
        ("gives (1 : Int)", "ok", "release error"),
        ("fails", "body error", "both"),
    ] {
        let built = build(&reported(
            "gives (1 : Int)",
            file("held.txt", body),
            "gives (2 : Int)",
        ));
        built.assert_ends(2, &format!("ok\n{released}\nok\nend\n"));
        let preload = fail_close_preload(built.directory.path());
        let ends = built.ends(|command, lane| {
            command
                .env("LD_PRELOAD", &preload)
                .env("FAIL_CLOSE", "/held.txt");
            if lane == Lane::Interpreter {
                // `WORKER_CHILD_VAR` in `ken-cli/src/worker_process.rs`.
                command.env("FAIL_CLOSE_WORKER", "KEN_CLI_WORKER_CHILD_FAULT_FD");
            }
        });
        let expected = (Some(2), format!("ok\n{failed}\nok\nend\n"), String::new());
        assert_eq!(ends, [expected.clone(), expected]);
    }
}

#[cfg(target_arch = "x86_64")]
fn fail_close_preload(directory: &Path) -> PathBuf {
    let source = directory.join("fail_close.c");
    let library = directory.join("libfail_close.so");
    std::fs::write(&source, include_str!("support/fail_close.c")).unwrap();
    let status = Command::new("cc")
        .args(["-Wall", "-shared", "-fPIC", "-o"])
        .args([&library, &source])
        .status()
        .expect("compile the close preload");
    assert!(status.success(), "the close preload did not compile");
    library
}

/// AC-2. A bracket opened inside another, or on each turn of a loop, and a
/// program that stops at the first acquire that fails (Architect
/// `evt_42vm5wv1stdhx`, shapes `N3`, `G2`, `L3` and `E3`).
#[test]
fn brackets_in_other_places_keep_their_outcomes() {
    let last = "(host_pure AFull Body (ResourceBodyOk Int Int (num o3)))".to_owned();
    let inside = (1..=3).rev().fold(last, |rest, index| {
        let body = format!("gives ({index} : Int)");
        then(
            "Out",
            "Body",
            &buffer("8", &body),
            &format!("o{index}"),
            &rest,
        )
    });
    let outer = then(
        "Out",
        "ExitCode",
        &buffer("8", &inside),
        "o0",
        &end_with("(num o0)"),
    );
    build(&program(&outer)).assert_ends(3, "end\n");

    let nested = then(
        "Out",
        "Body",
        &buffer("8", "fails"),
        "inner",
        "gives (num inner)",
    );
    let sum = end_with("(add_int (num o1) (num o2))");
    let looping = then("Out", "ExitCode", &buffer("8", "counts three"), "o2", &sum);
    let nested = then("Out", "ExitCode", &buffer("8", &nested), "o1", &looping);
    build(&program(&nested)).assert_ends(22, "turn\nturn\nturn\nend\n");

    let turns = then(
        "Int",
        "ExitCode",
        "(rounds three (0 : Int))",
        "total",
        &end_with("total"),
    );
    build(&program(&turns)).assert_ends(3, "end\n");

    for (size, status, stdout) in [("8", 9, "end\n"), ("0", 4, "")] {
        let stopping = [("8", 3), (size, 4), ("8", 5)]
            .iter()
            .enumerate()
            .rev()
            .fold(end_with("(9 : Int)"), |rest, (index, (size, failed))| {
                let choose = format!(
                    "match o{index} {{ Err _ ↦ host_pure AFull ExitCode (code ({failed} : Int)); \
                     Ok _ ↦ {rest} }}"
                );
                let bracket = buffer(size, "gives (1 : Int)");
                then("Out", "ExitCode", &bracket, &format!("o{index}"), &choose)
            });
        build(&program(&stopping)).assert_ends(status, stdout);
    }
}

/// AC-2. Equal output does not show when a buffer was released, so this row
/// compares both ordered host-effect traces and pins the order in them.
#[test]
fn each_release_runs_before_what_follows_its_bracket() {
    use ken_runtime::CanonicalRequestV1 as Request;
    use std::os::unix::ffi::OsStrExt;

    let source = reported("says", ("Out", buffer("8", "fails"), "word"), "says");
    let directory = tempfile::tempdir().unwrap();
    let catalog = [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let interpreted = ken_cli::run_program_effect_observation(
        &source,
        ken_cli::SourceFormat::Ken,
        &catalog,
        &[],
        &[],
        directory.path().as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new_at(directory.path()),
    )
    .expect("the interpreter runs the program");
    let output = ken_cli::build_native_program_with_roots(
        &source,
        ken_cli::SourceFormat::Ken,
        &catalog,
        "brackets-in-sequence",
        directory.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .expect("the program builds natively");
    let native = ken_runtime::run_bound_process_effect_observation(
        &output.artifact,
        &ken_runtime::NativeEffectRunOptionsV1 {
            arguments: Vec::new(),
            environment: Vec::new(),
            cwd: directory.path().to_owned(),
            plan_hash: output.plan_transport_hash,
        },
    )
    .expect("the native program runs");
    assert_eq!(native.effect_trace, interpreted.effect_trace);
    assert_eq!(native.exit_status, interpreted.exit_status);

    let order = native
        .effect_trace
        .iter()
        .map(|event| match &event.request {
            Request::ConsoleWrite { bytes, .. } => {
                String::from_utf8_lossy(bytes).trim_end().to_owned()
            }
            Request::ResourceRelease => "release".to_owned(),
            _ => "acquire".to_owned(),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            "acquire",
            "body",
            "release",
            "ok",
            "acquire",
            "release",
            "body error",
            "acquire",
            "body",
            "release",
            "ok",
            "end",
        ]
    );
}
