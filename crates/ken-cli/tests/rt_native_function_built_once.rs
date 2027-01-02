//! RT-NATIVE-TREE-MIRROR-MEMORY-GROWTH,
//! LANG-NATIVE-LET-VALUE-AROUND-A-FUNCTION-REPEATED,
//! LANG-NATIVE-LET-CONSTRUCTOR-FIELD-REPEATED,
//! RT-NATIVE-MANY-LETS-IN-FRONT-OF-A-VALUE,
//! LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME and
//! LANG-NATIVE-CHOSEN-FUNCTIONS-IN-A-CHAIN: what a function was built from is
//! computed once in a native program, however often a call runs that function. So
//! are the fields of a constructor or a pair that the function reads, and so is a
//! choice between functions, or between records of them, made while the program runs.
//!
//! `keep` runs its predicate once for each element, and `copy` makes a list as
//! long as the one it is given. A predicate that reads one copy costs words in
//! step with the list. One that copies the list at each run costs its square.
//!
//! **Promise classes.** That both lanes agree is a durable invariant
//! (`spec/40-runtime/42-evaluation.md` §2). So are the bounds: they compare two
//! runs of one program and pin no count. So is the number of times a `let` in
//! front of a function, a field, or such a choice is computed: it is worked out from
//! three programs, not pinned as words. The rows that expect a refusal of a record of
//! functions are transition sentinels; each names what retires it.
//!
//! **MEASURED:** exit status and output in both lanes; the invocation words that
//! a native run allocates, for a list and for one four times as long; the size
//! of two built programs; the prepared bodies of two programs. **CLAIMED:** a
//! value bound outside a function, in front of it, or given to one that builds a
//! function, or standing in a field of a constructor or a pair, is not computed
//! again at each run, and it still faults where the function never runs. A record of
//! functions that is chosen while the program runs builds, and what decides it and what
//! its arm computes run once. **GAP:** two kinds of field are still computed at each
//! use, and the rows show only that such a program builds and is right: data that holds
//! a proof and is made by a call, and those of a value with more than 64 fields that
//! compute. Refused are a record of functions that a recursive function answers, one
//! chosen from more than 64, and one whose arm keeps a value of a type in `Type 1`, or
//! two of which the type of one names the other. Nothing is said about a function that a
//! declaration answers and that is not unfolded. A value that is a function in one arm
//! and data in another is the subject of `rt_native_function_in_one_constructor`.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::RuntimeDeclarationKind;

const LISTS: &str = "program capabilities FS FullAccess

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

fn leave (n : Int) : HostIO FullAccess ExitCode =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))

