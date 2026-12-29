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
//! (`ken_elaborator::omega_erasure::kept_functions`). The refused program is a
//! transition sentinel.
//!
//! **MEASURED:** exit status and both outputs of `ken run` and of the native
//! program, the size of the program's object file, and the names of the prepared
//! program's declarations. **CLAIMED:** the size of a program grows by a call
//! where it calls such a function once more, and faults stay where the
//! interpreter has them. **GAP:** answers other than `Int` and `Bytes`; the
//! number at which a function counts as large.

#![cfg(target_os = "linux")]

use std::cell::OnceCell;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The processor time that a build may take. The builds of the long chains and
/// of the long source take 6 s at most.
const BUILD_SECONDS: libc::rlim_t = 120;

/// The stack for preparing a program in this process. In a debug build the chain
/// over a fold of a constant tree needs 2,302 KiB, because a call is tried while the
/// call around it is; every row passes on 2,600 KiB. This is six times that. The
/// compiler itself runs on 256 MiB.
const PREPARE_STACK_BYTES: usize = 16 * 1024 * 1024;

struct Program {
    directory: tempfile::TempDir,
    text: String,
    declarations: OnceCell<Vec<String>>,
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
        let (program, built) = Self::build(text);
        assert!(built.status.success(), "native build: {built:?}");
        program
    }

    fn build(text: String) -> (Self, Output) {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let program = Self {
            directory,
            text,
            declarations: OnceCell::new(),
        };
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
        (program, built)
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
        let declarations = self.declarations.get_or_init(|| self.prepare());
        assert!(
            declarations.iter().any(|name| name == "main"),
            "the symbols end in the function's name"
        );
        declarations.iter().any(|name| name == function)
    }

    /// The last part of the name of each declaration of the prepared program.
    fn prepare(&self) -> Vec<String> {
        use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
        let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
        let source =
            CompilerSource::new("src/main.ken", self.text.as_str()).with_roots(vec![catalog]);
        std::thread::Builder::new()
            .stack_size(PREPARE_STACK_BYTES)
            .spawn(|| {
                let prepared = prepare_native_program_sources("ken_program", vec![source]).unwrap();
                let last = |symbol: &str| symbol.rsplit("::").next().unwrap().to_string();
                let declarations = &prepared.runtime_program().declarations;
                declarations.iter().map(|d| last(&d.symbol)).collect()
            })
            .unwrap()
            .join()
            .expect("the program is prepared")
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
/// one below it where it is not. Its answer for `Fast` is `n + links + 1`, and 0
/// for `Slow`.
fn chain(links: usize) -> String {
    let mut functions = "\
data Mode = Fast | Slow
fn c0 (m : Mode) (n : Int) : Option Int = match m { Fast ↦ Some Int (add_int n (1 : Int)); Slow ↦ None Int }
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
    program.ends(&[("ab", Exit("", "", 5)), ("abcd", Exit("", "", 7))]);
}

/// `top` has 608 nodes here, with each name counted once. That is more than its
/// source accounts for, and its only call gives it a constant.
#[test]
fn a_chain_that_grows_past_its_source_is_written_out() {
    let program = Program::new(exits(&chain(3), "top Fast n"));
    assert!(!program.declares("top"));
    program.ends(&[("ab", Exit("", "", 6)), ("abcd", Exit("", "", 8))]);
}

/// With `m` unknown, `top` more than triples with each link, so the measurement has
/// to stop.
#[test]
fn a_long_chain_builds() {
    let program = Program::new(exits(&chain(20), "top Fast n"));
    // Only now: this prepares the program in the test's own process, which has
    // no limit.
    assert!(!program.declares("top"));
    program.ends(&[("ab", Exit("", "", 23)), ("abcd", Exit("", "", 25))]);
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
    program.ends(&[("ab", Exit("", "", 19)), ("abcd", Exit("", "", 15))]);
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

/// Small functions that each hold one match of a kind that native code may refuse
/// while what it matches on is not known.
const KINDS: &str = "\
data Vec : Nat → Type where { VNil : Vec Zero; VCons : (n : Nat) → Int → Vec n → Vec (Suc n) }
fn one (n : Int) : Vec (Suc Zero) =
  match leq_int n (4 : Int) { True ↦ VCons Zero n VNil; False ↦ VCons Zero (9 : Int) VNil }
fn first (v : Vec (Suc Zero)) : Int = match v { VCons _ x _ ↦ x }
data Style = Plain | Double
data Two = MkTwo Int Int
fn weight (s : Style) (n : Int) : Int → Int =
  match s { Plain ↦ (λx. add_int x n); Double ↦ (λx. mul_int x (2 : Int)) }
fn both (s : Style) (n : Int) : (x : Int) × Int =
  match s { Plain ↦ (n, (1 : Int)); Double ↦ (add_int n (1 : Int), (2 : Int)) }
data Rose = MkRose Int (List Rose)
fn tips (t : Rose) : Int = match t {
  MkRose k kids ↦ match kids {
    Nil ↦ k;
    Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
fn size (t : Rose) : Int = match t {
  MkRose _ kids ↦ match kids {
    Nil ↦ (1 : Int);
    Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
fn raised (d : Int) (t : Rose) : Int = match t {
  MkRose k kids ↦ match kids {
    Nil ↦ add_int k d;
    Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) } }
data Roses = MkRoses Rose Rose
data Held = MkHeld ((x : Int) × Int)
fn hold (b : Bool) (d : Int) : Held =
  match b { True ↦ MkHeld (d, (1 : Int)); False ↦ MkHeld ((2 : Int), d) }
fn within (h : Held) : Int = match h { MkHeld q ↦ add_int (q.1) (q.2) }
fn rose (n : Int) (k : Nat) : Rose = match k {
  Zero ↦ MkRose n (Nil Rose);
  Suc less ↦ MkRose n (Cons Rose (rose (add_int n (1 : Int)) less) (Nil Rose)) }
fn depth (n : Int) : Nat = match leq_int n (3 : Int) { True ↦ Suc Zero; False ↦ Zero }
";

/// A tree that is made while the program runs. `tips` answers `2 n + 1` for `n` up
/// to 3, and else `n`.
const TREE: &str = "(rose n (depth n))";

/// `KINDS`, and the functions `f0` to `f{links}`. For `n` = 2, `f0` answers
/// `special`, and each of the others adds what the one below it answers when it is
/// given `one` and 2, and when it is given `other` and 3, which is 18. For `n` = 4
/// each answers 28.
fn doubled(links: usize, parameter: &str, special: &str, [one, other]: [&str; 2]) -> String {
    (1..=links).fold(
        KINDS.to_string() + SUM + &chooses("f0", parameter, special),
        |functions, link| {
            let below = link - 1;
            functions
                + &chooses(
                    &format!("f{link}"),
                    parameter,
                    &format!("add_int (f{below} {one} n) (f{below} {other} (add_int n (1 : Int)))"),
                )
        },
    )
}

/// `ken run` ends with the status given for each argument, and the native build is
/// refused for `reason`. A transition sentinel: it goes when the program builds.
#[track_caller]
fn refused(text: String, reason: &str, rows: &[(&str, i32)]) {
    let (program, built) = Program::build(text);
    let error = String::from_utf8_lossy(&built.stderr);
    assert!(
        !built.status.success() && error.contains(reason),
        "{built:?}"
    );
    for (argument, status) in rows {
        let run = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(program.path("program.ken"))
            .args(["--", argument])
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(*status), "{argument:?}: {run:?}");
    }
}

#[track_caller]
fn keeps(program: &Program, links: std::ops::RangeInclusive<usize>) {
    for link in links {
        assert!(program.declares(&format!("f{link}")), "f{link}");
    }
}

/// A match may answer a type with an index, and be decided only while the program
/// runs. Written out at each call, these programs are refused as too large, or
/// their build does not end.
#[test]
fn a_chain_over_a_match_with_an_indexed_answer_is_kept() {
    let functions = doubled(8, "unused : Int", "first (one n)", ["n"; 2]);
    let program = Program::new(exits(&functions, "f8 n n"));
    keeps(&program, 0..=8);
    program.ends(&[("ab", Exit("", "", 146)), ("abcd", Exit("", "", 28))]);
}

/// Nor is it written out where a constant does decide that match: nothing in it
/// needs one.
#[test]
fn a_chain_whose_indexed_answer_a_constant_decides_is_kept() {
    let functions = doubled(4, "m : Int", "first (one m)", ["m"; 2]);
    let program = Program::new(exits(&functions, "f4 (3 : Int) n"));
    keeps(&program, 0..=4);
    program.ends(&[("ab", Exit("", "", 75)), ("abcd", Exit("", "", 28))]);
}

/// The same where the number is what a host operation answers.
#[test]
fn a_chain_given_what_the_host_answers_is_kept() {
    let functions = doubled(8, "unused : Int", "first (one n)", ["n"; 2]);
    let program = exits(&functions, "f8 n n")
        .replace(
            "import Capability.Process.Exit (host_pure)",
            "import Capability.Console.Text (print_line)\n\
             import Capability.Process.Exit (host_bind, host_console, host_pure)",
        )
        .replace("visits [FS]", "visits [FS, Console]")
        .replace(
            "host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (status (bytes_length text))))",
            "host_bind AFull Int ExitCode
          (host_bind AFull Unit Int (host_console AFull Unit (print_line \"x\"))
            (λ_. host_pure AFull Int (bytes_length text)))
          (λm. host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (status m))))",
        );
    let program = Program::new(program);
    keeps(&program, 0..=8);
    program.ends(&[("ab", Exit("x\n", "", 146)), ("abcd", Exit("x\n", "", 28))]);
}

/// A constructor or a flag that is known decides nothing here: the match is still
/// there after the call is written out.
#[test]
fn a_chain_given_a_constructor_around_values_of_the_run_is_kept() {
    let rebuilt = doubled(
        8,
        "p : Two",
        "match p { MkTwo a b ↦ first (one (sub_int b a)) }",
        ["(MkTwo n (add_int n n))", "(MkTwo (1 : Int) n)"],
    );
    let option = doubled(
        8,
        "p : Option Int",
        "match p { None ↦ (1 : Int); Some m ↦ first (one m) }",
        ["(Some Int n)", "(Some Int (add_int n (1 : Int)))"],
    );
    let flag = doubled(
        8,
        "s : Style",
        "match s { Plain ↦ first (one n); Double ↦ first (one (add_int n n)) }",
        ["Plain", "Double"],
    );
    for (functions, call, status) in [
        (rebuilt, "f8 (MkTwo n (add_int n n)) n", 146),
        (option, "f8 (Some Int n) n", 146),
        (flag, "f8 Double n", 146),
    ] {
        let program = Program::new(exits(&functions, call));
        keeps(&program, 0..=8);
        program.ends(&[("ab", Exit("", "", status)), ("abcd", Exit("", "", 28))]);
    }
}

/// Native code folds this tree though it is made while the program runs. A flag or
/// a node that is known leaves the fold where it is.
#[test]
fn a_chain_over_a_fold_is_kept() {
    let given = doubled(8, "t : Rose", "tips t", ["t"; 2]);
    let flag = doubled(
        8,
        "s : Style) (t : Rose",
        "match s { Plain ↦ tips t; Double ↦ add_int (tips t) n }",
        ["Plain t", "Double t"],
    );
    let grown = doubled(
        8,
        "t : Rose",
        "tips t",
        [
            "(MkRose n (Cons Rose t (Nil Rose)))",
            "(MkRose (2 : Int) (Cons Rose t (Nil Rose)))",
        ],
    );
    for (functions, call, status) in [
        (given, format!("f8 {TREE} n"), 149),
        (flag, format!("f8 Double {TREE} n"), 149),
        (grown, format!("f8 {TREE} n"), 165),
    ] {
        let program = Program::new(exits(&functions, &call));
        keeps(&program, 0..=8);
        program.ends(&[("ab", Exit("", "", status)), ("abcd", Exit("", "", 28))]);
    }
}

/// A measurement does not pay for an attempt that fails: a function above this
/// chain that hands it a constant flag three times is still kept.
#[test]
fn a_caller_of_a_chain_over_a_fold_is_kept() {
    let special = "match s { Plain ↦ tips t; Double ↦ add_int (tips t) n }";
    let mut functions = doubled(6, "s : Style) (t : Rose", special, ["s t"; 2]);
    let next = "(add_int n (1 : Int))";
    let above = format!(
        "add_int (f6 Plain t n) (add_int (f6 Plain t {next}) (f6 Plain t (add_int n (2 : Int))))"
    );
    functions += &chooses("g1", "t : Rose", &above);
    for link in 2..=8 {
        let below = link - 1;
        let special = format!("add_int (g{below} t n) (g{below} t {next})");
        functions += &chooses(&format!("g{link}"), "t : Rose", &special);
    }
    let program = Program::new(exits(
        &functions,
        &format!("mod_int (g8 {TREE} n) (200 : Int)"),
    ));
    keeps(&program, 0..=6);
    for link in 1..=8 {
        assert!(program.declares(&format!("g{link}")), "g{link}");
    }
    program.ends(&[("ab", Exit("", "", 85)), ("abcd", Exit("", "", 28))]);
}

/// The same with one function that is given 32 different constants. Its caller is
/// given one too, so that it is measured with the smaller number of steps.
#[test]
fn a_caller_that_gives_many_constants_is_kept() {
    let calls = (1..=32).fold("(0 : Int)".to_string(), |rest, i| {
        format!("add_int (f0 ({i} : Int) t n) ({rest})")
    });
    let functions = KINDS.to_string()
        + &chooses("f0", "m : Int) (t : Rose", "add_int (tips t) m")
        + &chooses("g1", "unused : Int) (t : Rose", &calls);
    let program = Program::new(exits(
        &functions,
        &format!("mod_int (g1 (1 : Int) {TREE} n) (200 : Int)"),
    ));
    assert!(program.declares("f0"));
    assert!(program.declares("g1"));
    program.ends(&[("ab", Exit("", "", 88)), ("abcd", Exit("", "", 28))]);
}

/// `f0` answers `special` for `n` = 2, and each of `links` functions above it adds
/// 1 to what the one below it answers for the same `s` and `n`.
fn handed_down(links: usize, special: &str) -> String {
    (1..=links).fold(
        KINDS.to_string() + SUM + &chooses("f0", "s : Style", special),
        |functions, link| {
            let special = format!("add_int (f{} s n) (1 : Int)", link - 1);
            functions + &chooses(&format!("f{link}"), "s : Style", &special)
        },
    )
}

const CHOSEN: &str = "sum (weight s n) (Suc (Suc Zero)) n";

/// Native code has no value for a chosen function or for a pair that a match
/// answers. These are written out through the whole chain.
#[test]
fn a_chain_whose_last_match_needs_its_constant_is_written_out() {
    let pair = "let p = both s n in add_int (p.1) (p.2)";
    for (special, status) in [(CHOSEN, 18), (pair, 13)] {
        let program = Program::new(exits(&handed_down(8, special), "f8 Double n"));
        assert!(!program.declares("f0"));
        assert!(!program.declares("f8"));
        program.ends(&[("ab", Exit("", "", status)), ("abcd", Exit("", "", 28))]);
    }
}

/// A function may hold both kinds. It is written out for the match that needs its
/// constant; the other one may stay. The first program takes 11,515 steps for one
/// call.
#[test]
fn a_function_with_two_kinds_of_match_is_written_out() {
    let indexed = doubled(
        5,
        "s : Style",
        &format!("add_int ({CHOSEN}) (first (one n))"),
        ["s"; 2],
    );
    let fold = doubled(
        2,
        "s : Style) (t : Rose",
        &format!("add_int ({CHOSEN}) (tips t)"),
        ["s t"; 2],
    );
    for (functions, call, status) in [
        (indexed, "f5 Double n".to_string(), 102),
        (fold, format!("f2 Double {TREE} n"), 51),
    ] {
        let program = Program::new(exits(&functions, &call));
        assert!(!program.declares("f0"));
        program.ends(&[("ab", Exit("", "", status)), ("abcd", Exit("", "", 28))]);
    }
}

/// The choice belongs to the call: with a tree that is known the function is
/// written out, and with one of the run it is called.
#[test]
fn a_function_is_written_out_at_one_call_and_called_at_another() {
    let functions = doubled(2, "t : Rose", "tips t", ["t"; 2]);
    let program = Program::new(exits(
        &functions,
        &format!("add_int (f2 (MkRose (3 : Int) (Nil Rose)) n) (f2 {TREE} n)"),
    ));
    keeps(&program, 0..=2);
    program.ends(&[("ab", Exit("", "", 80)), ("abcd", Exit("", "", 56))]);
}

/// The index of a match's answer may be a variable, its successor, a field, or the
/// value that is matched on; the answer may hold an indexed value inside, and the
/// value matched on may be indexed itself.
#[test]
fn a_function_with_any_indexed_answer_is_kept() {
    let small = "\
fn make (k : Nat) (n : Int) : Vec k =
  match k { Zero ↦ VNil; Suc r ↦ VCons r n (make r (add_int n (1 : Int))) }
fn total (k : Nat) (v : Vec k) : Int =
  match v { VNil ↦ (0 : Int); VCons m x rest ↦ add_int x (total m rest) }
fn choose (k : Nat) (v : Vec k) (w : Vec k) (n : Int) : Vec k =
  match leq_int n (4 : Int) { True ↦ v; False ↦ w }
fn grow (k : Nat) (v : Vec k) (n : Int) : Vec (Suc k) =
  match leq_int n (4 : Int) { True ↦ VCons k n v; False ↦ VCons k (7 : Int) v }
data Box = MkBox (Vec (Suc Zero)) Int
fn box (n : Int) : Box = match leq_int n (4 : Int) {
  True ↦ MkBox (one n) n; False ↦ MkBox (one (add_int n n)) (2 : Int) }
fn unbox (b : Box) : Int = match b { MkBox v m ↦ add_int m (first v) }
fn base (k : Nat) (n : Int) : Vec k =
  match k { Zero ↦ VNil; Suc r ↦ VCons r (add_int n n) (make r n) }
fn bump (k : Nat) (v : Vec k) (n : Int) : Vec k =
  match v { VNil ↦ VNil; VCons m x r ↦ VCons m (add_int x n) r }
";
    let rows = [
        (
            "variable",
            "total k (choose k (make k n) (make k (add_int n (5 : Int))) n)",
        ),
        ("successor", "total (Suc k) (grow k (make k n) n)"),
        (
            "field",
            "match k { Zero ↦ n; Suc j ↦ total (Suc j) (grow j (make j n) n) }",
        ),
        ("inside", "unbox (box n)"),
        ("matched", "total k (base k n)"),
        ("indexed", "total k (bump k (make k n) n)"),
    ];
    let mut functions = KINDS.to_string() + small;
    let mut status = "(0 : Int)".to_string();
    for (name, special) in rows {
        functions += &chooses(name, "k : Nat", special);
        status = format!("add_int ({name} (Suc (depth n)) n) ({status})");
    }
    let program = Program::new(exits(&functions, &status));
    for (name, _) in rows {
        assert!(program.declares(name), "{name}");
    }
    // Two terms of 2 + 3, one each of 2 + 2 + 3, 2 + 2, 4 + 2 and 4 + 3.
    program.ends(&[("ab", Exit("", "", 33)), ("abcd", Exit("", "", 168))]);
}

/// `heavy` folds a tree in a way that native code does not take while the program
/// runs. `STATED` is a tree for it, whose answer is 3.
const HEAVY: &str = "\
data Tree = Leaf Int | Node Int Tree (List Tree)
fn heavy (t : Tree) : Int = match t {
  Leaf k ↦ k;
  Node k one others ↦ match others {
    Nil ↦ (0 : Int);
    Cons _ rest ↦ add_int (heavy one) (add_int k (recursive result for rest)) } }
";
const STATED: &str = "(Node (1 : Int) (Leaf (2 : Int)) (Cons Tree (Leaf (3 : Int)) (Nil Tree)))";

/// Written out, `weighed` holds no fold. That the argument for its number holds
/// one of its own, or a call that stays, changes nothing.
#[test]
fn a_function_is_written_out_whatever_its_other_argument_holds() {
    let functions = KINDS.to_string()
        + HEAVY
        + &chooses("weighed", "t : Tree", "add_int n (heavy t)")
        + &chooses("counted", "t : Rose", "add_int n (tips t)");
    let own_fold = format!("weighed {STATED} (sub_int (tips {TREE}) (3 : Int))");
    let kept = format!("weighed {STATED} (sub_int (counted {TREE} n) (5 : Int))");
    let bound = format!(
        "let m : Int = sub_int (counted {TREE} n) (5 : Int) in \
         add_int (weighed {STATED} m) (weighed {STATED} n)"
    );
    for (status, two, four) in [(own_fold, 5, 4), (kept, 5, 214), (bound, 10, 242)] {
        let program = Program::new(exits(&functions, &status));
        assert!(!program.declares("weighed"));
        program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", four))]);
    }
}

/// The same function stays where no argument is a constant, and is written out
/// where one is, whichever it is: so it is the constant that takes it away, not the
/// function's size or form.
#[test]
fn a_constant_for_either_parameter_and_nothing_less_writes_a_function_out() {
    let folds = KINDS.to_string()
        + &chooses("f0", "a : Rose) (t : Rose", "add_int (tips a) (tips t)");
    let known = "(MkRose (7 : Int) (Nil Rose))";
    for (a, t, stays, two) in [
        (TREE, TREE, true, 10),
        (known, TREE, false, 12),
        (TREE, known, false, 12),
    ] {
        let program = Program::new(exits(&folds, &format!("f0 {a} {t} n")));
        assert_eq!(program.declares("f0"), stays, "f0 {a} {t}");
        program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", 28))]);
    }
}

/// A constant for one parameter is enough, though another keeps its fold. A flag
/// that chooses the tree, and a tree with numbers of the run in it, are constants
/// too as far as they are known.
#[test]
fn a_function_is_written_out_for_one_of_its_parameters() {
    let base = KINDS.to_string() + HEAVY;
    let both = base.clone() + &chooses("f0", "a : Tree) (t : Rose", "add_int (heavy a) (tips t)");
    let above = both.clone()
        + &chooses(
            "f1",
            "a : Tree) (t : Rose",
            "add_int (f0 a t n) (f0 a t (add_int n (1 : Int)))",
        );
    let picked = base.clone()
        + &chooses(
            "f0",
            "s : Style) (t : Rose",
            &format!(
                "add_int (heavy (match s {{ Plain ↦ {STATED}; Double ↦ Leaf (7 : Int) }})) (tips t)"
            ),
        );
    let armed = base
        + "fn tree (n : Int) : Tree = match leq_int n (3 : Int) { \
           True ↦ Leaf n; False ↦ Node n (Leaf n) (Nil Tree) }\n"
        + &chooses(
            "f0",
            "s : Style) (a : Tree",
            "match s { Plain ↦ heavy a; Double ↦ n }",
        );
    for (functions, status, two) in [
        (&both, format!("f0 {STATED} {TREE} n"), 8),
        (
            &both,
            "f0 (Node n (Leaf n) (Nil Tree)) (MkRose (tips (rose n (depth n))) (Nil Rose)) n"
                .to_string(),
            5,
        ),
        (&above, format!("f1 {STATED} {TREE} n"), 26),
        (&picked, format!("f0 Double {TREE} n"), 12),
        (&armed, "f0 Double (tree n) n".to_string(), 2),
    ] {
        let program = Program::new(exits(functions, &status));
        assert!(!program.declares("f0"), "{status}");
        program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", 28))]);
    }
}

/// The two trees are one argument, so the fold of the one that is made while the
/// program runs hides that the other is gone.
#[test]
fn a_constant_tree_beside_another_in_one_record_does_not_build() {
    let functions = KINDS.to_string()
        + HEAVY
        + "data Trees = MkTrees Tree Rose\n"
        + &chooses(
            "f0",
            "p : Trees",
            "match p { MkTrees a t ↦ add_int (heavy a) (tips t) }",
        );
    refused(
        exits(&functions, &format!("f0 (MkTrees {STATED} {TREE}) n")),
        "checked_computational_ih_outside_its_frame",
        &[("ab", 8), ("abcd", 28)],
    );
}

/// A constant tree through four links that each call the one below twice.
#[test]
fn a_chain_over_a_fold_of_a_constant_tree_is_written_out() {
    let functions = HEAVY.to_string() + &doubled(4, "t : Tree", "heavy t", ["t"; 2]);
    let program = Program::new(exits(&functions, &format!("f4 {STATED} n")));
    assert!(!program.declares("f0"));
    assert!(!program.declares("f4"));
    program.ends(&[("ab", Exit("", "", 75)), ("abcd", Exit("", "", 28))]);
}

/// The number only labels the tree, and its fold stays.
#[test]
fn a_chain_that_hands_a_number_to_a_fold_is_kept() {
    let functions = doubled(
        6,
        "m : Int",
        "tips (rose m (depth n))",
        ["(3 : Int)", "(4 : Int)"],
    );
    let program = Program::new(exits(&functions, "f6 (3 : Int) n"));
    keeps(&program, 0..=6);
    program.ends(&[("ab", Exit("", "", 115)), ("abcd", Exit("", "", 28))]);
}

/// `doubled`, called with `constants` for the parameters before `n`, keeps all its
/// functions, and answers `two` for `n` = 2.
#[track_caller]
fn stays(links: usize, parameter: &str, special: &str, given: &str, constants: &str, two: i32) {
    let functions = doubled(links, parameter, special, [given; 2]);
    let program = Program::new(exits(&functions, &format!("f{links} {constants} n")));
    keeps(&program, 0..=links);
    program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", 28))]);
}

/// The fold is over a tree made from two parameters. A constant for one of them leaves
/// the same fold over a tree of the other. Written out, the code would double with
/// each link.
#[test]
fn a_chain_over_a_fold_of_two_parameters_is_kept() {
    for (links, two) in [(4, 79), (6, 115)] {
        let special = "tips (rose m (depth n))";
        stays(links, "m : Int", special, "m", "(3 : Int)", two);
    }
}

/// The same where the constant is a flag that chooses the tree.
#[test]
fn a_chain_over_a_fold_of_a_chosen_tree_is_kept() {
    let special = "tips (match s { Plain ↦ rose n (depth n); \
                   Double ↦ rose (add_int n (1 : Int)) (depth n) })";
    stays(6, "s : Style", special, "s", "Double", 115);
    let special = "tips (match s { Plain ↦ rose n (depth n); Double ↦ rose m (depth n) })";
    let parameters = "s : Style) (m : Int";
    stays(4, parameters, special, "s m", "Plain (3 : Int)", 77);
}

/// The same where the match uses one more parameter: as an argument of the fold, or in
/// its arms, where the caller has another variable for it.
#[test]
fn a_chain_over_a_match_that_uses_a_parameter_beside_its_tree_is_kept() {
    let special = "raised n (match s { Plain ↦ rose n (depth n); Double ↦ MkRose n (Nil Rose) })";
    stays(6, "s : Style", special, "s", "Plain", 117);
    let special = "within (hold (match s { Plain ↦ leq_int n (3 : Int); \
                   Double ↦ leq_int n (4 : Int) }) d)";
    stays(2, "d : Int) (s : Style", special, "d s", "n Plain", 39);
}

/// One of two folds is gone here, and no parameter needs less than before: a flag
/// drops the fold with its arm, or one tree of a record is a constant. Native code
/// takes both folds, so that nothing is won.
#[test]
fn a_chain_that_loses_one_of_two_folds_is_kept() {
    let armed = doubled(
        6,
        "s : Style) (t : Rose",
        "match s { Plain ↦ tips t; Double ↦ size t }",
        ["s t"; 2],
    );
    let recorded = doubled(
        6,
        "p : Roses",
        "match p { MkRoses a b ↦ add_int (tips a) (size b) }",
        ["p"; 2],
    );
    for (functions, call, two) in [
        (armed, format!("f6 Plain {TREE} n"), 113),
        (
            recorded,
            format!("f6 (MkRoses (MkRose (3 : Int) (Nil Rose)) {TREE}) n"),
            113,
        ),
    ] {
        let program = Program::new(exits(&functions, &call));
        keeps(&program, 0..=6);
        program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", 28))]);
    }
}

/// `f0` answers `special` for `n` = 2. It is written out at `call`, which then answers
/// `two`.
#[track_caller]
fn goes(parameter: &str, special: &str, call: &str, two: i32) {
    let small = "\
fn left (t : Tree) : Int = match t { Leaf k ↦ k; Node k one _ ↦ add_int k (left one) }
fn grown (n : Int) (k : Nat) : Tree = match k {
  Zero ↦ Leaf n; Suc less ↦ Node n (grown n less) (Nil Tree) }
data Fu = Ab Int | Cd (Int → Int)
fn number (f : Fu) : Int = match f { Ab x ↦ x; Cd _ ↦ (4 : Int) }
";
    let functions = KINDS.to_string() + SUM + HEAVY + small + &chooses("f0", parameter, special);
    let program = Program::new(exits(&functions, call));
    assert!(!program.declares("f0"), "{special}");
    program.ends(&[("ab", Exit("", "", two)), ("abcd", Exit("", "", 28))]);
}

/// Native code refuses `heavy` over a tree of the run, and the flag decides it. The
/// other fold stays. It may look at the same parameters and at the same family, and
/// does not stand for the first.
#[test]
fn a_function_is_written_out_for_the_fold_that_is_gone() {
    let decided = format!("heavy (match s {{ Plain ↦ {STATED}; Double ↦ Leaf n }})");
    let same_parameters = format!(
        "tips (match s {{ Plain ↦ {TREE}; Double ↦ rose (add_int n (1 : Int)) (depth n) }})"
    );
    let same_family = "left (match s { Plain ↦ grown n (depth n); Double ↦ Leaf n })";
    for (other, two) in [
        (format!("tips {TREE}"), 8),
        (same_parameters, 8),
        (same_family.to_string(), 7),
    ] {
        let special = format!("add_int ({decided}) ({other})");
        goes("s : Style", &special, "f0 Plain n", two);
    }
}

/// The match that is gone may answer a function, beside another on the same family, or
/// go with its arm.
#[test]
fn a_function_is_written_out_for_a_chosen_function_or_a_dropped_arm() {
    let chosen = "add_int (sum (match (match s { Plain ↦ leq_int n (3 : Int); Double ↦ True }) { \
                  True ↦ (λx. add_int x n); False ↦ (λx. x) }) (Suc (Suc Zero)) n) \
                  (number (match leq_int n (2 : Int) { True ↦ Ab n; False ↦ Ab (2 : Int) }))";
    goes("s : Style", chosen, "f0 Double n", 11);
    let dropped =
        "match s { Plain ↦ heavy (grown m (depth n)); Double ↦ left (grown n (depth n)) }";
    let call = "f0 Double (add_int n n) n";
    goes("s : Style) (m : Int", dropped, call, 4);
}
