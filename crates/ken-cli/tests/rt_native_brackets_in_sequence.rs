//! RT-NATIVE-BRACKETS-IN-SEQUENCE-GROWTH: native lowering compiles the code
//! after a resource bracket once, for both results of its acquire.
//! RT-NATIVE-CODE-AFTER-BRANCH-COPIED: also when the bracket's body performs a
//! step, so that the bracket settles in another function.
//!
//! **MEASURED:** object sizes of programs that differ only in how many brackets
//! they open one after another; exit status, stdout and stderr of both lanes;
//! and, for some programs, both ordered host-effect traces. **CLAIMED:** each
//! further bracket costs about what the last one did, and a bracket's outcome
//! still selects what runs after it, once and after its release. **GAP:** where
//! no body performs a step, each further bracket still costs a little more than
//! the last, for the transfer of one more captured value. Two conditions that no
//! program here reaches are pinned by unit rows:
//! `a_region_without_a_row_does_not_join_at_its_acquire` and
//! `an_arm_stops_before_its_bind_and_proves_a_direct_answer`.
//!
//! **Promise class:** durable invariants. Each output and exit status is a
//! normative compatibility vector, read off the program.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The starter profile.
const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":256},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

/// What the programs share: outcomes as text and as a number, and the bodies.
const SHARED: &str = r#"program capabilities FS FullAccess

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

proc say (text : String) : HostIO FullAccess Unit visits [Console] =
  host_bind
    FullAccess
    (Result IOError Unit)
    Unit
    (host_console
      FullAccess
      (Result IOError Unit)
      (write ConsoleStream.Stdout (bytes_encode text)))
    (λ_. host_pure FullAccess Unit MkUnit)

proc gives (value : Int) : HostIO FullAccess Body visits [FS, Console] =
  host_pure FullAccess Body (ResourceBodyOk Int Int value)

proc fails : HostIO FullAccess Body visits [FS, Console] =
  host_pure FullAccess Body (ResourceBodyErr Int Int (12 : Int))

proc says : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Unit Body (say "body\n") (λ_. gives (10 : Int))

const three : Nat = Suc (Suc (Suc Zero))

proc counts (turns : Nat) : HostIO FullAccess Body visits [FS, Console] =
  match turns {
    Zero ↦ gives (10 : Int);
    Suc rest ↦ host_bind FullAccess Unit Body (say "turn\n") (λ_. counts rest)
  }

proc branches (_input : ProcessInput) : HostIO FullAccess Body visits [FS, Console] =
  host_bind
    FullAccess
    Bool
    Body
    (host_console FullAccess Bool (is_terminal ConsoleStream.Stdin))
    (λterminal. match terminal { True ↦ says; False ↦ gives (10 : Int) })

proc asks : HostIO FullAccess Bool visits [FS, Console] =
  host_console FullAccess Bool (is_terminal ConsoleStream.Stdin)

proc steps : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Bool Body asks (λ_. gives (10 : Int))

proc steps_twice : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Unit Body (say "first\n") (λ_. says)

proc picks : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Bool Body asks
    (λterminal. match terminal { True ↦ steps_twice; False ↦ counts three })

proc fails_late : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Bool Body asks
    (λterminal.
      match terminal {
        True ↦ fails;
        False ↦ host_bind FullAccess Unit Body (say "late\n") (λ_. fails)
      })

proc opens : HostIO FullAccess Body visits [FS, Console] =
  host_bind FullAccess Out Body (withBuffer FullAccess Int Int (8 : Int) (λ_. picks))
    (λinner. host_bind FullAccess Unit Body (say (word inner)) (λ_. gives (num inner)))

proc answers_bool : HostIO FullAccess Bool visits [FS, Console] =
  host_bind FullAccess Out Bool (withBuffer FullAccess Int Int (8 : Int) (λ_. picks))
    (λoutcome. host_pure FullAccess Bool (eq_int (num outcome) (10 : Int)))

proc answers_exit : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Out ExitCode (withBuffer FullAccess Int Int (8 : Int) (λ_. picks))
    (λoutcome. host_pure FullAccess ExitCode (code (num outcome)))

proc answers_unit : HostIO FullAccess Unit visits [FS, Console] =
  host_bind FullAccess Out Unit (withBuffer FullAccess Int Int (8 : Int) (λ_. picks)) (λoutcome. say (word outcome))

proc rounds_with_steps (turns : Nat) (total : Int) : HostIO FullAccess Int visits [FS, Console] =
  match turns {
    Zero ↦ host_pure FullAccess Int total;
    Suc rest ↦
      host_bind FullAccess Out Int (withBuffer FullAccess Int Int (8 : Int) (λ_. picks))
        (λoutcome. rounds_with_steps rest (add_int total (num outcome)))
  }

