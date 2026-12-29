//! RT-NATIVE-TREE-MIRROR-MEMORY-GROWTH,
//! LANG-NATIVE-LET-VALUE-AROUND-A-FUNCTION-REPEATED,
//! LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED and
//! RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE: what a function was built from is
//! computed once in a native program, however often a call runs that function. So
//! are the fields of a constructor or a pair that the function reads.
//!
//! `keep` runs its predicate once for each element, and `copy` makes a list as
//! long as the one it is given. A predicate that reads one copy costs words in
//! step with the list. One that copies the list at each run costs its square.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §2). So are the bounds: they compare two
//! runs of one program and pin no count. So is the number of times a `let` in
//! front of a function, or a field, is computed: it is worked out from three
//! programs, not pinned as words.
//!
//! **MEASURED:** exit status and output in both lanes; the invocation words that
//! a native run allocates, for a list and for one four times as long; the size
//! of two built programs; the prepared bodies of two programs. **CLAIMED:** a
//! value bound outside a function, in front of it, or given to one that builds a
//! function, or standing in a field of a constructor or a pair, is not computed
//! again at each run, and it still faults where the function never runs. **GAP:**
//! three kinds of field are still computed at each use, and the rows show only
//! that such a program builds and is right: data that holds a function and is
//! chosen while the program runs, data that holds a proof and is made by a call,
//! and those of a value with more than 64 fields that compute. Nothing is said about
//! a function that a declaration answers and that is not unfolded.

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
/// `RUST_MIN_STACK` gives. Measured with `ken native-build`, built without
/// optimization, by lowering its worker's stack until a program no longer built:
/// 200 names in front of a value need 18,944 KiB, about 91 KiB for each name, and
/// 70 need 7,168 KiB. A list of 100 elements that compute needs 6,656 KiB, and five
/// lists of 15 need 4,736 KiB. All others build with 1,664 KiB. The largest number
/// is the peak; 46,592 KiB of headroom make 64 MiB. The size is a provision, not a
/// claim about depth: the command itself gives 256 MiB.
const BUILD_STACK_MEASURED_PEAK_BYTES: usize = 18_944 * 1024;
const BUILD_STACK_HEADROOM_BYTES: usize = 46_592 * 1024;
const BUILD_STACK_BYTES: usize = BUILD_STACK_MEASURED_PEAK_BYTES + BUILD_STACK_HEADROOM_BYTES;

fn on_build_stack<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let thread = std::thread::Builder::new().stack_size(BUILD_STACK_BYTES);
    thread.spawn(work).unwrap().join().unwrap()
}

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
        let built = on_build_stack(move || {
            ken_cli::build_native_program_with_roots(
                &text,
                ken_cli::SourceFormat::Ken,
                &[catalog()],
                "native-program",
                output,
                profile,
            )
        })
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
    on_build_stack(move || {
        let prepared = prepare_native_program_sources("ken_program", vec![source]).unwrap();
        let declarations = &prepared.runtime_program().declarations;
        let bodies = declarations
            .iter()
            .filter_map(|declaration| match &declaration.kind {
                RuntimeDeclarationKind::Transparent { body } => Some(format!("{body:?}")),
                _ => None,
            });
        bodies.collect()
    })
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

/// The value stands in front of the function, inside the call's argument.
const IN_FRONT: &str = "leave (keep (let c = copy xs in λx. first c x) xs)";

/// Native code is made from the same bodies as if the program bound the value
/// before the call, so it is computed there, for a list of any length.
#[test]
fn a_value_in_front_of_a_function_is_bound_before_the_call() {
    let before = "leave (let c = copy xs in keep (λx. first c x) xs)";
    assert_eq!(
        prepared(&over_first(IN_FRONT)),
        prepared(&over_first(before))
    );
}

/// The function is the second argument here, and the first one gives its type:
/// a part of it for `keep_any`, all of it for `held_any`. Native code cannot
/// call a function of such a type yet, so `held_any` is prepared only.
#[test]
fn a_value_in_front_of_a_function_whose_type_another_argument_gives() {
    let over_any = |call: &str| {
        let functions = "
fn keep_any (a : Type) (p : a → Bool) (xs : List a) : Int =
  match xs {
    Nil ↦ (0 : Int);
    Cons x r ↦ match p x { True ↦ add_int (1 : Int) (keep_any a p r); False ↦ keep_any a p r }
  }

fn held_any (a : Type) (held : a) (run : a → UInt8 → Bool) (xs : List UInt8) : Int =
  match xs {
    Nil ↦ (0 : Int);
    Cons x r ↦ match run held x { True ↦ uint8_to_int x; False ↦ held_any a held run r }
  }

proc work ";
        prepared(&over_first(call).replace("\nproc work ", functions))
    };
    let calls = [
        ("keep_any UInt8", "xs"),
        ("held_any (UInt8 → Bool)", "(λp. λx. p x) xs"),
    ];
    for (call, rest) in calls {
        let in_front = format!("leave ({call} (let c = copy xs in λx. first c x) {rest})");
        let before = format!("leave (let c = copy xs in {call} (λx. first c x) {rest})");
        assert_eq!(over_any(&in_front), over_any(&before), "{in_front}");
    }
}

