//! RT-NATIVE-ONE-FUNCTION-OF-SORT-IS-TOO-LARGE,
//! LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD and
//! LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND: a pattern that splits a field of a field, with
//! another field behind it, as in `MkS (B True i) y`.
//!
//! The match compiler binds the fields behind a split in the arms of the split. So the arm of
//! the outer match answered a function. Native code refused that, or it wrote what follows the
//! match into each arm. Each arm binds all its fields first now.
//!
//! SOURCE: `spec/40-runtime/42-evaluation.md` §2 (both lanes give the same answer) and §3.1 (a
//! constructor is strict in its fields, also in one that no arm reads).
//!
//! Durable invariant for every row. MEASURED: the native build succeeds, and both lanes write
//! the same and end with the stated exit code for no argument up to four; where a field divides
//! by zero, both stop; and the size of the object file. CLAIMED: a nested pattern costs what
//! the same matches cost that are written one inside the other, and what follows such a match
//! is compiled once. THE GAP: the listed patterns. A later field whose type names the split one
//! is not among them: native code refuses such a pattern, as before. Patterns with one split
//! stand in `cat_rt_native_nested_pattern_before_field`, and one on a recursive field in
//! `lang_nested_pattern_ih_census`.
#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const KEN: &str = env!("CARGO_BIN_EXE_ken");

const PROFILE: &str = r#"{"runtime":{"invocation_epochs":18446744073709551615},"call_events":{"event_generations":18446744073709551615,"live_pending_slots":64},"invocation":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536},"persistent":{"nodes":65536,"words":262144,"data_bytes":1048576,"native_int_limbs":65536}}"#;

const HEAD: &str = "program capabilities FS FullAccess

import Capability.Process.Exit (host_bind, host_console, host_pure)
import Capability.Console.Text (write)

def Wrote = Result IOError Unit
proc say (b : Bytes) : HostIO FullAccess Wrote visits [FS, Console] =
  host_console FullAccess Wrote (write ConsoleStream.Stdout b)
const quiet : HostIO FullAccess Wrote = host_pure FullAccess Wrote (Ok IOError Unit MkUnit)
fn count (xs : List Bytes) : Int = match xs { Nil ↦ 0; Cons _ r ↦ add_int 1 (count r) }
proc ends (n : Int) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw n))
";

const MAIN: &str = "
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS, Console] =
  match input { MkProcessInput args _ _ ↦ go args }
";

/// Exits with the answer to the number of arguments.
const ANSWERS: &str = "
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = ends (answer (count args))
";

/// Without an argument and with two `B True`, with one `A`, and `B False` with more. Native
/// code knows none of these when it is built.
const SPLIT: &str = "data E = A | B Bool Int
data S = MkS E Int
fn mke (n : Int) : E = match eq_int n 1 { True ↦ A; False ↦ B (leq_int n 2) (add_int n 20) }
";

struct Built {
    _folder: tempfile::TempDir,
    source: PathBuf,
    native: PathBuf,
}

/// How a run ends, and what it wrote. `None` stands for a division by zero: the interpreter
/// names it, and native code says that it stops.
fn end(output: &Output, fault: i32, message: &str) -> (Option<i32>, String) {
    let said = String::from_utf8_lossy(&output.stderr);
    let stops = output.status.code() == Some(fault) && said.contains(message);
    let ends = output.status.code().is_some() && said.is_empty();
    assert!(stops || ends, "{output:?}");
    let wrote = String::from_utf8_lossy(&output.stdout).into_owned();
    (output.status.code().filter(|_| !stops), wrote)
}

impl Built {
    #[track_caller]
    fn new(program: &str) -> Self {
        // Under the workspace: `ken run` looks for the catalog above the program.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let [source, native, profile] =
            ["program.ken", "native", "profile.json"].map(|name| folder.path().join(name));
        std::fs::write(&source, format!("{HEAD}{program}{MAIN}")).unwrap();
        std::fs::write(&profile, PROFILE).unwrap();
        let built = Command::new(KEN)
            .arg("native-build")
            .args([&source, &native, &profile])
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        Self {
            _folder: folder,
            source,
            native,
        }
    }

    /// The octets of the object file.
    fn size(&self) -> u64 {
        let object = self.native.join("ken-entrypoint.o");
        std::fs::metadata(object).unwrap().len()
    }

