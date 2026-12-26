//! RT-NATIVE-TREE-MIRROR-MEMORY-GROWTH: what a function was built from is
//! computed once in a native program, however often a call runs that function.
//!
//! `keep` runs its predicate once for each element, and `copy` makes a list as
//! long as the one it is given. A predicate that reads one copy costs words in
//! step with the list. One that copies the list at each run costs its square.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §2). So are the bounds: they compare two
//! runs of one program and pin no count.
//!
//! **MEASURED:** exit status and output in both lanes; the invocation words that
//! a native run allocates, for a list and for one four times as long; the size
//! of two built programs. **CLAIMED:** a value bound outside a function, or given
//! to one that builds a function, is not computed again at each run. **GAP:** a
//! constructor whose field computes is still copied, and nothing is said about a
//! function that a declaration answers and that is not unfolded.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::RuntimeDeclarationKind;

const LISTS: &str = "program capabilities FS AFull

import Capability.Process.Exit (host_pure, host_bind, host_console)
import Capability.Console.Text (print_line)

fn keep (p : UInt8 → Bool) (xs : List UInt8) : Int =
  match xs {
    Nil ↦ (0 : Int);
    Cons x r ↦ match p x { True ↦ add_int (1 : Int) (keep p r); False ↦ keep p r }
  }

fn any (p : UInt8 → Bool) (xs : List UInt8) : Bool =
  match xs { Nil ↦ False; Cons x r ↦ match p x { True ↦ True; False ↦ any p r } }

fn copy (xs : List UInt8) : List UInt8 =
  match xs { Nil ↦ Nil UInt8; Cons x r ↦ Cons UInt8 x (copy r) }

fn count (xs : List UInt8) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ r ↦ add_int (1 : Int) (count r) }

fn first (xs : List UInt8) (x : UInt8) : Bool =
  match xs { Nil ↦ False; Cons y _ ↦ eq_int (uint8_to_int x) (uint8_to_int y) }

fn made (xs : List UInt8) : UInt8 → Bool = let c = copy xs in λx. first c x

