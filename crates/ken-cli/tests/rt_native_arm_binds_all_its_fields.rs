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

/// The split stands in a type that calls itself, and the arm computes with the result for the
/// rest: behind the split, in front of it, and for the split field itself, which is of that type.
#[test]
fn an_arm_uses_a_recursive_result() {
    const FIELD: &str = "data U = Ua Bool Int | Ub\n";
    const ENDS: &str = "
fn answer (n : Int) : Int = add_int 20 (mod_int (add_int 200 (mod_int (total (mk n)) 200)) 200)";
    for (functions, codes) in [
        (
            "data L = E | C U Int L
fn mk (n : Int) : L = C (Ua (leq_int n 2) n) 3 (C (Ua (leq_int n 1) 9) n (C Ub 4 E))
fn total (t : L) : Int = match t { E ↦ 1; C (Ua True a) i r ↦ add_int a (total r); C (Ua False a) _ r ↦ sub_int (total r) a; C Ub _ r ↦ total r }",
            [30, 31, 214, 209, 208],
        ),
        (
            "data L = E | C L U Int
fn mk (n : Int) : L = C (C (C E Ub 4) (Ua (leq_int n 1) 9) n) (Ua (leq_int n 2) n) 3
fn total (t : L) : Int = match t { E ↦ 1; C r (Ua True a) i ↦ add_int a (total r); C r (Ua False a) _ ↦ sub_int (total r) a; C r Ub _ ↦ total r }",
            [30, 31, 214, 209, 208],
        ),
        (
            "fn flag (b : Bool) (i : Int) : Int = match b { True ↦ i; False ↦ 1 }
data T = Lf Bool Int | Nd T Bool Int T
fn total (t : T) : Int = match t { Lf True i ↦ i; Lf False i ↦ mul_int i 2; Nd (Lf True a) b i r ↦ flag b (add_int a (add_int i (total r)));
  Nd (Lf False a) True _ r ↦ sub_int (total r) a; Nd (Lf False _) False i _ ↦ i; Nd (Nd x _ _ _) _ i r ↦ add_int i (add_int (total x) (total r)) }
fn mk (n : Int) : T = Nd (Nd (Lf (leq_int n 2) n) (eq_int n 1) 3 (Lf True 5)) (leq_int n 1) n (Nd (Lf (eq_int n 2) 7) (leq_int n 2) 9 (Lf (leq_int n 0) 11))",
            [24, 37, 62, 38, 41],
        ),
    ] {
        answers(&format!("{FIELD}{functions}{ENDS}"), codes.map(Some));
    }
}

/// A list is split as deep as its elements go, and beside that a field of its first element.
#[test]
fn a_list_is_split_several_deep() {
    const LIST: &str = "data U = Ua Bool Int
data L = Le | La U L | Lc Bool
fn nat (n : Int) : Nat = match leq_int n 0 { True ↦ Zero; False ↦ Suc (match leq_int n 1 { True ↦ Zero; False ↦ Suc (match leq_int n 2 { True ↦ Zero; False ↦ Suc Zero }) }) }
fn grow (k : Nat) (i : Int) (t : L) : L = match k { Zero ↦ t; Suc m ↦ grow m (add_int i 1) (La (Ua (leq_int i 1) i) t) }
fn mk (n : Int) : L = grow (nat n) 1 (match eq_int (mod_int n 2) 0 { True ↦ Le; False ↦ Lc (eq_int n 1) })
fn flag (b : Bool) (i : Int) : Int = match b { True ↦ i; False ↦ 1 }
fn answer (n : Int) : Int = add_int 50 (f (mk n))
";
    for (function, codes) in [
        (
            "fn f (s : L) : Int = match s { Le ↦ 1; La _ Le ↦ 3; La (Ua x y) (La _ Le) ↦ flag x y; La _ (La _ (La _ _)) ↦ 14; La _ (La _ (Lc x)) ↦ flag x 12; La _ (Lc _) ↦ 18; Lc x ↦ flag x 21 }",
            [51, 68, 51, 64, 64],
        ),
        (
            "fn f (s : L) : Int = match s { Le ↦ 1; La (Ua _ i) Le ↦ i; La (Ua _ i) (La (Ua _ j) Le) ↦ add_int i j; La _ (La (Ua _ j) (La (Ua _ k) r)) ↦ add_int (mul_int 9 k) (sub_int j (f r)); La _ (La (Ua _ j) (Lc x)) ↦ flag x j; La (Ua _ i) (Lc _) ↦ mul_int i 5; Lc x ↦ flag x 21 }",
            [51, 55, 53, 60, 60],
        ),
    ] {
        answers(&format!("{LIST}{function}"), codes.map(Some));
    }
}