#[test]
fn a_value_in_front_of_a_function() {
    grows_with_the_list(IN_FRONT, half, false);
}

/// The value in front is a function too, built from a copy.
#[test]
fn a_function_in_front_of_a_function() {
    grows_with_the_list(
        "leave (keep (let p = first (copy xs) in λx. p x) xs)",
        half,
        false,
    );
}

#[test]
fn a_value_in_front_of_a_function_given_to_a_loop_that_performs() {
    grows_with_the_list(
        "host_bind AFull Int ExitCode (each (let c = copy xs in λx. first c x) xs (0 : Int)) (λn. leave n)",
        half,
        true,
    );
}

#[test]
fn a_value_in_front_of_a_function_in_a_constructor_field() {
    let text = over_fields("leave (keep_held (Hold (let c = copy xs in λx. first c x)) xs)");
    let times = growth(&text, half, false);
    assert!(times < LINEAR, "{times} times the words");
}

/// For a list of one element and of 80, `text` computes its copy of the list once.
/// `keep` runs the predicate once for each element, so the words of one copy are
/// those that a predicate with a copy of its own takes more than one without,
/// divided by the length.
#[track_caller]
fn copies_the_list_once(texts: &[String]) {
    let [without, own] = [
        "leave (keep (λx. first xs x) xs)",
        "leave (keep (λx. first (copy xs) x) xs)",
    ]
    .map(|body| Program::new(&over_first(body)));
    let programs: Vec<Program> = texts.iter().map(|text| Program::new(text)).collect();
    for list in ["a".to_string(), letters(80)] {
        let words = |program: &Program| {
            let run = program.run(&list);
            assert_eq!(run.status as usize, list.len().div_ceil(2));
            run.words
        };
        let (none, each, length) = (words(&without), words(&own), list.len() as u64);
        assert!(each > none, "the words show a copy: {none}, {each}");
        assert_eq!((each - none) % length, 0, "{none}, {each}");
        let copy = (each - none) / length;
        for (program, text) in programs.iter().zip(texts) {
            let work = text.rsplit_once("proc work").unwrap().1;
            let more = words(program) - none;
            eprintln!("{length} elements: {more} words, one copy takes {copy}");
            assert!(
                (copy..2 * copy).contains(&more),
                "{length} elements: {more} words, one copy takes {copy}: {work}"
            );
        }
    }
}

#[test]
fn a_value_in_front_of_a_function_runs_once_for_one_element_and_for_80() {
    copies_the_list_once(&[over_first(IN_FRONT)]);
}

/// Types that hold a list or a predicate, and functions that read it back.
fn over_fields(body: &str) -> String {
    let fields = "
data Held = Hold (UInt8 → Bool)

data Vouched : Type where { MkVouched : (k : List UInt8) → Equal (List UInt8) k k → Vouched }

fn keep_held (h : Held) (xs : List UInt8) : Int = match h { Hold p ↦ keep p xs }

fn held (h : Held) : UInt8 → Bool = match h { Hold p ↦ p }

fn held_in (o : Option Held) (x : UInt8) : Bool =
  match o { None ↦ False; Some h ↦ held h x }

fn chosen (xs : List UInt8) : Held =
  match xs { Nil ↦ Hold (λx. True); Cons _ _ ↦ Hold (first xs) }

fn vouch (k : List UInt8) : Vouched = MkVouched k Refl

fn vouched_in (o : Option Vouched) : List UInt8 =
  match o { None ↦ Nil UInt8; Some h ↦ match h { MkVouched k _ ↦ k } }

fn some (o : Option (List UInt8)) : List UInt8 = match o { None ↦ Nil UInt8; Some c ↦ c }

fn some_some (o : Option (Option (List UInt8))) : List UInt8 =
  match o { None ↦ Nil UInt8; Some i ↦ some i }

fn head (l : List (List UInt8)) : List UInt8 = match l { Nil ↦ Nil UInt8; Cons c _ ↦ c }

fn total (l : List Int) : Int = match l { Nil ↦ (0 : Int); Cons n r ↦ add_int n (total r) }

fn number (o : Option Int) : Int = match o { None ↦ (0 : Int); Some n ↦ n }

proc work ";
    over_first(body).replace("\nproc work ", fields)
}