proc rounds (turns : Nat) (total : Int) : HostIO FullAccess Int visits [FS, Console] =
  match turns {
    Zero ↦ host_pure FullAccess Int total;
    Suc rest ↦
      host_bind
        FullAccess
        Out
        Int
        (withBuffer FullAccess Int Int (8 : Int) (λ_. gives (add_int total (1 : Int))))
        (λoutcome. rounds rest (num outcome))
  }

proc main (input : ProcessInput) (caps : ProgramCaps FullAccess)
    : HostIO FullAccess ExitCode visits [FS, Console] =
  match caps { ProgramCaps.MkProgramCaps cap ↦ "#;

fn program(main: &str) -> String {
    format!("{SHARED}{main} }}\n")
}

fn then(result: &str, answer: &str, first: &str, binder: &str, rest: &str) -> String {
    format!("(host_bind FullAccess {result} {answer} {first} (λ{binder}. {rest}))")
}

fn buffer(size: &str, body: &str) -> String {
    format!("(withBuffer FullAccess Int Int ({size} : Int) (λ_. {body}))")
}

fn end_with(value: &str) -> String {
    let exit = format!("(host_pure FullAccess ExitCode (code {value}))");
    then("Unit", "ExitCode", "(say \"end\\n\")", "_", &exit)
}

/// `count` brackets around `body`, one after another, whose outcomes nothing
/// reads.
fn dropped(count: usize, body: &str) -> String {
    let main = (0..count).fold(end_with("(7 : Int)"), |rest, _| {
        then("Out", "ExitCode", &buffer("8", body), "_", &rest)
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
        "(withResource FullAccess Int Int cap (bytes_encode \"{name}\") \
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

    /// The same with a terminal as standard input.
    fn assert_ends_on_a_terminal(&self, status: i32, stdout: &str) {
        let expected = (Some(status), stdout.to_owned(), String::new());
        let (_master, terminal) = terminal();
        let ends = self.ends(|command, _| {
            command.stdin(terminal.try_clone().unwrap());
        });
        assert_eq!(ends, [expected.clone(), expected], "interpreter, native");
    }
}

/// Both ends of a new pseudo-terminal; the first keeps the second alive.
fn terminal() -> (std::fs::File, std::fs::File) {
    use std::os::fd::FromRawFd;
    let (mut master, mut slave) = (-1, -1);
    // SAFETY: `openpty` writes both descriptors, which nothing else owns.
    unsafe {
        let status = libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert_eq!(status, 0, "openpty: {}", std::io::Error::last_os_error());
        (
            std::fs::File::from_raw_fd(master),
            std::fs::File::from_raw_fd(slave),
        )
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
        let built = build(&dropped(count, "gives (1 : Int)"));
        built.assert_ends(7, "end\n");
        built.object_bytes()
    });
    let (before, last) = (three - two, four - three);
    assert!(
        4 * last < 5 * before,
        "the step to four brackets is {last} bytes and the step to three is {before}"
    );
}

/// From `first` brackets on, the third step is at most 1.2 times the first one.
/// With a copy of the rest of the program in each arm of the acquire, it is more
/// than twice as long.
fn assert_even_steps(first: usize, body: &str) {
    let sizes = [0, 1, 2, 3].map(|more| {
        let built = build(&dropped(first + more, body));
        if more == 3 {
            built.assert_ends(7, "end\n");
        }
        built.object_bytes()
    });
    let (first, last) = (sizes[1] - sizes[0], sizes[3] - sizes[2]);
    assert!(5 * last <= 6 * first, "the objects have {sizes:?} bytes");
}

/// The bracket settles in the function that goes on from the step.
#[test]
fn a_step_in_each_body_costs_about_the_same_each_time() {
    assert_even_steps(1, "steps");
}

/// The body is a large procedure. Called once it is written out, and from two
/// brackets on it stands once in the program, so the second one can make the
/// program smaller. Hence the steps are counted from there.
#[test]
fn a_branch_in_each_body_costs_about_the_same_each_time() {
    assert_even_steps(2, "branches input");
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

/// Two brackets around `body` one after another, each outcome written after it.
fn assert_twice(body: &str, status: i32, once: &str, on_a_terminal: &str) {
    let last = then(
        "Unit",
        "ExitCode",
        "(say (word o2))",
        "_",
        &end_with("(num o2)"),
    );
    let last = then("Out", "ExitCode", &buffer("8", body), "o2", &last);
    let first = then("Unit", "ExitCode", "(say (word o1))", "_", &last);
    let built = build(&program(&then(
        "Out",
        "ExitCode",
        &buffer("8", body),
        "o1",
        &first,
    )));
    built.assert_ends(status, &format!("{once}{once}end\n"));
    built.assert_ends_on_a_terminal(status, &format!("{on_a_terminal}{on_a_terminal}end\n"));
}

/// AC-2. What follows a bracket runs once, whichever way its body went.
#[test]
fn a_body_with_steps_keeps_its_place() {
    assert_twice("steps", 10, "ok\n", "ok\n");
    assert_twice("steps_twice", 10, "first\nbody\nok\n", "first\nbody\nok\n");
    assert_twice("picks", 10, "turn\nturn\nturn\nok\n", "first\nbody\nok\n");
}

#[test]
fn a_body_that_fails_late_or_opens_a_bracket_keeps_its_place() {
    assert_twice("fails_late", 12, "late\nbody error\n", "body error\n");
    assert_twice(
        "opens",
        10,
        "turn\nturn\nturn\nok\nok\n",
        "first\nbody\nok\nok\n",
    );
}

/// AC-2. The body with steps is not entered if its acquire fails.
#[test]
fn a_failed_acquire_of_a_body_with_steps_runs_what_follows_once() {
    for middle in [
        ("Out", buffer("0", "picks"), "word"),
        file("absent.txt", "picks"),
    ] {
        build(&reported("steps", middle, "says"))
            .assert_ends(10, "ok\nacquire failed\nbody\nok\nend\n");
    }
}

/// AC-2. A bracket with steps inside another one, in a function that answers
/// something else, and on each turn of a recursion.
#[test]
fn a_body_with_steps_keeps_its_place_elsewhere() {
    let turns = "turn\nturn\nturn\n";
    let inside = then(
        "Out",
        "Body",
        &buffer("8", "picks"),
        "o2",
        "(gives (add_int (num o1) (num o2)))",
    );
    let inside = then("Out", "Body", &buffer("8", "picks"), "o1", &inside);
    let outer = then(
        "Out",
        "ExitCode",
        &buffer("8", &inside),
        "o0",
        &end_with("(num o0)"),
    );
    let built = build(&program(&outer));
    built.assert_ends(20, &format!("{turns}{turns}end\n"));
    built.assert_ends_on_a_terminal(20, "first\nbody\nfirst\nbody\nend\n");

    let total = then(
        "Int",
        "ExitCode",
        "(rounds_with_steps three (0 : Int))",
        "total",
        &end_with("total"),
    );
    build(&program(&total)).assert_ends(30, &format!("{turns}{turns}{turns}end\n"));
}

#[test]
fn a_body_with_steps_keeps_its_place_in_a_function() {
    let last = then(
        "ExitCode",
        "ExitCode",
        "answers_exit",
        "status",
        &then(
            "Unit",
            "ExitCode",
            "(say \"end\\n\")",
            "_",
            "(host_pure FullAccess ExitCode status)",
        ),
    );
    let chosen = format!(
        "match right {{ True ↦ {last}; False ↦ {} }}",
        end_with("(1 : Int)")
    );
    let main = then(
        "Unit",
        "ExitCode",
        "answers_unit",
        "_",
        &then("Bool", "ExitCode", "answers_bool", "right", &chosen),
    );
    let turns = "turn\nturn\nturn\n";
    let built = build(&program(&main));
    built.assert_ends(10, &format!("{turns}ok\n{turns}{turns}end\n"));
    built.assert_ends_on_a_terminal(10, "first\nbody\nok\nfirst\nbody\nfirst\nbody\nend\n");
}

/// AC-2. A program that ends after the first body with steps that did not
/// succeed: its acquire failed, or the body did. What stands behind is not run.
#[test]
fn a_program_stops_after_a_body_with_steps() {
    let turns = "turn\nturn\nturn\n";
    let steps = "first\nbody\n";
    for (size, body, status, stdout, on_a_terminal) in [
        (
            "8",
            "picks",
            9,
            format!("{turns}body\nend\n"),
            "first\nbody\nbody\nend\n",
        ),
        ("0", "picks", 3, String::new(), ""),
        ("8", "fails_late", 12, "late\n".to_owned(), ""),
    ] {
        let last = end_with("(9 : Int)");
        let main = [("8", "picks"), (size, body), ("8", "says")]
            .iter()
            .enumerate()
            .rev()
            .fold(last, |rest, (index, (size, body))| {
                let choose = format!(
                    "match eq_int (num o{index}) (10 : Int) {{ True ↦ {rest}; \
                     False ↦ host_pure FullAccess ExitCode (code (num o{index})) }}"
                );
                then(
                    "Out",
                    "ExitCode",
                    &buffer(size, body),
                    &format!("o{index}"),
                    &choose,
                )
            });
        let built = build(&program(&main));
        built.assert_ends(status, &format!("{turns}{stdout}"));
        built.assert_ends_on_a_terminal(status, &format!("{steps}{on_a_terminal}"));
    }
}

/// AC-2. No program can make a release fail by itself, so `fail_close.c` makes
/// the close of `held.txt` report EIO. The run without it is the control.
#[test]
#[cfg(target_arch = "x86_64")]
fn a_failed_release_is_reported_and_the_last_bracket_runs() {
    for (body, released, failed) in [
        ("gives (1 : Int)", "ok", "release error"),
        ("fails", "body error", "both"),
        ("steps", "ok", "release error"),
        ("fails_late", "late\nbody error", "late\nboth"),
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
    let last = "(host_pure FullAccess Body (ResourceBodyOk Int Int (num o3)))".to_owned();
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
                    "match o{index} {{ Err _ ↦ host_pure FullAccess ExitCode (code ({failed} : Int)); \
                     Ok _ ↦ {rest} }}"
                );
                let bracket = buffer(size, "gives (1 : Int)");
                then("Out", "ExitCode", &bracket, &format!("o{index}"), &choose)
            });
        build(&program(&stopping)).assert_ends(status, stdout);
    }
}