/// The same type, and nothing calls itself. The list is as long as there are arguments.
#[test]
fn an_arm_leaves_the_rest_alone() {
    answers(
        "data U = Ua Bool Int | Ub
data L = E | C U Int L
fn grow (k : Nat) (i : Int) (t : L) : L = match k { Zero ↦ t; Suc m ↦ grow m (add_int i 1) (C (match eq_int i 2 { True ↦ Ub; False ↦ Ua (leq_int i 0) (add_int i 20) }) i t) }
fn total (t : L) : Int = match t { E ↦ 1; C (Ua True a) i r ↦ add_int a i; C (Ua False a) _ r ↦ a; C Ub _ r ↦ 7 }
fn nat (n : Int) : Nat = match leq_int n 0 { True ↦ Zero; False ↦ Suc (match leq_int n 1 { True ↦ Zero; False ↦ Suc (match leq_int n 2 { True ↦ Zero; False ↦ Suc Zero }) }) }
fn answer (n : Int) : Int = total (grow (nat n) 0 E)",
        [Some(1), Some(20), Some(21), Some(7), Some(7)],
    );
}

/// A split inside another one, where the inner arm has one later field. Erasure would give it
/// that field, if the match stood alone.
#[test]
fn an_inner_split_with_one_later_field() {
    answers(
        "data U = Ua Bool
data V = Va Bool U Bool | Vb U U | Vc
data W = Wa Bool | Wb Bool V Bool
fn flag (b : Bool) (i : Int) : Int = match b { True ↦ i; False ↦ 1 }
fn mku (n : Int) : U = Ua (leq_int n 2)
fn mkv (n : Int) : V = match eq_int n 1 { True ↦ Vb (mku n) (mku n); False ↦ match eq_int n 2 { True ↦ Va True (mku n) False; False ↦ Vc } }
fn mkw (n : Int) : W = match eq_int n 4 { True ↦ Wa True; False ↦ Wb (leq_int n 3) (mkv n) (leq_int n 1) }
fn f (w : W) : Int = match w { Wa x ↦ flag x 50; Wb x (Va y (Ua z) _) u ↦ add_int (flag x 10) (add_int (flag y 20) (add_int (flag z 30) (flag u 40)));
  Wb x (Vb (Ua y) (Ua z)) u ↦ add_int (flag x 11) (add_int (flag y 21) (add_int (flag z 31) (flag u 41))); Wb x Vc u ↦ add_int (flag x 12) (flag u 42) }
fn answer (n : Int) : Int = f (mkw n)",
        [Some(54), Some(104), Some(61), Some(13), Some(50)],
    );
}

/// `steps` decisions one after another, each on a flag in a record inside a record. `pattern`
/// is the match on the outer one: FLAGS stands for the inner pattern, LATER for the fields
/// behind it, OTHER for the arms of other constructors, and STEP for what the arm does.
///
/// With `in_a_list` the outer record has one of its own type behind the field, so its
/// constructor has a recursive result.
fn decided(steps: usize, pattern: &str, in_a_list: bool) -> String {
    let fields = "Bool ".repeat(steps);
    let made = (0..steps).map(|i| format!(" (leq_int (add_int n {i}) 2)"));
    let made = made.collect::<String>();
    let last = "host_bind FullAccess Wrote ExitCode (say b\"end\") (λ_. ends 5)".to_string();
    let go = (0..steps).rev().fold(last, |rest, step| {
        let flags = (0..steps).map(|i| if i == step { " f" } else { " _" });
        let flags = format!("Mk0{}", flags.collect::<String>());
        let decides = format!("match f {{ True ↦ quiet; False ↦ say b\"{step}\" }}");
        let (other, later) = if in_a_list {
            ("End ↦ quiet; ", "_ _")
        } else {
            ("", "_")
        };
        let matched = pattern
            .replace("OTHER", other)
            .replace("LATER", later)
            .replace("FLAGS", &flags)
            .replace("STEP", &decides);
        format!("host_bind FullAccess Wrote ExitCode ({matched}) (λ_. {rest})")
    });
    let (data, rest) = match in_a_list {
        true => ("End | Mk1 Flags Int Options", "n End"),
        false => ("Mk1 Flags Int", "n"),
    };
    format!(
        "data Flags = Mk0 {fields}
data Options = {data}
fn nat (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ r ↦ Suc (nat r) }}
fn made (k : Nat) (n : Int) : Options = match k {{ Zero ↦ Mk1 (Mk0{made}) {rest}; Suc m ↦ made m (add_int n 1) }}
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
    let steps = [
        (2, ["end", "end", "1end", "01end"]),
        (4, ["3end", "23end", "123end", "0123end"]),
    ];
    for (steps, wrote, in_a_list) in steps
        .into_iter()
        .flat_map(|(steps, wrote)| [false, true].map(|list| (steps, wrote, list)))
    {
        let [nested, one_by_one] = [
            "match o { OTHERMk1 (FLAGS) LATER ↦ STEP }",
            "match o { OTHERMk1 flags LATER ↦ match flags { FLAGS ↦ STEP } }",
        ]
        .map(|pattern| {
            let built = Built::new(&decided(steps, pattern, in_a_list));
            built.ends(&wrote.map(|wrote| (Some(5), wrote)));
            built.size()
        });
        assert!(
            nested * 10 <= one_by_one * 11,
            "{steps} steps, {in_a_list}: {nested}, {one_by_one}"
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