const SOME: &str = "let o : Option (List UInt8) = Some (List UInt8) (copy xs) in";

/// The field stands in a constructor named before the call and inside its
/// argument, in a pair, one constructor deeper, in a list, and in a function.
#[test]
fn a_field_is_computed_once_for_one_element_and_for_80() {
    let bodies = [
        format!("{SOME} leave (keep (λx. first (some o) x) xs)"),
        format!("leave (keep ({SOME} λx. first (some o) x) xs)"),
        "let p : (_ : List UInt8) × Int = (copy xs, (1 : Int)) in leave (keep (λx. first p.1 x) xs)"
            .into(),
        "let o : Option (Option (List UInt8)) = Some (Option (List UInt8)) (Some (List UInt8) (copy xs)) in leave (keep (λx. first (some_some o) x) xs)"
            .into(),
        "let l : List (List UInt8) = Cons (List UInt8) (copy xs) (Nil (List UInt8)) in leave (keep (λx. first (head l) x) xs)"
            .into(),
        "let h : Held = Hold (first (copy xs)) in leave (keep (λx. held h x) xs)".into(),
    ];
    copies_the_list_once(&bodies.map(|body| over_fields(&body)));
}

/// Native code is made from the same bodies as if the program named the field's
/// value itself. A field that computes nothing gets no binding.
#[test]
fn a_field_is_bound_where_its_constructor_is_named() {
    let read = |bound: &str, list: &str| {
        prepared(&over_fields(&format!(
            "{bound} leave (keep (λx. first {list} x) xs)"
        )))
    };
    assert_eq!(read(SOME, "(some o)"), read("let c = copy xs in", "c"));
    let nothing = SOME.replace("(copy xs)", "xs");
    assert_eq!(read(&nothing, "(some o)"), read("", "xs"));
}

/// Which function the field holds is known when the program runs, and native code
/// cannot keep such a function in data that a binding holds.
#[test]
fn a_field_that_holds_a_function_chosen_at_run_time_is_not_bound() {
    let program = Program::new(&over_fields(
        "let o : Option Held = Some Held (chosen (copy xs)) in leave (keep (λx. held_in o x) xs)",
    ));
    for list in ["a".to_string(), letters(32)] {
        assert_eq!(program.run(&list).status as usize, list.len().div_ceil(2));
    }
}

/// The proof is about the field beside it, so binding that field makes the kernel
/// compute it whenever it reads the type. The value is written at each use.
#[test]
fn a_field_with_a_proof_that_a_call_makes_is_not_bound() {
    let made = "(Some Vouched (vouch (copy xs)))";
    let read = |bound: &str, value: &str| {
        over_fields(&format!(
            "{bound} leave (keep (λx. first (vouched_in {value}) x) xs)"
        ))
    };
    let named = read(&format!("let o : Option Vouched = {made} in"), "o");
    assert_eq!(prepared(&named), prepared(&read("", made)));
    assert_eq!(Program::new(&named).run("a").status, 1);
}

/// The sum of the length of the list and `i`.
fn sum(i: usize) -> String {
    format!("(add_int (count xs) ({i} : Int))")
}

/// A list of `elements`, as an argument.
fn list_of(elements: impl DoubleEndedIterator<Item = String>) -> String {
    elements
        .rev()
        .fold("(Nil Int)".to_string(), |rest, element| {
            format!("(Cons Int {element} {rest})")
        })
}

/// `names` stand in front of the value that a function returns, and its predicate
/// reads `read`. Over one element that makes `numbers` sums, `numbers * (numbers + 1)
/// / 2` in all.
#[track_caller]
fn answers_behind_many_names(numbers: usize, names: &str, read: &str) {
    // `a` is 97, so the predicate holds for it and not for `b`.
    let rest = numbers * (numbers + 1) / 2 - 97;
    let answer = format!(
        "\nfn answer (xs : List UInt8) : Int = {names} keep (λx. eq_int {read} (add_int (uint8_to_int x) ({rest} : Int))) xs\n\nproc work "
    );
    let text = over_fields("leave (add_int (7 : Int) (answer xs))");
    let program = Program::new(&text.replace("\nproc work ", &answer));
    assert_eq!(program.run("a").status, 8);
    assert_eq!(program.run("b").status, 7);
}

/// RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE: any number of names may stand there.
#[test]
fn seventy_names_and_two_hundred_in_front_of_a_value() {
    for numbers in [70, 200] {
        let names: String = (0..numbers)
            .map(|i| format!("let v{i} : Int = {} in ", sum(i)))
            .collect();
        let read = list_of((0..numbers).map(|i| format!("v{i}")));
        answers_behind_many_names(numbers, &names, &format!("(total {read})"));
    }
}

