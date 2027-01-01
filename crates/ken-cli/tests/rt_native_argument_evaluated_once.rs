//! LANG-NATIVE-ARGUMENT-EVALUATED-ONCE: an argument that still computes, and
//! that its function uses more than once, is compiled and run once in a native
//! program, as it is in the interpreter.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §2). Each status is a normative
//! compatibility vector, read off the program. The size bounds are durable: they
//! bound the growth from one call to the next, not the size of a program.
//!
//! **MEASURED:** exit statuses, how often a literal that only `as_box` contains
//! stands in the prepared `main`, and the growth of the built program.
//! **CLAIMED:** a repeated argument is not copied. **GAP:** a repeated argument
//! whose value is a function or a host computation is still copied, and a value
//! bound under a function's parameter runs once per call of that function.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::{RuntimeDeclarationKind, RuntimeValue};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    fn new(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        Self { directory, source }
    }

    fn executable(&self) -> PathBuf {
        self.directory.path().join("artifact/ken-starter")
    }

    /// The first refusal, or nothing if the program builds.
    fn build(&self) -> Result<(), String> {
        let output = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("native-build")
            .arg(&self.source)
            .arg(self.directory.path().join("artifact"))
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
            .output()
            .unwrap();
        match output.status.success() {
            true => Ok(()),
            false => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
        }
    }

    fn size(&self) -> u64 {
        std::fs::metadata(self.executable()).unwrap().len()
    }

    #[track_caller]
    fn interpreter_answers(&self, argument: &str, status: i32) {
        let run = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .args(["--", argument])
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(status), "{argument}: interpreter");
    }

    /// As `both_answer`, for any number of arguments.
    #[track_caller]
    fn exits(&self, answers: &[(&[&str], i32)]) {
        for (arguments, status) in answers {
            let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
            interpreter.arg("run").arg(&self.source).arg("--");
            for (lane, mut command) in [
                ("interpreter", interpreter),
                ("native", Command::new(self.executable())),
            ] {
                let run = command.args(*arguments).output().unwrap();
                assert_eq!(run.status.code(), Some(*status), "{arguments:?}: {lane}");
            }
        }
    }

    #[track_caller]
    fn both_answer(&self, answers: &[(&str, i32)]) {
        for (argument, status) in answers {
            self.interpreter_answers(argument, *status);
            let run = Command::new(self.executable())
                .arg(argument)
                .output()
                .unwrap();
            assert_eq!(run.status.code(), Some(*status), "{argument}: native");
        }
    }
}

#[track_caller]
fn built(text: &str, answers: &[(&str, i32)]) -> Program {
    let program = Program::new(text);
    program
        .build()
        .unwrap_or_else(|refusal| panic!("native build: {refusal}"));
    program.both_answer(answers);
    program
}

/// The status is `status`, over the first argument `x`.
fn boxes(status: &str) -> String {
    format!(
        "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)

data Box = MkBox Int

fn walk (xs : List UInt8) (acc : Int) : Int =
  match xs {{
    Nil ↦ acc;
    Cons c rest ↦
      match leq_int (uint8_to_int c) (57 : Int) {{
        True ↦ walk rest (add_int acc (1 : Int));
        False ↦ walk rest acc
      }}
  }}

fn first (b : Box) : Int =
  match b {{ MkBox n ↦ match leq_int n (5 : Int) {{ True ↦ (1 : Int); False ↦ (2 : Int) }} }}

fn second (b : Box) : Int =
  match b {{ MkBox n ↦ match leq_int n (70 : Int) {{ True ↦ (3 : Int); False ↦ (4 : Int) }} }}

fn third (b : Box) : Int = match b {{ MkBox n ↦ n }}

fn thrice (b : Box) : Int = add_int (first b) (add_int (second b) (third b))

fn both (b : Box) : Box =
  match leq_int (first b) (1 : Int) {{
    True ↦ MkBox (add_int (second b) (1 : Int));
    False ↦ MkBox (add_int (third b) (2 : Int))
  }}

fn as_box (input : Bytes) : Box =
  match bytes_to_list input {{
    Nil ↦ MkBox (0 : Int);
    Cons c rest ↦
      match leq_int (uint8_to_int c) ({ONLY_IN_AS_BOX} : Int) {{
        True ↦ MkBox (walk rest (20 : Int));
        False ↦ MkBox (walk rest (1 : Int))
      }}
  }}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons x _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw ({status})))
    }}
  }}