/// The stack on which [`native_requests`] compiles: what `ken` gives its own compiler
/// (`CLI_ELABORATION_STACK_BYTES`), so that the rows meet the compiler as a user does. A
/// test's own thread has 2,048 KiB, which no user's compiler runs on.
///
/// Measured for `each_release_runs_before_what_follows_its_bracket` in an unoptimized build,
/// in steps of 8 KiB: it needs 2,016 KiB at 1b1bc29ce and 2,000 KiB at e63cf0dbe. 256 MiB is
/// 130 times as much. The stack is stated here, so `RUST_MIN_STACK` does not change it.
const COMPILER_STACK_BYTES: usize = 256 * 1024 * 1024;

/// What the native program asks of its host, in order: the text of a write, or
/// a name for the request. The interpreter asks the same, with the same answers.
fn native_requests(source: &str, files: &[&str]) -> Vec<String> {
    let requests = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("brackets-in-sequence".to_owned())
            .stack_size(COMPILER_STACK_BYTES)
            .spawn_scoped(scope, || requests_of_both_lanes(source, files))
            .expect("a thread with a stated stack starts")
            .join()
    });
    requests.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn requests_of_both_lanes(source: &str, files: &[&str]) -> Vec<String> {
    use ken_runtime::CanonicalRequestV1 as Request;
    use std::os::unix::ffi::OsStrExt;

    let directory = tempfile::tempdir().unwrap();
    for file in files {
        std::fs::write(directory.path().join(file), "held\n").unwrap();
    }
    let catalog = [Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let interpreted = ken_cli::run_program_effect_observation(
        source,
        ken_cli::SourceFormat::Ken,
        &catalog,
        &[],
        &[],
        directory.path().as_os_str().as_bytes(),
        &mut ken_interp::PosixHost::new_at(directory.path()),
    )
    .expect("the interpreter runs the program");
    let output = ken_cli::build_native_program_with_roots(
        source,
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

    native
        .effect_trace
        .iter()
        .map(|event| match &event.request {
            Request::ConsoleWrite { bytes, .. } => {
                String::from_utf8_lossy(bytes).trim_end().to_owned()
            }
            Request::ResourceRelease => "release".to_owned(),
            _ => "acquire".to_owned(),
        })
        .collect()
}

/// AC-2. Equal output does not show when a buffer was released, so this row
/// compares both ordered host-effect traces and pins the order in them.
#[test]
fn each_release_runs_before_what_follows_its_bracket() {
    let source = reported("says", ("Out", buffer("8", "fails"), "word"), "says");
    assert_eq!(
        native_requests(&source, &[]),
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

/// AC-2, for a file whose bracket settles in another function. Two brackets, since
/// a third needs more than the 64 nodes that this profile has.
#[test]
fn a_file_is_closed_after_the_steps_of_its_body_and_before_what_follows() {
    let (kind, bracket, word) = file("held.txt", "steps_twice");
    let last = then(
        "Unit",
        "ExitCode",
        "(say (word o2))",
        "_",
        &end_with("(num o2)"),
    );
    let last = then("Out", "ExitCode", &buffer("8", "steps_twice"), "o2", &last);
    let first = then(
        "Unit",
        "ExitCode",
        &format!("(say ({word} o1))"),
        "_",
        &last,
    );
    let source = program(&then(kind, "ExitCode", &bracket, "o1", &first));
    let each = ["acquire", "first", "body", "release", "ok"];
    let mut expected = [each; 2].concat();
    expected.push("end");
    assert_eq!(native_requests(&source, &["held.txt"]), expected);
}
