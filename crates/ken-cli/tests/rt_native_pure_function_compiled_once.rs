//! RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL: a large function on plain
//! data is compiled once in a native program, and each call of it is a call.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-PURE-FUNCTION-COMPILED-AT-EVERY-CALL.md`
//! for the size and for what is kept: no spec section states a compiler's cost.
//! `spec/40-runtime/42-evaluation.md` §2 for the faults, and
//! `spec/40-runtime/45-native-backend.md` §4 for the agreement of the lanes.
//!
//! **Promise classes.** That both lanes agree is a durable invariant, and so is
//! the bound on what one more call adds. Which functions have a declaration of
//! their own is a normative vector of the ruling: it changes only with the rule
//! (`ken_elaborator::omega_erasure::kept_functions`).
//!
//! **MEASURED:** exit status and both outputs of `ken run` and of the native
//! program, the size of the program's object file, and the names of the prepared
//! program's declarations. **CLAIMED:** the size of a program grows by a call
//! where it calls such a function once more, and faults stay where the
//! interpreter has them. **GAP:** answers other than `Int` and `Bytes`; the
//! number at which a function counts as large.

#![cfg(target_os = "linux")]

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The processor time that a build may take. The builds of the long chains and
/// of the long source take 6 s at most.
const BUILD_SECONDS: libc::rlim_t = 120;

struct Program {
    directory: tempfile::TempDir,
    text: String,
}

/// How a run ends.
enum End<'a> {
    /// Standard output, standard error and exit status.
    Exit(&'a str, &'a str, i32),
    /// The interpreter names the zero divisor; the native program traps.
    Fault,
}
use End::{Exit, Fault};