fn leave (n : Int) : HostIO AFull ExitCode =
  host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc each (p : UInt8 → Bool) (xs : List UInt8) (n : Int) : HostIO AFull Int visits [FS, Console] =
  match xs {
    Nil ↦ host_pure AFull Int n;
    Cons x r ↦ match p x {
      True ↦ host_bind AFull Unit Int (host_console AFull Unit (print_line \"x\"))
        (λ_. each p r (add_int n (1 : Int)));
      False ↦ each p r n
    }
  }
";

/// `body` answers a `HostIO AFull ExitCode` over `xs`, the first argument.
fn over_first(body: &str) -> String {
    format!(
        "{LISTS}
proc work (xs : List UInt8) : HostIO AFull ExitCode visits [FS, Console] = {body}

proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [FS, Console] =
  match input {{ MkProcessInput arguments _ _ ↦ match arguments {{
    Nil ↦ leave (99 : Int);
    Cons names _ ↦ work (bytes_to_list names) }} }}
"
    )
}

/// A native build runs on a thread with this stack, whatever stack libtest or
/// `RUST_MIN_STACK` gives. Measured with `ken native-build` on every program of
/// this file, by lowering its worker's stack until one no longer built: all of
/// them build with 1,664 KiB in a build without optimization, and with 384 KiB
/// at level 2, as in CI. The larger number is the peak; 6,528 KiB of headroom
/// make 8 MiB. The size is a provision, not a claim about depth.
const BUILD_STACK_MEASURED_PEAK_BYTES: usize = 1_664 * 1024;
const BUILD_STACK_HEADROOM_BYTES: usize = 6_528 * 1024;
const BUILD_STACK_BYTES: usize = BUILD_STACK_MEASURED_PEAK_BYTES + BUILD_STACK_HEADROOM_BYTES;

struct Program {
    directory: tempfile::TempDir,
    source: PathBuf,
    built: ken_elaborator::compiler_driver::NativeProgramBuildOutput,
}

/// The interpreter's and the native program's answer, and the words that the
/// native run allocated.
struct Run {
    status: i32,
    stdout: String,
    words: u64,
}

impl Program {
    #[track_caller]
    fn new(text: &str) -> Self {
        // Under the workspace, so the program finds `catalog/packages` above it.
        let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = directory.path().join("program.ken");
        std::fs::write(&source, text).unwrap();
        std::fs::create_dir(directory.path().join("cwd")).unwrap();
        let mut profile = ken_runtime::boundary_resource_profile::starter_smoke_profile();
        for region in [&mut profile.invocation, &mut profile.persistent] {
            region.nodes = 65_536;
            region.words = 262_144;
            region.data_bytes = 1_048_576;
            region.native_int_limbs = 65_536;
        }
        let output = directory.path().join("artifact");
        let text = text.to_owned();
        let built = std::thread::Builder::new()
            .stack_size(BUILD_STACK_BYTES)
            .spawn(move || {
                ken_cli::build_native_program_with_roots(
                    &text,
                    ken_cli::SourceFormat::Ken,
                    &[catalog()],
                    "native-program",
                    output,
                    profile,
                )
            })
            .unwrap()
            .join()
            .unwrap()
            .unwrap_or_else(|refusal| panic!("native build: {refusal}"));
        Self {
            directory,
            source,
            built,
        }
    }

    /// Runs both lanes with one argument, which must agree.
    #[track_caller]
    fn run(&self, argument: &str) -> Run {
        let interpreted = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .args(["--", argument])
            .output()
            .unwrap();
        let (native, end) = ken_runtime::run_bound_process_effect_observation_with_region_end(
            &self.built.artifact,
            &ken_runtime::NativeEffectRunOptionsV1 {
                arguments: vec![argument.into()],
                environment: Vec::new(),
                cwd: self.directory.path().join("cwd"),
                plan_hash: self.built.plan_transport_hash,
            },
            &[],
        )
        .unwrap();
        assert_eq!(native.terminal_error, None, "{argument}: {native:?}");
        assert_eq!(
            (Some(native.exit_status), &native.stdout),
            (interpreted.status.code(), &interpreted.stdout),
            "{argument}: native, then interpreter"
        );
        Run {
            status: native.exit_status,
            stdout: String::from_utf8(native.stdout).unwrap(),
            words: end
                .expect("the run ended normally")
                .invocation
                .allocated()
                .words,
        }
    }
}

fn catalog() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

/// Every second element of the list is its first one.
fn letters(length: usize) -> String {
    "ab".repeat(length / 2)
}

/// Runs the program over 8 and over 32 elements, and answers how many times the
/// words of the first run the second one takes.
#[track_caller]
fn growth(text: &str, status: impl Fn(usize) -> usize, writes: bool) -> u64 {
    let program = Program::new(text);
    let [short, long] = [8, 32].map(|length| {
        let run = program.run(&letters(length));
        assert_eq!(run.status as usize, status(length), "{length} elements");
        let lines = if writes { status(length) } else { 0 };
        assert_eq!(run.stdout, "x\n".repeat(lines), "{length} elements");
        run.words
    });
    eprintln!("words: {short} for 8 elements, {long} for 32");
    long / short
}

/// Four times the list takes about four times the words, or, if each element
/// copies it, sixteen times.
const LINEAR: u64 = 8;

#[track_caller]
fn grows_with_the_list(body: &str, status: impl Fn(usize) -> usize, writes: bool) {
    let times = growth(&over_first(body), status, writes);
    assert!(times < LINEAR, "{body}: {times} times the words");
}

fn half(length: usize) -> usize {
    length / 2
}

#[test]
fn a_function_that_answers_a_predicate_over_a_bound_value() {
    grows_with_the_list("leave (keep (made xs) xs)", half, false);
}

#[test]
fn a_value_bound_by_the_caller() {
    grows_with_the_list(
        "let c = copy xs in leave (keep (λx. first c x) xs)",
        half,
        false,
    );
}

#[test]
fn a_function_given_its_first_argument_only() {
    grows_with_the_list("leave (keep (first (copy xs)) xs)", half, false);
}

#[test]
fn a_predicate_with_a_name() {
    grows_with_the_list("let p = made xs in leave (keep (λx. p x) xs)", half, false);
}

/// The inner predicate runs once for each run of the outer one.
#[test]
fn a_predicate_inside_a_predicate() {
    grows_with_the_list(
        "let p = made xs in leave (keep (λx. any p xs) xs)",
        |length| length,
        false,
    );
}

/// Each element writes a line, so the predicate runs between host operations.
#[test]
fn a_loop_that_performs() {
    grows_with_the_list(
        "let c = copy xs in host_bind AFull Int ExitCode (each (λx. first c x) xs (0 : Int)) (λn. leave n)",
        half,
        true,
    );
}

/// The program asks for a copy at each run here. The control shows that the
/// words of such a program are seen.
#[test]
fn control_a_predicate_that_copies_the_list_itself() {
    let text = over_first("leave (keep (λx. first (copy xs) x) xs)");
    let times = growth(&text, half, false);
    assert!(times > LINEAR, "{times} times the words");
}

/// The bodies that native code is made from.
fn prepared(text: &str) -> Vec<String> {
    use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
    let source = CompilerSource::new("src/main.ken", text).with_roots(vec![catalog()]);
    let prepared = prepare_native_program_sources("ken_program", vec![source]).unwrap();
    let declarations = &prepared.runtime_program().declarations;
    declarations
        .iter()
        .filter_map(|declaration| match &declaration.kind {
            RuntimeDeclarationKind::Transparent { body } => Some(format!("{body:?}")),
            _ => None,
        })
        .collect()
}

/// What follows a host operation runs once, so a value that is read once there
/// needs no binding.
#[test]
fn a_value_read_once_after_a_host_operation_is_not_kept() {
    let after = |read: &str| {
        format!(
            "host_bind AFull Unit ExitCode (host_console AFull Unit (print_line \"x\")) (λ_. leave (count {read}))"
        )
    };
    let bound = over_first(&format!("let c = copy xs in {}", after("c")));
    let written = over_first(&after("(copy xs)"));
    assert_eq!(prepared(&bound), prepared(&written));
}

/// The pattern of `split` splits the first field, so each arm is a function of
/// the second one, and both arms read it. A value that is given to such a match
/// is bound first, and is given to the arms after that.
const SPLIT: &str = "
data Split = MkSplit Bool Int

data Two = MkTwo Int Int

fn split (s : Split) : Int =
  match s {
    MkSplit True y ↦ add_int y (1 : Int);
    MkSplit False y ↦ add_int y (2 : Int)
  }

fn made_split (b : Bool) (c : Int) : Int → Int = λu. split (MkSplit b c)

fn both (g : Int → Int) : Int =
  match MkTwo (g (1 : Int)) (g (2 : Int)) { MkTwo p _ ↦ p }

fn twice (b : Bool) (c : Int) : Int = both (made_split b c)
";

/// `keep` over a predicate that reads `depth` nested calls, each written by
/// `call` from a condition and the calls inside it.
fn nested_calls(depth: usize, call: fn(&str, &str) -> String) -> String {
    let chain = (0..depth).fold("n".to_string(), |inner, i| {
        call(&format!("leq_int n ({} : Int)", i + 96), &inner)
    });
    let helpers = format!("{SPLIT}\nfn chain (n : Int) : Int = {chain}\n\nproc work ");
    over_first("leave (keep (λx. leq_int (chain (uint8_to_int x)) (114 : Int)) xs)")
        .replace("\nproc work ", &helpers)
}

/// Giving each arm its own copy doubles the program with each call.
#[track_caller]
fn grows_by_a_constant(call: fn(&str, &str) -> String) {
    let [four, eight] = [4, 8].map(|depth| {
        let program = Program::new(&nested_calls(depth, call));
        assert_eq!(program.run("abz").status, 2);
        let executable = program.directory.path().join("artifact/ken-starter");
        std::fs::metadata(executable).unwrap().len()
    });
    let growth = eight.saturating_sub(four);
    assert!(growth < 200_000, "four more calls take {growth} bytes");
}

#[test]
fn a_chain_of_nested_patterns_in_a_predicate_grows_by_a_constant() {
    grows_by_a_constant(|condition, inner| format!("split (MkSplit ({condition}) ({inner}))"));
}

/// The value stands in a function that is used twice. One use goes away, so the
/// function is put back where the other stands.
#[test]
fn a_chain_of_functions_used_twice_grows_by_a_constant() {
    grows_by_a_constant(|condition, inner| format!("twice ({condition}) ({inner})"));
}