"
    )
}

const ONLY_IN_AS_BOX: i64 = 45;

/// Copies of the body of `as_box` in the prepared `main`.
fn copies_of_as_box(text: &str) -> usize {
    use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let source = CompilerSource::new("src/main.ken", text).with_roots(vec![catalog]);
    let literal = format!("{:?}", RuntimeValue::Int(ONLY_IN_AS_BOX.into()));
    let prepared = prepare_native_program_sources("ken_program", vec![source]).unwrap();
    prepared
        .runtime_program()
        .declarations
        .iter()
        .map(|declaration| match &declaration.kind {
            RuntimeDeclarationKind::Transparent { body } => {
                format!("{body:?}").matches(&literal).count()
            }
            _ => 0,
        })
        .sum()
}

/// The first text is the control: it uses the argument once.
#[test]
fn an_argument_used_three_times_is_compiled_once() {
    for (status, answers) in [
        ("third (as_box x)", [("9a7", 2), ("-a7", 21), ("zz", 1)]),
        ("thrice (as_box x)", [("9a7", 6), ("-a7", 26), ("zz", 5)]),
    ] {
        let text = boxes(status);
        assert_eq!(copies_of_as_box(&text), 1, "{status}");
        built(&text, &answers);
    }
}

/// `third (both (… (as_box x)))`, with `depth` calls of `both`, each of which
/// uses its argument in three places.
fn chain(depth: usize) -> String {
    boxes(&format!(
        "third {}as_box x{}",
        "(both ".repeat(depth) + "(",
        ")".repeat(depth + 1)
    ))
}

/// Copying the argument makes each call about three times as large as the last.
#[test]
fn a_chain_of_calls_grows_by_a_constant() {
    let two = built(&chain(2), &[("9a7", 4), ("-a7", 25), ("zz", 4)]);
    let four = built(&chain(4), &[("9a7", 4), ("-a7", 29), ("zz", 4)]);
    let growth = four.size().saturating_sub(two.size());
    assert!(growth < 2 * CALL, "two more calls take {growth} bytes");
}

/// More than one call of `both` or `left` takes.
const CALL: u64 = 100_000;

/// `left` uses its first argument twice in a function that `filter` calls.
/// Nothing may stand in front of a function in native code, so the bound value
/// stands before the call of `filter`.
fn nest(depth: usize) -> String {
    format!(
        "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)
import Data.Collections.Derived (filter)

fn count (xs : List Bytes) : Int = match xs {{ Nil ↦ 0; Cons a r ↦ add_int 1 (count r) }}

fn near (lim : Int) (e : Bytes) : Bool =
  match eq_int (bytes_length e) lim {{
    True ↦ True;
    False ↦ eq_int (add_int 1 (bytes_length e)) lim
  }}

fn left (lim : Int) (xs : List Bytes) : Int = add_int 1 (count (filter Bytes (near lim) xs))

fn work (xs : List Bytes) : Int = {}count xs{}

{}",
        "(left ".repeat(depth) + "(",
        ")".to_string() + &" xs)".repeat(depth),
        main("work arguments"),
    )
}

fn main(status: &str) -> String {
    format!(
        "proc main (input : ProcessInput) (_caps : ProgramCaps ReadOnly) : HostIO ReadOnly ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦
      host_pure ReadOnly ExitCode (ExitCode.Failure (int_to_uint8_raw ({status})))
  }}