impl Program {
    /// Builds `text` natively.
    #[track_caller]
    fn new(text: String) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self { directory, text };
        std::fs::write(program.path("program.ken"), &program.text).unwrap();
        let mut build = Command::new(env!("CARGO_BIN_EXE_ken"));
        let limits = [(libc::RLIMIT_CPU, BUILD_SECONDS), (libc::RLIMIT_CORE, 0)];
        // SAFETY: `setrlimit` may be called between fork and exec.
        unsafe {
            build.pre_exec(move || {
                for (resource, limit) in limits {
                    let limit = libc::rlimit {
                        rlim_cur: limit,
                        rlim_max: limit,
                    };
                    if libc::setrlimit(resource, &limit) != 0 {
                        return Err(std::io::Error::last_os_error());
                    }
                }
                Ok(())
            });
        }
        let built = build
            .arg("native-build")
            .arg(program.path("program.ken"))
            .arg(program.path("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        assert!(built.status.success(), "native build: {built:?}");
        program
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// The octets of the object file that holds the program's own code.
    fn object_size(&self) -> u64 {
        std::fs::metadata(self.path("artifact/ken-entrypoint.o"))
            .unwrap()
            .len()
    }

    /// Whether the prepared program has a declaration for `function`.
    fn declares(&self, function: &str) -> bool {
        use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let source =
            CompilerSource::new("src/main.ken", self.text.as_str()).with_roots(vec![catalog]);
        let prepared = prepare_native_program_sources("ken_program", vec![source]).unwrap();
        let declarations = &prepared.runtime_program().declarations;
        let named = |name: &str| {
            let end = format!("::{name}");
            declarations
                .iter()
                .any(|declaration| declaration.symbol.ends_with(&end))
        };
        assert!(named("main"), "the symbols end in the function's name");
        named(function)
    }

    /// Both lanes end as stated for each argument.
    #[track_caller]
    fn ends(&self, rows: &[(&str, End)]) {
        for (argument, end) in rows {
            let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
            interpreter
                .arg("run")
                .arg(self.path("program.ken"))
                .arg("--");
            let native = Command::new(self.path("artifact/ken-starter"));
            for (lane, fault, mut command) in [
                ("ken run", (101, "div_int has zero divisor"), interpreter),
                ("native", (1, "ken native trap: "), native),
            ] {
                let run = command.arg(argument).output().unwrap();
                let written = String::from_utf8_lossy(&run.stdout);
                let error = String::from_utf8_lossy(&run.stderr);
                let holds = match end {
                    Exit(stdout, stderr, status) => {
                        written == *stdout && error == *stderr && run.status.code() == Some(*status)
                    }
                    Fault => run.status.code() == Some(fault.0) && error.contains(fault.1),
                };
                assert!(holds, "{lane}, {argument:?}: {run:?}");
            }
        }
    }
}

/// The first `arms` errors of `kind` ask `words` for their text. The error comes
/// from the length of the argument, after a bracket, as in `env`.
fn asks(arms: usize) -> String {
    let names = [
        "NotFound",
        "PermissionDenied",
        "CapabilityDenied",
        "BrokenPipe",
        "Interrupted",
        "AlreadyExists",
        "InvalidInput",
        "IsDirectory",
        "NotDirectory",
        "NotEmpty",
        "Unsupported",
        "Revoked",
    ];
    let numbers: String = names
        .iter()
        .enumerate()
        .map(|(i, name)| format!("IOError.{name} ↦ Some Int {}; ", i + 1))
        .collect();
    let kinds: String = names
        .iter()
        .enumerate()
        .map(|(i, name)| match i < arms {
            true => format!("IOError.{name} ↦ Bad (words cause); "),
            false => format!("IOError.{name} ↦ Good; "),
        })
        .collect();
    format!(
        r#"program capabilities FS AFull, RootExecution Allow

import Capability.Console.Text (write)

import Capability.Process.Exit (host_bind, host_console, host_pure)

import Capability.System.Resource (ResourceBodyResult, ResourceBodyOk, ResourceBracketResult, withBuffer)

data Kind = Good | Bad Bytes

proc put (to : ConsoleStream) (text : Bytes) : HostIO AFull (Result IOError Unit) visits [FS, Console] =
  host_console AFull (Result IOError Unit) (write to text)

fn number (e : IOError) : Option Int =
  match e {{ {numbers}IOError.Other n ↦ Some Int n }}

fn table (n : Int) : Bytes =
  match leq_int n (1 : Int) {{
    True ↦ b"one";
    False ↦ match leq_int n (4 : Int) {{ True ↦ b"up to four"; False ↦ b"more" }}
  }}

fn words (e : IOError) : Bytes = match number e {{ Some n ↦ table n; None ↦ b"none" }}

fn kind (cause : IOError) : Kind = match cause {{ {kinds}IOError.Other _ ↦ Good }}

fn cause_of (path : Bytes) : IOError =
  match eq_int (bytes_length path) (1 : Int) {{
    True ↦ IOError.NotFound;
    False ↦ match eq_int (bytes_length path) (2 : Int) {{
      True ↦ IOError.PermissionDenied;
      False ↦ match eq_int (bytes_length path) (5 : Int) {{
        True ↦ IOError.Interrupted;
        False ↦ IOError.Other (bytes_length path)
      }}
    }}
  }}

proc attempt (path : Bytes) : HostIO AFull Kind visits [FS, Console] =
  host_bind AFull (Result ResourceError (ResourceBracketResult Unit Unit)) Kind
    (withBuffer AFull Unit Unit (8 : Int) (λ_. host_bind AFull (Result IOError Unit) (ResourceBodyResult Unit Unit) (put ConsoleStream.Stdout path) (λ_. host_pure AFull (ResourceBodyResult Unit Unit) (ResourceBodyOk Unit Unit MkUnit))))
    (λo. host_pure AFull Kind (match o {{ Ok _ ↦ kind (cause_of path); Err _ ↦ Good }}))

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ host_pure AFull ExitCode ExitCode.Success;
    Cons path _ ↦ host_bind AFull Kind ExitCode (attempt path) (λk. match k {{
      Good ↦ host_pure AFull ExitCode ExitCode.Success;
      Bad reason ↦ host_bind AFull (Result IOError Unit) ExitCode (put ConsoleStream.Stderr reason) (λ_. host_pure AFull ExitCode (ExitCode.Failure (1 : UInt8)))
    }})
  }} }}
"#
    )
}

/// More than one more call takes: 1,954 octets were measured. A copy of `words`
/// takes 100 times that.
const CALL: u64 = 5_000;