    /// Both lanes write and end like this for 0, 1, … arguments.
    #[track_caller]
    fn ends(&self, ends: &[(Option<i32>, &str)]) {
        let run =
            |command: &mut Command, arguments: &[&str]| command.args(arguments).output().unwrap();
        for (count, (code, wrote)) in ends.iter().enumerate() {
            let arguments = &["a", "b", "c", "d"][..count];
            let starter: &Path = &self.native.join("ken-starter");
            let native = run(&mut Command::new(starter), arguments);
            let interpreter = run(
                Command::new(KEN).arg("run").arg(&self.source).arg("--"),
                arguments,
            );
            let expected = (*code, (*wrote).to_owned());
            let native = end(&native, 1, "ken native trap");
            assert_eq!(native, expected, "{count} arguments, native");
            let interpreter = end(&interpreter, 101, "zero divisor");
            assert_eq!(interpreter, expected, "{count} arguments, ken run");
        }
    }
}

#[track_caller]
fn answers(functions: &str, codes: [Option<i32>; 5]) {
    Built::new(&format!("{functions}{ANSWERS}")).ends(&codes.map(|code| (code, "")));
}

/// The program of LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD.
#[test]
fn the_inner_constructor_has_a_field_behind_the_split() {
    answers(
        &format!("{SPLIT}fn f (s : S) : Int = match s {{ MkS A y ↦ y; MkS (B True i) y ↦ add_int i y; MkS (B False i) y ↦ mul_int i 2 }}
fn answer (n : Int) : Int = f (MkS (mke n) (add_int n 40))"),
        [Some(60), Some(41), Some(64), Some(46), Some(48)],
    );
}

#[test]
fn no_arm_reads_a_field() {
    answers(
        &format!("{SPLIT}fn f (s : S) : Int = match s {{ MkS A _ ↦ 1; MkS (B True _) _ ↦ 2; MkS (B False _) _ ↦ 3 }}
fn answer (n : Int) : Int = f (MkS (mke n) (add_int n 40))"),
        [Some(2), Some(1), Some(2), Some(3), Some(3)],
    );
}

/// Both constructors of the split field have two fields behind what is split, and so has the
/// outer one.
#[test]
fn two_fields_behind_each_split() {
    answers(
        "data E = A Int Int | B Bool Int Int
data S = MkS E Int Int
fn mke (n : Int) : E = match eq_int n 1 { True ↦ A n 3; False ↦ B (leq_int n 2) (add_int n 20) 7 }
fn f (s : S) : Int = match s { MkS (A x y) u v ↦ add_int (mul_int x y) (sub_int u v); MkS (B True x y) u v ↦ add_int (sub_int x y) u; MkS (B False x y) u v ↦ add_int (mul_int x 2) (sub_int v y) }
fn answer (n : Int) : Int = f (MkS (mke n) (add_int n 40) (add_int n 9))",
        [Some(53), Some(34), Some(57), Some(51), Some(54)],
    );
}

#[test]
fn a_split_in_a_split_in_a_split() {
    answers(
        "data I = P Bool Int | Q
data E = A | B I Int
data S = MkS E Int
fn mki (n : Int) : I = match eq_int n 2 { True ↦ Q; False ↦ P (leq_int n 0) (add_int n 5) }
fn mke (n : Int) : E = match eq_int n 1 { True ↦ A; False ↦ B (mki n) (add_int n 20) }
fn f (s : S) : Int = match s { MkS A y ↦ y; MkS (B Q i) y ↦ add_int i y; MkS (B (P True k) i) y ↦ sub_int i k; MkS (B (P False k) i) y ↦ add_int k (add_int i y) }
fn answer (n : Int) : Int = f (MkS (mke n) (add_int n 40))",
        [Some(15), Some(41), Some(64), Some(74), Some(77)],
    );
}

/// The function is applied at once.
#[test]
fn the_match_answers_a_function() {
    answers(
        &format!("{SPLIT}fn f (s : S) : Int → Int = match s {{ MkS A y ↦ λv. add_int y v; MkS (B True i) y ↦ λv. add_int (mul_int i v) y; MkS (B False i) _ ↦ λv. sub_int i v }}
fn answer (n : Int) : Int = f (MkS (mke n) (add_int n 40)) 3"),
        [Some(100), Some(44), Some(108), Some(20), Some(21)],
    );
}

/// SOURCE: §3.1. The later field is computed though no arm reads it.
#[test]
fn a_later_field_divides_by_zero() {
    answers(
        &format!("{SPLIT}fn f (s : S) : Int = match s {{ MkS A _ ↦ 1; MkS (B True i) _ ↦ i; MkS (B False i) _ ↦ add_int i 1 }}
fn answer (n : Int) : Int = f (MkS (mke n) (div_int 10 n))"),
        [None, Some(1), Some(22), Some(24), Some(25)],
    );
}

#[test]
fn the_arms_write() {
    Built::new(&format!("{SPLIT}proc tell (s : S) : HostIO FullAccess Wrote visits [FS, Console] = match s {{ MkS A _ ↦ quiet; MkS (B True i) y ↦ say (match leq_int i y {{ True ↦ b\"t\"; False ↦ b\"T\" }}); MkS (B False _) y ↦ say (match leq_int y 42 {{ True ↦ b\"f\"; False ↦ b\"F\" }}) }}
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = let n : Int = count args in
  host_bind FullAccess Wrote ExitCode (tell (MkS (mke n) (add_int n 40))) (λ_. host_bind FullAccess Wrote ExitCode (say b\".\") (λ_. ends 7))
"))
        .ends(&[(Some(7), "t."), (Some(7), "."), (Some(7), "t."), (Some(7), "F."), (Some(7), "F.")]);
}

/// What is written before the match is written, and then the later field divides by zero.
#[test]
fn a_fault_stays_behind_a_write() {
    Built::new(&format!("{SPLIT}proc tell (s : S) : HostIO FullAccess Wrote visits [FS, Console] = match s {{ MkS A _ ↦ quiet; MkS (B True _) _ ↦ say b\"t\"; MkS (B False _) _ ↦ say b\"f\" }}
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = let n : Int = count args in
  host_bind FullAccess Wrote ExitCode (say b\"first\") (λ_. host_bind FullAccess Wrote ExitCode (tell (MkS (mke n) (div_int 10 n))) (λ_. ends 7))
"))
        .ends(&[(None, "first"), (Some(7), "first"), (Some(7), "firstt"), (Some(7), "firstf"), (Some(7), "firstf")]);
}

/// The program of LANG-NATIVE-NESTED-PATTERN-ARM-UNDER-A-BIND, with arms that do nothing, write
/// once, and call a loop that writes.
#[test]
fn lists_under_a_bind() {
    Built::new("proc turns (l : List Bytes) (first : Bytes) : HostIO FullAccess Wrote visits [FS, Console] = match l {
  Nil ↦ say b\"q\"; Cons b more ↦ host_bind FullAccess Wrote Wrote (say first) (λ_. turns more b) }
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = host_bind FullAccess Wrote ExitCode
  (match args { Nil ↦ quiet; Cons a (Cons b (Cons c rest)) ↦ turns rest c; Cons a (Cons b (Nil)) ↦ say b; Cons a (Nil) ↦ quiet })
  (λ_. host_bind FullAccess Wrote ExitCode (say b\"k\") (λ_. ends 7))
")
        .ends(&[(Some(7), "k"), (Some(7), "k"), (Some(7), "bk"), (Some(7), "qk"), (Some(7), "cqk")]);
}

/// Two fields of one constructor are split, one behind the other.
#[test]
fn two_fields_are_split() {
    Built::new("data D = MkD Bool Int
data S = MkS D D Int
fn mk (n : Int) : S = MkS (MkD (leq_int n 1) n) (MkD (eq_int n 2) 5) (add_int n 30)
proc tell (s : S) : HostIO FullAccess Wrote visits [FS, Console] = match s {
  MkS (MkD True _) (MkD True _) _ ↦ say b\"a\"; MkS (MkD True i) (MkD False j) k ↦ say (match leq_int (add_int i j) k { True ↦ b\"b\"; False ↦ b\"B\" }); MkS (MkD False _) (MkD True _) _ ↦ quiet; MkS (MkD False i) (MkD False _) k ↦ say (match leq_int i k { True ↦ b\"c\"; False ↦ b\"C\" }) }
fn nat (xs : List Bytes) : Nat = match xs { Nil ↦ Zero; Cons _ r ↦ Suc (nat r) }
fn later (k : Nat) (n : Int) : S = match k { Zero ↦ mk n; Suc m ↦ later m (add_int n 1) }
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] =
  host_bind FullAccess Wrote ExitCode (tell (later (nat args) 0)) (λ_. host_bind FullAccess Wrote ExitCode (say b\".\") (λ_. ends 7))
")
        .ends(&[(Some(7), "b."), (Some(7), "b."), (Some(7), "."), (Some(7), "c."), (Some(7), "c.")]);
}

/// `steps` decisions one after another, each on a flag in a record inside a record. `pattern`
/// is the match on the outer one, where FLAGS stands for the inner pattern and STEP for what
/// follows.
fn decided(steps: usize, pattern: &str) -> String {
    let fields = "Bool ".repeat(steps);
    let made = (0..steps).map(|i| format!(" (leq_int (add_int n {i}) 2)"));
    let made = made.collect::<String>();
    let last = "host_bind FullAccess Wrote ExitCode (say b\"end\") (λ_. ends 5)".to_string();
    let go = (0..steps).rev().fold(last, |rest, step| {
        let flags = (0..steps).map(|i| if i == step { " f" } else { " _" });
        let flags = format!("Mk0{}", flags.collect::<String>());
        let decides = format!("match f {{ True ↦ quiet; False ↦ say b\"{step}\" }}");
        let matched = pattern.replace("FLAGS", &flags).replace("STEP", &decides);
        format!("host_bind FullAccess Wrote ExitCode ({matched}) (λ_. {rest})")
    });
    format!(
        "data Flags = Mk0 {fields}
data Options = Mk1 Flags Int
fn nat (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ r ↦ Suc (nat r) }}
fn made (k : Nat) (n : Int) : Options = match k {{ Zero ↦ Mk1 (Mk0{made}) n; Suc m ↦ made m (add_int n 1) }}
proc after (o : Options) : HostIO FullAccess ExitCode visits [FS, Console] = {go}
proc go (args : List Bytes) : HostIO FullAccess ExitCode visits [FS, Console] = after (made (nat args) 0)
"
    )
}

/// RT-NATIVE-ONE-FUNCTION-OF-SORT-IS-TOO-LARGE, AC-2. What follows such a match stood once in
/// each of its arms, so a program doubled with each step: four steps made 2,491,008 octets, and
/// the same matches one inside the other 130,344. The bound is a tenth more than these.
#[test]
fn what_follows_the_match_is_compiled_once() {
    for (steps, wrote) in [
        (2, ["end", "end", "1end", "01end"]),
        (4, ["3end", "23end", "123end", "0123end"]),
    ] {
        let nested = Built::new(&decided(steps, "match o { Mk1 (FLAGS) _ ↦ STEP }"));
        let one_by_one = Built::new(&decided(
            steps,
            "match o { Mk1 flags _ ↦ match flags { FLAGS ↦ STEP } }",
        ));
        for built in [&nested, &one_by_one] {
            built.ends(&wrote.map(|wrote| (Some(5), wrote)));
        }
        let (nested, one_by_one) = (nested.size(), one_by_one.size());
        assert!(
            nested * 10 <= one_by_one * 11,
            "{steps} steps: {nested}, {one_by_one}"
        );
    }
}

/// `count` constructors of the split field, each with a flag that is split and a field behind it.
fn constructors(count: usize) -> String {
    let join = |part: &dyn Fn(usize) -> String, between: &str| {
        (0..count).map(part).collect::<Vec<_>>().join(between)
    };
    let data = join(&|i| format!("C{i} Bool Int"), " | ");
    let arms = join(
        &|i| {
            format!(
                "MkS (C{i} True i) y ↦ add_int i (mul_int y {}); MkS (C{i} False i) y ↦ sub_int (mul_int y {}) i",
                i + 1,
                i + 2
            )
        },
        "; ",
    );
    let made = (1..count).fold("C0 (leq_int n 1) n".to_string(), |other, i| {
        format!(
            "match eq_int n {i} {{ True ↦ C{i} (leq_int n 2) (add_int n {i}); False ↦ {other} }}"
        )
    });
    format!(
        "data E = {data}
data S = MkS E Int
fn make (n : Int) : E = {made}
fn f (s : S) : Int = match s {{ {arms} }}
fn answer (n : Int) : Int = f (MkS (make n) (add_int n 3)){ANSWERS}"
    )
}

/// LANG-NATIVE-NESTED-PATTERN-SPLIT-BEFORE-ITS-OWN-FIELD, AC-3. No arm is copied: each two
/// constructors more add about the same.
#[test]
fn each_constructor_adds_the_same() {
    let sizes = [4, 6, 8].map(|count| {
        let built = Built::new(&constructors(count));
        built.ends(&[3, 10, 19, 24].map(|code| (Some(code), "")));
        built.size()
    });
    let [first, second] = [sizes[1] - sizes[0], sizes[2] - sizes[1]];
    assert!(second * 10 <= first * 12, "{sizes:?}");
}