"
    )
}

#[test]
fn a_chain_of_functions_grows_by_a_constant() {
    let one = built(&nest(1), &[("a", 2)]);
    let three = built(&nest(3), &[("a", 2)]);
    let five = built(&nest(5), &[("a", 2)]);
    for (more, less) in [(&three, &one), (&five, &three)] {
        let growth = more.size().saturating_sub(less.size());
        assert!(growth < 2 * CALL, "two more calls take {growth} bytes");
    }
}

/// `split (MkSplit b (split (…)))`, with `depth` calls of `split`. Its pattern
/// splits the first field, so each arm is a function of the second one and is
/// given it before the program is erased.
fn splits(depth: usize) -> String {
    let work = (0..depth).fold("n".to_string(), |inner, i| {
        format!("split (MkSplit (leq_int n ({} : Int)) ({inner}))", i + 2)
    });
    format!(
        "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)

data Split = MkSplit Bool Int

fn split (s : Split) : Int =
  match s {{
    MkSplit True y ↦ add_int y (1 : Int);
    MkSplit False y ↦ add_int y (2 : Int)
  }}

fn work (n : Int) : Int = {work}

fn first_length (xs : List Bytes) : Int = match xs {{ Nil ↦ 0; Cons a _ ↦ bytes_length a }}

{}",
        main("work (first_length arguments)"),
    )
}

/// Giving each arm its own copy doubles the program with each call.
#[test]
fn a_chain_of_nested_patterns_grows_by_a_constant() {
    let two = built(&splits(2), &[("a", 3), ("abcde", 9)]);
    let six = built(&splits(6), &[("a", 7), ("abcde", 14)]);
    let growth = six.size().saturating_sub(two.size());
    assert!(growth < 2 * CALL, "four more calls take {growth} bytes");
}

/// `spend` binds `size xs`, and the type of its third argument names the bound
/// value where the argument spells it out. A term in that scope has a type only
/// if both are known to be the same, and the normalizer asserts that it has one.
/// The last value is a match that is given its argument inside its arms, a form
/// that the kernel does not take for the one the type spells.
#[test]
fn a_type_may_name_a_bound_value_or_spell_it_out() {
    let size = "(size xs)";
    let half = "(half (MkSplit (leq_int (size xs) (1 : Int)) (size xs)))";
    for (value, spelled, answers) in [
        (size, true, [("a", 14), ("ab", 81)]),
        (size, false, [("a", 14), ("ab", 81)]),
        (half, true, [("a", 42), ("ab", 26)]),
    ] {
        let (parameter, argument, tag) = match spelled {
            true => (" (a : Tag n)", format!(" (mark {value} (3 : Int))"), "a"),
            false => ("", String::new(), "(mark n (3 : Int))"),
        };
        let text = format!(
            "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)

data Tag (n : Int) : Type where {{ MkTag : Int → Tag n }}

fn mark (n : Int) (x : Int) : Tag n = MkTag n x

fn weight (n : Int) (a : Tag n) : Int = match a {{ MkTag x ↦ x }}

data Split = MkSplit Bool Int

fn half (s : Split) : Int =
  match s {{ MkSplit True y ↦ add_int y (1 : Int); MkSplit False _ ↦ (1 : Int) }}

{SIZE_AND_TIMES}
fn pick (n : Int) (a : Tag n) (m : Int) : Int → Int =
  λx. add_int x (add_int (mul_int m m) (weight n a))

fn spend (xs : List UInt8) (n : Int){parameter} : Int =
  add_int n (times xs (pick n {tag} (mul_int n (3 : Int))) (1 : Int))

fn work (xs : List UInt8) : Int = spend xs {value}{argument}

{}",
            main(FIRST_ARGUMENT)
        );
        built(&text, &answers);
    }
}

