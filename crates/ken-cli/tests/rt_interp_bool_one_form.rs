//! RT-INTERP-BOOL-ONE-FORM: a `Bool` that a comparison computed is the value
//! `True` or `False`, also where a type depends on it.
//!
//! In each program `step` learns the answer of a comparison from a `match`, and
//! casts a value along the equation between the two. The cast compares the
//! computed `Bool` with the written one, so a program in which they are two
//! values stops with an open hole.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// Locally a `ken run` took 2 to 4 s, checking included, and a native build 5 to
// 12 s. The limit leaves room for a shared CI runner.
const LIMIT: Duration = Duration::from_secs(120);

const RESOURCE_PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096},"persistent":{"nodes":4096,"words":16384,"data_bytes":65536,"native_int_limbs":4096}}"#;

const HEADER: &str = "program capabilities FS APartial

import Capability.Process.Exit (host_pure)
";

/// `main` exits with `work` of its first argument's length and one.
const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps APartial)
  : HostIO APartial ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match arguments {
        Nil ↦ host_pure APartial ExitCode (ExitCode.Failure 255);
        Cons first _ ↦
          host_pure APartial ExitCode
            (ExitCode.Failure (int_to_uint8_raw (work (bytes_length first) (1 : Int))))
      }
  }
";

/// The exit code and standard error of `command`.
fn finish(command: &mut Command, directory: &Path) -> (Option<i32>, String) {
    let errors = directory.join("stderr");
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&errors).unwrap())
        .spawn()
        .unwrap();
    let started = Instant::now();
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        if started.elapsed() > LIMIT {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{command:?} took more than {LIMIT:?}");
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    (code, std::fs::read_to_string(&errors).unwrap())
}

/// Run a program with an argument of one octet and with one of two, in both
/// lanes. `equal` and `unequal` are the exit codes they must give.
fn answers(declarations: &str, equal: i32, unequal: i32) {
    // Inside the checkout, so that the program finds the catalog.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let directory = directory.path();
    let source = directory.join("program.ken");
    std::fs::write(&source, format!("{HEADER}{declarations}{MAIN}")).unwrap();
    let ken = || Command::new(env!("CARGO_BIN_EXE_ken"));
    let expected = [
        ("x", (Some(equal), String::new())),
        ("xx", (Some(unequal), String::new())),
    ];
    for (argument, passed) in &expected {
        let got = finish(
            ken().arg("run").arg(&source).args(["--", argument]),
            directory,
        );
        assert_eq!(&got, passed, "ken run, {argument}");
    }
    let profile = directory.join("profile.json");
    std::fs::write(&profile, RESOURCE_PROFILE).unwrap();
    let artifact: PathBuf = directory.join("native");
    let (code, errors) = finish(
        ken()
            .arg("native-build")
            .args([&source, &artifact, &profile]),
        directory,
    );
    assert_eq!(code, Some(0), "{errors}");
    for (argument, passed) in &expected {
        let mut program = Command::new(artifact.join("ken-starter"));
        let got = finish(program.arg(argument), directory);
        assert_eq!(&got, passed, "native, {argument}");
    }
}

// Promise class of the rows below: durable invariant (spec 42 section 3.3 and
// 41 section 5). MEASURED: the answer of a program that casts along the
// equation between a comparison and the constructor that a match found.
// CLAIMED: the computed and the written `Bool` are one value in `ken run`, as
// they are natively. GAP: the two integer comparisons; the float ones are
// pinned at the primitive in `ken-interp`.

/// The answer `True` is cast from the comparison to the written constructor.
fn true_branch(comparison: &str) -> String {
    format!(
        "
data T : Bool → Type where {{ MkT : (b : Bool) → T b }}
fn use_true (t : T True) : Int = match t {{ MkT _ ↦ (7 : Int) }}
fn pick (b : Bool) : Bool = match b {{ True ↦ True; False ↦ False }}
fn step (n : Int) (m : Int) (b : Bool) : Equal Bool ({comparison}) b → Int =
  match b {{
    True ↦ λe. use_true (J (λx _. T x) (MkT ({comparison})) e);
    False ↦ λe. (3 : Int)
  }}
fn work (n : Int) (m : Int) : Int = step n m ({comparison}) Refl
"
    )
}

#[test]
fn an_index_computed_by_eq_int_is_the_written_true() {
    answers(&true_branch("eq_int n m"), 7, 3);
}

#[test]
fn an_index_computed_by_leq_int_is_the_written_true() {
    answers(&true_branch("leq_int n m"), 7, 3);
}

/// The control: here a match makes the index, so it was a constructor before.
#[test]
fn an_index_made_by_a_match_is_the_written_true() {
    answers(&true_branch("pick (eq_int n m)"), 7, 3);
}

#[test]
fn a_computed_index_is_the_written_false() {
    answers(
        "
data T : Bool → Type where { MkT : (b : Bool) → T b }
fn use_false (t : T False) : Int = match t { MkT _ ↦ (5 : Int) }
fn step (n : Int) (m : Int) (b : Bool) : Equal Bool (eq_int n m) b → Int =
  match b {
    False ↦ λe. use_false (J (λx _. T x) (MkT (eq_int n m)) e);
    True ↦ λe. (3 : Int)
  }
fn work (n : Int) (m : Int) : Int = step n m (eq_int n m) Refl
",
        3,
        5,
    );
}

#[test]
fn a_computed_bool_is_read_back_after_the_cast() {
    answers(
        "
data T : Bool → Type where { MkT : (b : Bool) → T b }
fn read_it (b : Bool) (t : T b) : Int =
  match t { MkT c ↦ match c { True ↦ (7 : Int); False ↦ (4 : Int) } }
fn step (n : Int) (m : Int) (b : Bool) : Equal Bool (eq_int n m) b → Int =
  match b {
    True ↦ λe. read_it True (J (λx _. T x) (MkT (eq_int n m)) e);
    False ↦ λe. read_it False (J (λx _. T x) (MkT (eq_int n m)) e)
  }
fn work (n : Int) (m : Int) : Int = step n m (eq_int n m) Refl
",
        7,
        4,
    );
}

#[test]
fn a_computed_bool_inside_another_constructor_is_the_written_one() {
    answers(
        "
data Box = MkBox Bool
data T : Box → Type where { MkT : (b : Box) → T b }
fn use_true (t : T (MkBox True)) : Int = match t { MkT _ ↦ (7 : Int) }
fn step (n : Int) (m : Int) (b : Bool) : Equal Bool (eq_int n m) b → Int =
  match b {
    True ↦ λe. use_true (J (λx _. T (MkBox x)) (MkT (MkBox (eq_int n m))) e);
    False ↦ λe. (3 : Int)
  }
fn work (n : Int) (m : Int) : Int = step n m (eq_int n m) Refl
",
        7,
        3,
    );
}