proc each (p : UInt8 → Bool) (xs : List UInt8) (n : Int) : HostIO FullAccess Int visits [FS, Console] =
  match xs {
    Nil ↦ host_pure FullAccess Int n;
    Cons x r ↦ match p x {
      True ↦ host_bind FullAccess Unit Int (host_console FullAccess Unit (print_line \"x\"))
        (λ_. each p r (add_int n (1 : Int)));
      False ↦ each p r n
    }
  }
";

/// `body` answers a `HostIO FullAccess ExitCode` over `xs`, the first argument.
fn over_first(body: &str) -> String {
    format!(
        "{LISTS}
proc work (xs : List UInt8) : HostIO FullAccess ExitCode visits [FS, Console] = {body}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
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
        Self::build(text).unwrap_or_else(|refusal| panic!("native build: {refusal}"))
    }

    fn build(text: &str) -> Result<Self, String> {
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
        .map_err(|refusal| refusal.to_string())?;
        Ok(Self {
            directory,
            source,
            built,
        })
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
        "let c = copy xs in host_bind FullAccess Int ExitCode (each (λx. first c x) xs (0 : Int)) (λn. leave n)",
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
            "host_bind FullAccess Unit ExitCode (host_console FullAccess Unit (print_line \"x\")) (λ_. leave (count {read}))"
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
        "host_bind FullAccess Int ExitCode (each (let c = copy xs in λx. first c x) xs (0 : Int)) (λn. leave n)",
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

/// [`copies_the_list`] once.
#[track_caller]
fn copies_the_list_once(texts: &[String]) {
    copies_the_list(1, texts);
}

/// For a list of one element and of 80, `text` computes `times` copies of the list.
/// `keep` runs the predicate once for each element, so the words of one copy are
/// those that a predicate with a copy of its own takes more than one without,
/// divided by the length.
#[track_caller]
fn copies_the_list(times: u64, texts: &[String]) {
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
        let copy = times * ((each - none) / length);
        for (program, text) in programs.iter().zip(texts) {
            let work = text.rsplit_once("proc work").unwrap().1;
            let more = words(program) - none;
            eprintln!("{length} elements: {more} words, {times} copies take {copy}");
            assert!(
                (copy..2 * copy).contains(&more),
                "{length} elements: {more} words, {times} copies take {copy}: {work}"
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

/// Which function the field holds is known when the program runs. Native code cannot
/// keep such a function in data that a binding holds, so the choice is bound, as data,
/// and the function is not.
#[test]
fn a_field_that_holds_a_function_chosen_at_run_time_is_not_bound() {
    let program = Program::new(&over_fields(
        "let o : Option Held = Some Held (chosen (copy xs)) in leave (keep (λx. held_in o x) xs)",
    ));
    for list in ["a".to_string(), letters(32)] {
        assert_eq!(program.run(&list).status as usize, list.len().div_ceil(2));
    }
}

/// `over_fields` with ways to choose a value that holds a function while the program
/// runs. In each, the arm for one element answers `True` where the other compares, so
/// that the wrong arm counts wrong.
fn over_choices(body: &str) -> String {
    let choices = "
data Rated = MkRated (UInt8 → Bool) (UInt8 → UInt8) Int

fn rated (r : Rated) (x : UInt8) : Bool = match r {
  MkRated p f n ↦ match p (f x) { True ↦ leq_int n (uint8_to_int (f x)); False ↦ False } }

fn next (x : UInt8) : UInt8 = int_to_uint8_raw (add_int (uint8_to_int x) (1 : Int))

fn one (xs : List UInt8) : Bool = leq_int (count xs) (1 : Int)

fn plain (xs : List UInt8) : Held =
  match one xs { True ↦ Hold (λx. True); False ↦ Hold (first xs) }

fn plain_rated (xs : List UInt8) : Rated = match one xs {
  True ↦ MkRated (λx. eq_int (uint8_to_int x) (98 : Int)) next (98 : Int);
  False ↦ MkRated (first xs) (λx. x) (97 : Int) }

fn plain_of_three (xs : List UInt8) : Held = match leq_int (count xs) (0 : Int) {
  True ↦ Hold (λx. False);
  False ↦ match one xs { True ↦ Hold (λx. True); False ↦ Hold (first xs) } }

fn decided (xs : List UInt8) : Held =
  match one (copy xs) { True ↦ Hold (λx. True); False ↦ Hold (first xs) }

fn decided_function (xs : List UInt8) : UInt8 → Bool =
  match one (copy xs) { True ↦ λx. True; False ↦ first xs }

fn in_arm (xs : List UInt8) : Held = match one xs {
  True ↦ let c = copy xs in Hold (λx. one c);
  False ↦ let c = copy xs in Hold (λx. first c x) }

fn rated_in_arm (xs : List UInt8) : Rated = match one xs {
  True ↦ MkRated (λx. True) (λx. x) (count (copy xs));
  False ↦ MkRated (first xs) (λx. x) (count (copy xs)) }

fn present (xs : List UInt8) : Option Held = match xs {
  Nil ↦ None Held;
  Cons _ _ ↦ let c = copy xs in Some Held (Hold (λx. first c x)) }

fn copied (xs : List UInt8) : Option (List UInt8) =
  match xs { Nil ↦ None (List UInt8); Cons _ _ ↦ Some (List UInt8) (copy xs) }

fn of_field (o : Option (List UInt8)) : Held =
  match o { None ↦ Hold (λx. True); Some c ↦ Hold (first c) }

fn like_each_a (ys : List UInt8) (x : UInt8) : Bool = match ys {
  Nil ↦ True;
  Cons y r ↦ match eq_int (uint8_to_int y) (98 : Int) {
    True ↦ like_each_a r x;
    False ↦ match eq_int (uint8_to_int y) (uint8_to_int x) {
      True ↦ like_each_a r x; False ↦ False } } }

fn given (xs : List UInt8) : Held =
  match one xs { True ↦ Hold (first (copy xs)); False ↦ Hold (like_each_a (copy xs)) }

fn found (xs : List UInt8) (ys : List UInt8) : Held = match ys {
  Nil ↦ Hold (first xs);
  Cons y r ↦ match first xs y { True ↦ found xs r; False ↦ Hold (first xs) } }

proc work ";
    over_fields(body).replace("\nproc work ", choices)
}

/// `let h : Held = value in` a loop that runs the function in it.
fn over_held(value: &str) -> String {
    over_choices(&format!(
        "let h : Held = {value} in leave (keep (λx. held h x) xs)"
    ))
}

/// The program counts the elements that are like the first one, for one and for 80.
#[track_caller]
fn counts_the_first_letter(text: &str) {
    let program = Program::new(text);
    for list in ["a".to_string(), letters(80)] {
        let work = text.rsplit_once("proc work").unwrap().1;
        assert_eq!(
            program.run(&list).status as usize,
            list.len().div_ceil(2),
            "{work}"
        );
    }
}

/// LANG-NATIVE-FUNCTION-RECORD-CHOSEN-AT-RUN-TIME, AC-1.
#[test]
fn a_record_of_functions_chosen_at_run_time() {
    counts_the_first_letter(&over_held("plain xs"));
}

#[test]
fn a_record_of_two_functions_and_a_number_chosen_at_run_time() {
    counts_the_first_letter(&over_choices(
        "let r : Rated = plain_rated xs in leave (keep (λx. rated r x) xs)",
    ));
}

/// Each record is taken apart inside the loop, one in an arm of the other, so native
/// code has to know the constructor of both.
#[test]
fn two_records_of_functions_chosen_at_run_time_and_taken_apart_together() {
    let both = "match r { MkRated p f n ↦ match s { MkRated q g m ↦ match p (f x) {
        True ↦ match q (g x) { True ↦ leq_int n m; False ↦ False }; False ↦ False } } }";
    counts_the_first_letter(&over_choices(&format!(
        "let r : Rated = plain_rated xs in let s : Rated = plain_rated xs in
        leave (keep (λx. {both}) xs)"
    )));
}

#[test]
fn a_record_of_functions_chosen_from_three_at_run_time() {
    counts_the_first_letter(&over_held("plain_of_three xs"));
}

/// What decides the choice and what the chosen arm computes run once. This row is for
/// a record; the next two are for what an arm computes in a field or in an argument of
/// the function that it answers, and for a record in a constructor and a plain function.
#[test]
fn a_choice_between_records_is_computed_once_for_one_element_and_for_80() {
    copies_the_list_once(&[over_held("decided xs"), over_held("in_arm xs")]);
}

#[test]
fn a_field_and_an_argument_in_an_arm_are_computed_once_for_one_element_and_for_80() {
    copies_the_list_once(&[
        over_choices("let r : Rated = rated_in_arm xs in leave (keep (λx. rated r x) xs)"),
        over_held("given xs"),
    ]);
}

#[test]
fn a_choice_in_a_constructor_or_between_functions_is_computed_once_for_one_element_and_for_80() {
    copies_the_list_once(&[
        over_choices(
            "let o : Option Held = Some Held (decided xs) in leave (keep (λx. held_in o x) xs)",
        ),
        over_choices("let p : UInt8 → Bool = decided_function xs in leave (keep (λx. p x) xs)"),
    ]);
}

/// One arm answers another constructor than the other, and an arm uses a field of what
/// is matched on. The list is copied once here too.
#[test]
fn a_choice_keeps_the_constructor_and_the_field_that_an_arm_reads() {
    for text in [
        over_choices("let o : Option Held = present xs in leave (keep (λx. held_in o x) xs)"),
        over_held("of_field (copied xs)"),
    ] {
        let times = growth(&text, half, false);
        assert!(times < LINEAR, "{times} times the words");
    }
}

#[test]
fn eight_records_of_functions_chosen_in_a_row() {
    let names: String = (0..8)
        .map(|i| format!("let h{i} : Held = plain_of_three xs in "))
        .collect();
    let all = (0..8).fold("True".to_string(), |rest, i| {
        format!("(match held h{i} x {{ True ↦ {rest}; False ↦ False }})")
    });
    counts_the_first_letter(&over_choices(&format!(
        "{names} leave (keep (λx. {all}) xs)"
    )));
}

/// The record is made from a value that no program has, so no arm answers it, and it
/// stays the match that it is. Only the bodies are prepared: native code for a match
/// without arms is another matter.
#[test]
fn a_record_of_functions_chosen_from_no_arm() {
    let text = over_choices(
        "match no_void xs { None ↦ leave (keep (first xs) xs); Some v ↦ leave (never v xs) }",
    );
    let void = "
data Void : Type where { }

fn never (v : Void) (xs : List UInt8) : Int =
  let h : Held = match v { } in keep (λx. held h x) xs

fn no_void (xs : List UInt8) : Option Void =
  match one xs { True ↦ None Void; False ↦ None Void }

proc work ";
    let bodies = prepared(&text.replace("\nproc work ", void));
    assert!(!bodies.is_empty());
}

/// The record is one of `ends`, and the length of the list decides which.
fn over_ends(ends: usize) -> String {
    let arm = |i: usize| {
        let bound = 2 * i;
        format!("Hold (λx. match first xs x {{ True ↦ leq_int (count xs) ({bound} : Int); False ↦ False }})")
    };
    let chosen = (0..ends - 1).rev().fold(arm(ends - 1), |rest, i| {
        let bound = 2 * i;
        format!(
            "match leq_int (count xs) ({bound} : Int) {{ True ↦ {}; False ↦ {rest} }}",
            arm(i)
        )
    });
    over_held(&format!("({chosen})"))
}

/// Promise class of this row: transition sentinel. The number is `MOST_ENDS`, a budget
/// that bounds the cost of a build; above it the record is refused, as every such record
/// once was. The row goes when that budget goes. If only the number changes, the row
/// takes the new one.
#[test]
fn a_record_of_functions_is_one_of_64_and_not_of_65() {
    let refused = Program::build(&over_ends(65)).map(|_| ()).unwrap_err();
    assert!(
        refused.contains("Call: callee is not a closure"),
        "{refused}"
    );
    counts_the_first_letter(&over_ends(64));
}

/// A function that calls itself answers the record. Its answer is a call and no match,
/// so the function itself would have to be kept. The same loop over a record from a
/// function that does not call itself builds. Promise class of this row: transition
/// sentinel. It goes when native code can keep a function made at run time in data.
#[test]
fn a_record_of_functions_that_a_recursive_function_answers_is_refused() {
    let refused = Program::build(&over_held("found xs xs"))
        .map(|_| ())
        .unwrap_err();
    assert!(
        refused.contains("Call: callee is not a closure"),
        "{refused}"
    );
    counts_the_first_letter(&over_held("plain xs"));
}

/// The arm keeps a value whose own type is in `Type 1`, and the choice is kept in a
/// family of `Type`. The program is refused; the compiler does not make a term that the
/// kernel turns down. The same record builds if the arm keeps the list in that value.
/// Promise class of this row: transition sentinel. It goes when a choice can keep a
/// value of a larger type.
#[test]
fn a_record_of_functions_that_keeps_a_value_of_a_larger_type_is_refused() {
    let over_larger = |kept: &str| {
        let larger = format!(
            "
data Larger : Type 1 where {{ Plain : List UInt8 → Larger; Typed : (b : Type) → List UInt8 → Larger }}

fn larger (xs : List UInt8) : Larger =
  match one xs {{ True ↦ Plain xs; False ↦ Typed Int (copy xs) }}

fn list_in (l : Larger) : List UInt8 = match l {{ Plain c ↦ c; Typed _ c ↦ c }}

fn holding (xs : List UInt8) : Held =
  match one xs {{ True ↦ Hold (λx. True); False ↦ {kept} }}

proc work "
        );
        over_held("holding xs").replace("\nproc work ", &larger)
    };
    let refused = Program::build(&over_larger(
        "let l = larger xs in Hold (λx. first (list_in l) x)",
    ))
    .map(|_| ())
    .unwrap_err();
    assert!(
        refused.contains("Call: callee is not a closure"),
        "{refused}"
    );
    counts_the_first_letter(&over_larger(
        "let c = list_in (larger xs) in Hold (λx. first c x)",
    ));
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
    let program = Program::new(&over_choices(&format!(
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

/// What decides a choice between functions divides, or an arm does, and no function
/// ever runs.
#[test]
fn a_choice_between_functions_that_can_fault_faults_though_none_runs() {
    let held = "λx. held h x";
    for (bound, predicate) in [
        (
            "let h : Held = match leq_int DIVIDED (3 : Int) { True ↦ Hold (λx. True); False ↦ Hold (first xs) } in",
            held,
        ),
        (
            "let h : Held = match one xs { True ↦ (let c : Int = DIVIDED in Hold (λx. leq_int c (3 : Int))); False ↦ Hold (first xs) } in",
            held,
        ),
        (
            "let p : UInt8 → Bool = match one xs { True ↦ (let c : Int = DIVIDED in λx. leq_int c (3 : Int)); False ↦ first xs } in",
            "λx. p x",
        ),
    ] {
        faults_over_the_empty_list("keep PREDICATE", bound, predicate);
    }
}

/// Eight functions, each chosen by a copy of the list and each calling the one before in
/// both arms. The list is copied eight times, and not again for each element. That holds
/// too if the whole chain stands in an arm of a choice, which takes one copy more.
#[test]
fn a_chain_of_choices_between_functions_is_made_once_for_one_element_and_for_80() {
    let mut chain = "let g0 : Int → Int = λy. y in ".to_string();
    for i in 1..=8 {
        let last = i - 1;
        chain += &format!(
            "let g{i} : Int → Int = match leq_int (count (copy xs)) ({i} : Int) {{ True ↦ λy. add_int (g{last} y) ({i} : Int); False ↦ λy. g{last} y }} in "
        );
    }
    // The last function answers more than 0, so it leaves the predicate as it is.
    let over = |last: &str| {
        format!("leave (keep (λx. match leq_int ({last} (uint8_to_int x)) (0 : Int) {{ True ↦ False; False ↦ first xs x }}) xs)")
    };
    copies_the_list(8, &[over_first(&format!("{chain}{}", over("g8")))]);
    let in_an_arm = format!(
        "let f : Int → Int = match leq_int (count (copy xs)) (0 : Int) {{ True ↦ λy. y; False ↦ ({chain}λy. g8 y) }} in {}",
        over("f")
    );
    copies_the_list(9, &[over_first(&in_an_arm)]);
}

/// LANG-NATIVE-DEFINED-FUNCTION-MOVES-ITS-ARGUMENT (`42-evaluation.md` §3.4): a function of
/// two numbers that is used more than once and gets one of them, which copies the list. It
/// is copied once, and not again for each element that the function is called with.
#[test]
fn a_given_argument_is_computed_once_for_one_element_and_for_80() {
    // Large enough that native code compiles it once.
    let large = "mod_int (add_int (mul_int y (3 : Int)) (add_int (mul_int z (5 : Int))
      (add_int (mul_int y (7 : Int)) (add_int (mul_int y y) (add_int (mul_int z y)
      (add_int (mul_int y z) (add_int (mul_int z z) (mul_int y z)))))))) (1009 : Int)";
    let over = |function: &str| {
        // The last sum is more than 0, so the predicate stays as it is.
        over_first(&format!(
            "let g : Int → Int → Int = λy. λz. add_int (1 : Int) ({large}) in
  leave (add_int (mul_int (0 : Int) (add_int (g (1 : Int) (2 : Int)) (g (2 : Int) (3 : Int))))
    ({function}))"
        ))
    };
    let counted = "keep (λx. match leq_int (h (uint8_to_int x)) (0 : Int) {
      True ↦ False; False ↦ first xs x }) xs";
    let bound = format!("let h : Int → Int = g (count (copy xs)) in {counted}");
    let chosen = format!(
        "let h : Int → Int = match leq_int (count xs) (3 : Int) {{
      True ↦ g (count (copy xs)); False ↦ g (add_int (1 : Int) (count (copy xs))) }} in {counted}"
    );
    copies_the_list(1, &[over(&bound), over(&chosen)]);
    // One argument after the other, each in a function of its own.
    let three = format!(
        "let g : Int → Int → Int → Int = λy. λw. λz. add_int (1 : Int) (add_int w ({large})) in
  let k : Int → Int → Int = g (count (copy xs)) in
  let h : Int → Int = k (count (copy xs)) in
  leave (add_int (mul_int (0 : Int) (g (1 : Int) (2 : Int) (3 : Int))) ({counted}))"
    );
    copies_the_list(2, &[over_first(&three)]);
}