/// `mark` answers a `Tag (two …)` where `weight` takes a `Tag pair`. The two are
/// one type only after the recursive `two` is unfolded, which the normalizer
/// does for types and not for terms that run. It asserts that the call has one.
#[test]
fn a_type_is_compared_with_recursive_functions_unfolded() {
    let text = format!(
        "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)

data Tag (n : Int) : Type where {{ MkTag : Int → Tag n }}

fn mark (n : Int) (x : Int) : Tag n = MkTag n x

fn two (n : Nat) : Int = match n {{ Zero ↦ (2 : Int); Suc m ↦ two m }}

const pair : Int = (2 : Int)

{SIZE_AND_TIMES}
fn weight (xs : List UInt8) (a : Tag pair) (n : Int) : Int =
  match xs {{
    Nil ↦ match a {{ MkTag x ↦ add_int x n }};
    Cons _ r ↦ weight r a (add_int n (1 : Int))
  }}

fn work (xs : List UInt8) : Int = weight xs (mark (two (Suc Zero)) (size xs)) (size xs)

{}",
        main(FIRST_ARGUMENT)
    );
    built(&text, &[("a", 3), ("ab", 6), ("abc", 9)]);
}

/// The arm that `choose` takes does not read its argument, so the argument is
/// not bound and leaves no code: the program is the one that never names it. A
/// second program takes the arm that reads it twice, and is larger.
#[test]
fn an_argument_the_chosen_arm_does_not_read_leaves_no_code() {
    let program = |work: &str| {
        format!(
            "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)

{SIZE_AND_TIMES}
fn walk (xs : List UInt8) (acc : Int) : Int =
  match xs {{ Nil ↦ acc; Cons _ r ↦ walk r (add_int acc (size r)) }}

fn choose (b : Bool) (v : Int) : Int =
  match b {{ True ↦ mul_int v (add_int v (1 : Int)); False ↦ (7 : Int) }}

fn work (xs : List UInt8) : Int = {work}

{}",
            main(FIRST_ARGUMENT)
        )
    };
    let unread = built(
        &program("choose False (walk xs (size xs))"),
        &[("a", 7), ("abc", 7)],
    );
    let unnamed = built(&program("(7 : Int)"), &[("a", 7)]);
    let read = built(
        &program("choose True (walk xs (size xs))"),
        &[("a", 2), ("abc", 42)],
    );
    assert_eq!(unread.size(), unnamed.size());
    assert!(read.size() > unnamed.size());
}

const SIZE_AND_TIMES: &str = "fn size (xs : List UInt8) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int (1 : Int) (size r) }

fn times (k : List UInt8) (g : Int → Int) (acc : Int) : Int =
  match k { Nil ↦ acc; Cons _ r ↦ times r g (g acc) }
";

const FIRST_ARGUMENT: &str =
    "match arguments { Nil ↦ (9 : Int); Cons first _ ↦ work (bytes_to_list first) }";

/// `times` does not call its function where the first argument has length 1. A
/// value that can fault still faults there. The second program is the control:
/// its value cannot fault.
#[test]
fn a_value_that_can_fault_faults_though_its_function_is_never_called() {
    let text = |value: &str| {
        format!(
            "program capabilities FS ReadOnly
import Capability.Process.Exit (host_pure)

{SIZE_AND_TIMES}
fn pick (m : Int) : Int → Int = λx. add_int x (add_int m m)

fn work (xs : List UInt8) : Int =
  times (match xs {{ Nil ↦ Nil UInt8; Cons _ r ↦ r }})
    (pick ({value} (sub_int (size xs) (1 : Int)))) (7 : Int)

{}",
            main(FIRST_ARGUMENT)
        )
    };
    let faults = built(&text("div_int (12 : Int)"), &[("aaa", 31)]);
    faults.interpreter_answers("a", 101);
    let run = Command::new(faults.executable()).arg("a").output().unwrap();
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("ken native trap"),
        "{:?}: {stderr}",
        run.status
    );
    built(&text("mul_int (3 : Int)"), &[("a", 7), ("aaa", 31)]);
}