#[test]
fn one_more_arm_that_asks_for_a_text_adds_a_call() {
    let mut last = None;
    for arms in 1..=5 {
        let program = Program::new(asks(arms));
        let asked = |needed: usize, text: &'static str| match arms >= needed {
            true => (text, 1),
            false => ("", 0),
        };
        let (second, fifth) = (asked(2, "up to four"), asked(5, "more"));
        program.ends(&[
            ("a", Exit("a", "one", 1)),
            ("ab", Exit("ab", second.0, second.1)),
            ("abcde", Exit("abcde", fifth.0, fifth.1)),
            ("abc", Exit("abc", "", 0)),
        ]);
        let size = program.object_size();
        if let Some(last) = last {
            let step = size.saturating_sub(last);
            assert!(step < CALL, "arm {arms} adds {step} octets");
        }
        last = Some(size);
    }
}

/// A function of `parameters` that compares its parameter `n` seven times and
/// answers `answer(i)` in the arm of number `i`.
fn ladder(head: &str, answer: impl Fn(usize) -> String) -> String {
    let arms = (0..7).rev().fold(answer(7), |rest, i| {
        format!(
            "match leq_int n ({i} : Int) {{ True ↦ {}; False ↦ {rest} }}",
            answer(i)
        )
    });
    format!("fn {head} = {arms}\n")
}

/// The program exits with `status`, over the length `n` of its argument.
fn exits(functions: &str, status: &str) -> String {
    format!(
        "program capabilities FS AFull

import Capability.Process.Exit (host_pure)

{functions}
fn status (n : Int) : Int = {status}

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure AFull ExitCode ExitCode.Success;
      Cons text _ ↦
        host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (status (bytes_length text))))
    }}
  }}
"
    )
}

fn share() -> String {
    ladder("share (n : Int) (d : Int) : Int", |i| {
        format!("add_int (div_int ({} : Int) d) ({i} : Int)", 60 + i)
    })
}

#[test]
fn a_fault_inside_a_kept_function() {
    let program = Program::new(exits(&share(), "share n (sub_int n (3 : Int))"));
    assert!(program.declares("share"));
    program.ends(&[
        ("abcd", Exit("", "", 68)),
        ("abcde", Exit("", "", 37)),
        ("abc", Fault),
    ]);
}

#[test]
fn a_faulting_argument_that_a_kept_function_does_not_use() {
    let weigh = ladder("weigh (n : Int) (unused : Int) : Int", |i| {
        format!("add_int (add_int n ({} : Int)) ({i} : Int)", 20 + i)
    });
    let program = Program::new(exits(
        &weigh,
        "weigh n (div_int (6 : Int) (sub_int n (3 : Int)))",
    ));
    assert!(program.declares("weigh"));
    program.ends(&[
        ("ab", Exit("", "", 26)),
        ("abcd", Exit("", "", 32)),
        ("abc", Fault),
    ]);
}

#[test]
fn a_kept_function_that_faults_under_a_branch_not_taken() {
    let program = Program::new(exits(
        &share(),
        "match leq_int n (2 : Int) { True ↦ share (4 : Int) (sub_int n (2 : Int)); \
         False ↦ share (2 : Int) (5 : Int) }",
    ));
    assert!(program.declares("share"));
    program.ends(&[("abc", Exit("", "", 14)), ("ab", Fault)]);
}

fn weigh() -> String {
    ladder("weigh (n : Int) : Int", |i| {
        format!("add_int (add_int n ({} : Int)) ({i} : Int)", 20 + i)
    })
}

/// A function counts by what is left of it when the kept functions below it are
/// calls.
#[test]
fn a_thin_wrapper_of_a_kept_function_is_written_out() {
    let thin = "fn thin (n : Int) : Int = add_int (weigh n) (1 : Int)\n";
    let program = Program::new(exits(
        &(weigh() + thin),
        "add_int (thin n) (thin (2 : Int))",
    ));
    assert!(program.declares("weigh"));
    assert!(!program.declares("thin"));
    program.ends(&[("ab", Exit("", "", 54)), ("abcd", Exit("", "", 60))]);
}

#[test]
fn a_large_caller_of_a_kept_function_is_kept() {
    let caller = ladder("caller (n : Int) : Int", |i| {
        format!("add_int (weigh ({i} : Int)) n")
    });
    let program = Program::new(exits(&(weigh() + &caller), "caller n"));
    assert!(program.declares("weigh"));
    assert!(program.declares("caller"));
    program.ends(&[("ab", Exit("", "", 28)), ("abcd", Exit("", "", 36))]);
}