/// No list has more fields than one value may share, and together they put 75
/// `let`s in front of the call.
#[test]
fn five_lists_of_15_elements_that_compute() {
    let names: String = (0..5)
        .map(|l| {
            let elements = list_of((l * 15..(l + 1) * 15).map(sum));
            format!("let l{l} : List Int = {elements} in ")
        })
        .collect();
    let read = (0..5).fold("(0 : Int)".to_string(), |rest, l| {
        format!("(add_int (total l{l}) {rest})")
    });
    answers_behind_many_names(75, &names, &read);
}

/// More fields than one value may share, so this one is computed at each use.
#[test]
fn a_list_of_100_elements_that_compute_is_not_bound() {
    let names = format!("let l : List Int = {} in", list_of((0..100).map(sum)));
    answers_behind_many_names(100, &names, "(total l)");
}

/// A value with more than 64 fields that compute is prepared as if the program
/// wrote it at its use, and one with 64 is not. Promise class of this row:
/// transition sentinel. The number is `MOST_SHARED_FIELDS`, a budget that bounds
/// the cost of a build; no answer depends on it. The row goes when that budget goes,
/// that is, when a function no longer captures each shared field on its own. If only
/// the number changes, the row takes the new one.
#[test]
fn a_value_shares_64_fields_and_not_65() {
    for (fields, bound) in [(64, true), (65, false)] {
        let list = list_of((0..fields).map(sum));
        let read = |names: &str, read: &str| {
            prepared(&over_fields(&format!(
                "{names} leave (keep (λx. eq_int (total {read}) (uint8_to_int x)) xs)"
            )))
        };
        let named = read(&format!("let l : List Int = {list} in"), "l");
        assert_eq!(named != read("", &list), bound, "{fields} fields");
    }
}

/// `keep`, given `predicate` behind a `let`, runs over the empty list, so the
/// predicate never runs. The value of the `let` divides by the length of the
/// program's argument less one. The program faults for one letter in both
/// lanes, and ends with 7 for three.
#[track_caller]
fn faults_though_the_function_never_runs(keep: &str, predicate: &str) {
    faults_over_the_empty_list(keep, "let c : Int = DIVIDED in", predicate);
}

/// The same with `bound`, which holds the division, in front of the predicate.
#[track_caller]
fn faults_over_the_empty_list(keep: &str, bound: &str, predicate: &str) {
    let divided = "(div_int (100 : Int) (sub_int (count xs) (1 : Int)))";
    let argument = format!("({} {predicate})", bound.replace("DIVIDED", divided));
    let kept = keep.replace("PREDICATE", &argument);
    let program = Program::new(&over_fields(&format!(
        "leave (add_int (7 : Int) ({kept} (Nil UInt8)))"
    )));
    assert_eq!(program.run("abc").status, 7);
    let mut interpreter = Command::new(env!("CARGO_BIN_EXE_ken"));
    interpreter.arg("run").arg(&program.source).arg("--");
    let native = Command::new(program.directory.path().join("artifact/ken-starter"));
    for (mut lane, code, fault) in [
        (interpreter, 101, "_int has zero divisor"),
        (native, 1, "ken native trap: "),
    ] {
        let run = lane.arg("a").output().unwrap();
        let errors = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(code), "{kept}: {errors}");
        assert!(errors.contains(fault), "{kept}: {errors}");
    }
}

const READS: &str = "λx. leq_int c (uint8_to_int x)";

#[test]
fn a_value_that_can_fault_in_front_of_a_function() {
    faults_though_the_function_never_runs("keep PREDICATE", READS);
}

#[test]
fn a_value_that_can_fault_and_that_nothing_reads() {
    faults_though_the_function_never_runs("keep PREDICATE", "λx. True");
}

#[test]
fn a_value_that_can_fault_in_a_constructor_field() {
    faults_though_the_function_never_runs("keep_held (Hold PREDICATE)", READS);
}

/// A field that the predicate reads, one that nothing reads, and one beside a field
/// that computes and cannot fault.
#[test]
fn a_field_that_can_fault_faults_though_the_function_never_runs() {
    let some = "let o : Option Int = Some Int DIVIDED in";
    let beside = "let p : (_ : Int) × Int = (count (copy xs), DIVIDED) in";
    for (bound, predicate) in [
        (some, "λx. leq_int (number o) (uint8_to_int x)"),
        (some, "λx. True"),
        (beside, "λx. leq_int p.1 (uint8_to_int x)"),
    ] {
        faults_over_the_empty_list("keep PREDICATE", bound, predicate);
    }
}