/// A buffer and a number in a pair, from a list that a recursive function
/// builds. `work` writes two octets at an offset that it takes from the pair's
/// number, and the status is ten times that offset plus two. The code after the
/// write reads the offset, which is bound before it.
fn pairs(work: &str) -> String {
    format!(
        "program capabilities FS FullAccess
import Capability.Process.Exit (host_bind, host_pure)
import Capability.System.Buffer (BufferHandle, thaw, buffer_span_length)
import Capability.System.Resource
  (ResourceBodyResult, ResourceBodyErr, ResourceBracketResult, ResourceBracketOk,
    ResourceBracketBodyError, withBuffer)

fn held (xs : List Bytes) (b : BufferHandle) (k : Int) : List (Pair BufferHandle Int) =
  match xs {{
    Nil ↦ Nil (Pair BufferHandle Int);
    Cons _ r ↦
      Cons (Pair BufferHandle Int) (mk_pair BufferHandle Int b k) (held r b (add_int k (1 : Int)))
  }}

fn clip (k : Int) : Int = match leq_int k (3 : Int) {{ True ↦ k; False ↦ (9 : Int) }}

fn number (p : Pair BufferHandle Int) : Int = pair_snd BufferHandle Int p

fn end_with (code : UInt8) : HostIO FullAccess (ResourceBodyResult UInt8 Unit) =
  host_pure FullAccess (ResourceBodyResult UInt8 Unit) (ResourceBodyErr UInt8 Unit code)

proc put (p : Pair BufferHandle Int) (at : Int)
  : HostIO FullAccess (ResourceBodyResult UInt8 Unit) visits [FS] =
  host_bind FullAccess (Result ResourceError BufferSpan) (ResourceBodyResult UInt8 Unit)
    (thaw FullAccess (pair_fst BufferHandle Int p) at (bytes_encode \"hi\"))
    (λanswer. match answer {{
      Err _ ↦ end_with (99 : UInt8);
      Ok span ↦
        end_with (int_to_uint8_raw (add_int (buffer_span_length span) (mul_int at (10 : Int))))
    }})

proc body (xs : List Bytes) (buffer : BufferHandle)
  : HostIO FullAccess (ResourceBodyResult UInt8 Unit) visits [FS] =
  match held xs buffer (2 : Int) {{ Nil ↦ end_with (11 : UInt8); Cons p rest ↦ {work} }}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_bind FullAccess (Result ResourceError (ResourceBracketResult UInt8 Unit)) ExitCode
      (withBuffer FullAccess UInt8 Unit (16 : Int) (body arguments))
      (λanswer. match answer {{
        Ok (ResourceBracketBodyError code) ↦ host_pure FullAccess ExitCode (ExitCode.Failure code);
        Ok _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (61 : UInt8));
        Err _ ↦ host_pure FullAccess ExitCode (ExitCode.Failure (62 : UInt8))
      }})
  }}
"
    )
}

/// A `let` that holds a field of a pair, or a match with one in an arm, has a
/// source for the code after a host call. Without the rule such a value is
/// copied there and needs none. The program takes the number itself, a match on
/// it with the number in one arm, and a match with a number in each arm.
#[test]
fn a_bound_field_is_read_after_a_host_call() {
    for (work, one, two) in [
        ("put p (number p)", 22, 22),
        ("put p (clip (number p))", 22, 22),
        (
            "match rest { Nil ↦ put p (clip (number p)); Cons q _ ↦ put p (clip (add_int (number q) (1 : Int))) }",
            22,
            92,
        ),
        ("put p (match rest { Nil ↦ number p; Cons q _ ↦ number q })", 22, 32),
    ] {
        let program = Program::new(&pairs(work));
        program.build().unwrap_or_else(|refusal| panic!("{work}: {refusal}"));
        program.exits(&[(&[], 11), (&["x"], one), (&["x", "y"], two)]);
    }
}