/// Adds what `each` answers for `n` and the numbers that follow it.
const SUM: &str = "fn sum (each : Int → Int) (steps : Nat) (n : Int) : Int = \
     match steps { Zero ↦ (0 : Int); \
     Suc fewer ↦ add_int (each n) (sum each fewer (add_int n (1 : Int))) }\n";

/// Native code has no value for a function that it only calls.
#[test]
fn a_large_function_given_to_another_is_written_out() {
    let program = Program::new(exits(&(weigh() + SUM), "sum weigh (Suc (Suc Zero)) n"));
    assert!(!program.declares("weigh"));
    program.ends(&[("a", Exit("", "", 49)), ("abc", Exit("", "", 61))]);
}

/// Nor has it one for a function that still waits for an argument.
#[test]
fn a_large_function_given_with_one_of_two_arguments_is_written_out() {
    let weigh = ladder("weigh (n : Int) (more : Int) : Int", |i| {
        format!("add_int (add_int n ({} : Int)) more", 20 + i)
    });
    let program = Program::new(exits(&(weigh + SUM), "sum (weigh n) (Suc (Suc Zero)) n"));
    assert!(!program.declares("weigh"));
    program.ends(&[("a", Exit("", "", 47)), ("abc", Exit("", "", 59))]);
}

#[test]
fn a_large_function_that_takes_a_function_is_written_out() {
    let apply = ladder("apply (each : Int → Int) (n : Int) : Int", |i| {
        format!("add_int (each (add_int n ({} : Int))) ({i} : Int)", 20 + i)
    });
    let program = Program::new(exits(&apply, "apply (λm. mul_int m (2 : Int)) n"));
    assert!(!program.declares("apply"));
    program.ends(&[("ab", Exit("", "", 50)), ("abc", Exit("", "", 55))]);
}

#[test]
fn a_large_function_that_answers_an_option_is_written_out() {
    let find = ladder("find (n : Int) : Option Int", |i| match i % 2 {
        0 => format!(
            "Some Int (add_int (add_int n ({} : Int)) ({i} : Int))",
            20 + i
        ),
        _ => "None Int".to_string(),
    });
    let program = Program::new(exits(
        &find,
        "match find n { Some found ↦ found; None ↦ (9 : Int) }",
    ));
    assert!(!program.declares("find"));
    program.ends(&[("ab", Exit("", "", 26)), ("abc", Exit("", "", 9))]);
}

#[test]
fn a_small_function_is_written_out() {
    let next = "fn next (n : Int) : Int = add_int n (1 : Int)\n";
    let program = Program::new(exits(next, "add_int (next n) (next (next n))"));
    assert!(!program.declares("next"));
    program.ends(&[("ab", Exit("", "", 7))]);
}

/// A large function of `parameters` that answers `special` for `n` = 2 and for
/// `n` = 4 a number of its own.
fn chooses(name: &str, parameters: &str, special: &str) -> String {
    ladder(
        &format!("{name} ({parameters}) (n : Int) : Int"),
        |i| match i {
            2 => special.to_string(),
            _ => format!("add_int (mul_int n ({} : Int)) ({i} : Int)", i + 2),
        },
    )
}

/// Native code has no value for what a match in these functions answers while
/// `s` is not known. Written out where `s` is a constant, they build. `applied`
/// and `nested` apply the chosen function at once, which needs no value of it, and
/// every match in them answers a number: they are kept.
#[test]
fn a_large_function_whose_match_answers_no_plain_data_is_written_out() {
    let small = "\
data Style = Plain | Double
fn weight (s : Style) : Int → Int = match s { Plain ↦ (λx. x); Double ↦ (λx. add_int x x) }
fn found (s : Style) : Option (Int → Int) =
  match s { Plain ↦ None (Int → Int); Double ↦ Some (Int → Int) (λx. add_int x x) }
fn Item (s : Style) : Type = match s { Plain ↦ Int; Double ↦ Bytes }
fn item (s : Style) (n : Int) : Item s = match s { Plain ↦ n; Double ↦ b\"abc\" }
fn width (s : Style) : Item s → Int =
  match s { Plain ↦ (λx. x); Double ↦ (λx. bytes_length x) }
fn both (s : Style) (n : Int) : (x : Int) × Int =
  match s { Plain ↦ (n, (1 : Int)); Double ↦ (add_int n (1 : Int), (2 : Int)) }
data Kind = One Int | Two Int Int
fn kind (n : Int) : Option Kind = match leq_int n (3 : Int) {
  True ↦ Some Kind (Two n (2 : Int));
  False ↦ match leq_int n (5 : Int) { True ↦ None Kind; False ↦ Some Kind (One n) } }
";
    let written_out = [
        ("function", "sum (weight s) (Suc (Suc Zero)) n"),
        ("handed_on", "function s n"),
        (
            "option",
            "match found s { None ↦ (1 : Int); Some each ↦ sum each (Suc (Suc Zero)) n }",
        ),
        ("dependent", "width s (item s n)"),
        ("pair", "let p = both s n in add_int (p.1) (p.2)"),
    ];
    let mut functions = SUM.to_string() + small;
    let mut status = "add_int (applied Double n) (nested Double n)".to_string();
    for (name, special) in written_out {
        functions += &chooses(name, "s : Style", special);
        status = format!("add_int ({name} Double n) ({status})");
    }
    functions += &chooses("applied", "s : Style", "weight s n");
    functions += &chooses(
        "nested",
        "s : Style",
        "match kind n { None ↦ (5 : Int); Some k ↦ match k { One a ↦ weight s a; \
         Two a b ↦ add_int b (sum (λx. weight s x) (Suc (Suc Zero)) a) } }",
    );
    let program = Program::new(exits(&functions, &status));
    for (name, _) in written_out {
        assert!(!program.declares(name), "{name}");
    }
    assert!(program.declares("applied"));
    assert!(program.declares("nested"));
    // 10 + 10 + 10 + 3 + 5 + 4 + 12, and seven times 28.
    program.ends(&[("ab", Exit("", "", 54)), ("abcd", Exit("", "", 196))]);
}

/// Native code does not take every fold over a tree that is made while the
/// program runs.
#[test]
fn a_large_function_that_folds_a_tree_is_written_out() {
    let small = "\
data Tree = Leaf Int | Node Int Tree (List Tree)
data Bush = Tip Int | Fork (List Bush)
fn heavy (t : Tree) : Int = match t {
  Leaf k ↦ k;
  Node k first others ↦ match others {
    Nil ↦ (0 : Int);
    Cons _ rest ↦ add_int (heavy first) (add_int k (recursive result for rest)) } }
fn tips (t : Bush) : Int = match t {
  Tip k ↦ k;
  Fork kids ↦ match kids {
    Nil ↦ (0 : Int);
    Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
";
    let functions = small.to_string()
        + &chooses("weighed", "t : Tree", "add_int n (heavy t)")
        + &chooses("counted", "t : Bush", "add_int n (tips t)");
    let tree = "(Node (1 : Int) (Leaf (2 : Int)) (Cons Tree (Leaf (3 : Int)) (Nil Tree)))";
    let bush = "(Fork (Cons Bush (Tip (2 : Int)) (Cons Bush (Tip (3 : Int)) (Nil Bush))))";
    let program = Program::new(exits(
        &functions,
        &format!("add_int (weighed {tree} n) (counted {bush} n)"),
    ));
    assert!(!program.declares("weighed"));
    assert!(!program.declares("counted"));
    // 2 + 3 and 2 + 5, and twice 28.
    program.ends(&[("ab", Exit("", "", 12)), ("abcd", Exit("", "", 56))]);
}

/// Native code has no value for a `Float`, so none may be left in a call.
#[test]
fn a_large_function_that_takes_a_float_is_written_out() {
    let functions = "const half : Float = 1.5\n".to_string()
        + &chooses("weighed", "unused : Float", "n")
        + &chooses("narrow", "unused : Float32", "n");
    let program = Program::new(exits(
        &functions,
        "add_int (weighed (1.5 : Float) n) (add_int (weighed half n) (narrow 1.5f32 n))",
    ));
    assert!(!program.declares("weighed"));
    assert!(!program.declares("narrow"));
    program.ends(&[("ab", Exit("", "", 6)), ("abcd", Exit("", "", 84))]);
}

/// `links` functions that hand `m` down, and `top`, which turns the last answer
/// into a number. Each link is one line where `m` is known, and three times the
/// one below it where it is not. Its answer for `Fast` is `n + links`, and 0 for
/// `Slow`.
fn chain(links: usize) -> String {
    let mut functions = "\
data Mode = Fast | Slow
fn c0 (m : Mode) (n : Int) : Option Int = match m { Fast ↦ Some Int n; Slow ↦ None Int }
"
    .to_string();
    for link in 1..=links {
        let below = link - 1;
        functions += &format!(
            "fn c{link} (m : Mode) (n : Int) : Option Int = match m {{ \
             Fast ↦ c{below} m (add_int n (1 : Int)); \
             Slow ↦ match leq_int n ({link} : Int) {{ \
             True ↦ c{below} m (add_int n (2 : Int)); False ↦ c{below} m n }} }}\n"
        );
    }
    functions
        + &format!(
            "fn top (m : Mode) (n : Int) : Int = \
             match c{links} m n {{ None ↦ (0 : Int); Some x ↦ x }}\n"
        )
}

/// The control of the rows below: a chain that stays small is kept.
#[test]
fn a_short_chain_that_hands_a_constant_down_is_kept() {
    let program = Program::new(exits(&chain(2), "top Fast n"));
    assert!(program.declares("top"));
    program.ends(&[("ab", Exit("", "", 4)), ("abcd", Exit("", "", 6))]);
}

/// `top` has 652 nodes here, more than its source accounts for, and its only call
/// gives it a constant.
#[test]
fn a_chain_that_grows_past_its_source_is_written_out() {
    let program = Program::new(exits(&chain(3), "top Fast n"));
    assert!(!program.declares("top"));
    program.ends(&[("ab", Exit("", "", 5)), ("abcd", Exit("", "", 7))]);
}

/// With `m` unknown, `top` more than triples with each link, so the measurement has
/// to stop.
#[test]
fn a_long_chain_builds() {
    let program = Program::new(exits(&chain(20), "top Fast n"));
    // Only now: this prepares the program in the test's own process, which has
    // no limit.
    assert!(!program.declares("top"));
    program.ends(&[("ab", Exit("", "", 22)), ("abcd", Exit("", "", 24))]);
}

/// The other constant takes the arm with two calls in every link.
#[test]
fn a_chain_with_two_calls_in_each_link_builds() {
    let program = Program::new(exits(&chain(8), "add_int (top Slow n) (7 : Int)"));
    program.ends(&[("ab", Exit("", "", 7)), ("abcdefghi", Exit("", "", 7))]);
}

/// The same chain with one more call, which gives `top` a value of the run. That
/// call is as large as `top` itself, so keeping `top` costs no more.
#[test]
fn a_chain_that_is_also_given_a_value_of_the_run_is_kept() {
    let mode = "\
fn mode (n : Int) : Mode = match leq_int n (3 : Int) { True ↦ Fast; False ↦ Slow }
";
    let program = Program::new(exits(
        &(chain(3) + mode),
        "add_int (add_int (top Fast n) (top (mode n) n)) (7 : Int)",
    ));
    assert!(program.declares("top"));
    program.ends(&[("ab", Exit("", "", 17)), ("abcd", Exit("", "", 14))]);
}

/// Its source accounts for its 767 nodes. Each call gives it a constant, so that
/// the limit on nodes holds for it.
#[test]
fn a_function_with_a_long_source_is_kept() {
    let long = (0..40).rev().fold("add_int n d".to_string(), |rest, i| {
        format!(
            "match eq_int n ({i} : Int) {{ \
             True ↦ add_int (mul_int n ({} : Int)) (add_int n ({} : Int)); False ↦ {rest} }}",
            i % 5 + 2,
            i % 7
        )
    });
    let program = Program::new(exits(
        &format!("fn long (n : Int) (d : Int) : Int = {long}\n"),
        "add_int (long n (3 : Int)) (long (2 : Int) n)",
    ));
    assert!(program.declares("long"));
    program.ends(&[("ab", Exit("", "", 24)), ("abcdefgh", Exit("", "", 61))]);
}
