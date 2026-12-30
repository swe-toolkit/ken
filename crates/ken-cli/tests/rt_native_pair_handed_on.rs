//! LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON: a recursive function takes a pair whose
//! type is a name with arguments, and hands it to its own next call. The dictionary of a
//! class with two or more plain fields is such a pair.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` section 3 (a pair is strict, and a part is
//! read by its place) and `spec/30-surface/33-declarations.md` section 5 (a class is the
//! nested pair of its fields).
//!
//! **Promise class.** Durable invariant, unless a row says otherwise. **MEASURED:** how the
//! interpreter and the native program end, for zero, one and two arguments. **CLAIMED:**
//! native code reads each part of a pair that was handed on from the place where it was put,
//! whatever name the type has, and also when a function is in the pair. **GAP:** the listed
//! types; each part is an `Int`, a `Bool`, a data value of these, a function of `Int`s, or a
//! pair of such parts.

#![cfg(all(target_os = "linux", target_env = "gnu"))]

use std::path::PathBuf;
use std::process::Command;

struct Program {
    folder: tempfile::TempDir,
    source: PathBuf,
}

impl Program {
    /// Exits with `answer n`, where `n : Nat` is the number of its arguments.
    fn new(declarations: &str) -> Self {
        // Under the workspace: `ken run` looks for the catalog above the program.
        let folder = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let source = folder.path().join("program.ken");
        let text = format!(
            "program capabilities FS AFull
import Capability.Process.Exit (host_pure)
fn count (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ r ↦ Suc (count r) }}
fn weigh (xs : List Int) (w : Int) : Int =
  match xs {{ Nil ↦ 0; Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }}
{declarations}
proc main (input : ProcessInput) (_caps : ProgramCaps AFull) : HostIO AFull ExitCode visits [Console] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_pure AFull ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (count arguments)))) }}
"
        );
        std::fs::write(&source, text).unwrap();
        Self { folder, source }
    }

    fn interpreted(&self, arguments: usize) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&self.source)
            .arg("--")
            .args(&["a", "b"][..arguments])
            .output()
            .unwrap()
    }

    /// The native program, or why the build refuses.
    fn built(&self) -> Result<PathBuf, String> {
        ken_cli::build_native_program_with_roots(
            &std::fs::read_to_string(&self.source).unwrap(),
            ken_cli::SourceFormat::Ken,
            &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")],
            "native-program",
            self.folder.path(),
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        )
        .map(|built| built.artifact.executable_path)
        .map_err(|error| error.to_string())
    }

    /// Both lanes end with `answers`, for zero, one and two arguments.
    #[track_caller]
    fn answers(&self, name: &str, answers: [i32; 3]) {
        let native = self
            .built()
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        for (arguments, status) in answers.into_iter().enumerate() {
            let run = self.interpreted(arguments);
            assert_eq!(
                run.status.code(),
                Some(status),
                "{name}, {arguments}: interpreter"
            );
            let run = Command::new(&native)
                .args(&["a", "b"][..arguments])
                .output()
                .unwrap();
            assert_eq!(
                run.status.code(),
                Some(status),
                "{name}, {arguments}: native"
            );
        }
    }
}

/// AC-1. Two numbers, and laws at the first place and between them: a law takes no place at
/// run time. The weights tell the fields apart.
#[test]
fn the_dictionary_of_a_class_with_plain_fields_is_handed_on() {
    Program::new(
        "class Marks a { low : a ; high : a ; weight : Int }
instance Marks Int { low = 2 ; high = 20 ; weight = 7 }
fn cut (a : Type) (d : Marks a) (n : Nat) (xs : List a) : List a =
  match n { Zero ↦ Cons a d.low xs; Suc m ↦ cut a d m (Cons a d.high xs) }
fn heavy (a : Type) (d : Marks a) (n : Nat) : Int =
  match n { Zero ↦ d.weight; Suc m ↦ add_int 1 (heavy a d m) }
fn answer (n : Nat) : Int =
  add_int (heavy Int Marks_instance_Int n) (weigh (cut Int Marks_instance_Int n (Nil Int)) 1)",
    )
    // 2 + 7; 2 + 20·2 + 8; 2 + 20·2 + 20·3 + 9.
    .answers("three fields", [9, 50, 111]);
    Program::new(
        "axiom same : (x : Int) → Equal Int x x
class Marks a { fact : (x : a) → Equal a x x ; low : a ; middle : (x : a) → Equal a x x ; high : a }
instance Marks Int { fact = same ; low = 2 ; middle = same ; high = 50 }
fn cut (a : Type) (d : Marks a) (n : Nat) (xs : List a) : List a =
  match n { Zero ↦ Cons a d.low xs; Suc m ↦ cut a d m (Cons a d.high xs) }
fn answer (n : Nat) : Int = weigh (cut Int Marks_instance_Int n (Nil Int)) 1",
    )
    .answers("laws between the fields", [2, 102, 252]);
}

/// AC-1. Two dictionaries side by side, one with a premise, and one that is a field of
/// another.
#[test]
fn several_dictionaries_are_handed_on_together() {
    Program::new(
        "class Low a { low : a ; next : a }
class High a { high : a ; more : a }
instance Low Int { low = 2 ; next = 3 }
instance High Int { high = 11 ; more = 13 }
fn cut (a : Type) (d : Low a) (e : High a) (n : Nat) (xs : List a) : List a = match n {
  Zero ↦ Cons a d.low (Cons a d.next xs);
  Suc m ↦ cut a d e m (Cons a e.high (Cons a e.more xs)) }
fn answer (n : Nat) : Int = weigh (cut Int Low_instance_Int High_instance_Int n (Nil Int)) 1",
    )
    // 2 + 6; and 11·3 + 13·4 more; and 11·5 + 13·6 more.
    .answers("two classes", [8, 93, 226]);
    Program::new(
        "class Marks a { low : a ; high : a }
class Rich a { base : Marks a ; top : a }
data Box a = MkBox a
instance Marks Int { low = 2 ; high = 20 }
instance Marks (Box a) where Marks a { low = MkBox a d.low ; high = MkBox a d.high }
instance Rich (Box Int) { base = Marks_instance_Box Int Marks_instance_Int ; top = MkBox Int 9 }
fn cut (a : Type) (d : Rich a) (n : Nat) (xs : List a) : List a = match n {
  Zero ↦ Cons a (d.base).low (Cons a d.top xs);
  Suc m ↦ cut a d m (Cons a (d.base).high xs) }
fn numbers (xs : List (Box Int)) : List Int = match xs {
  Nil ↦ Nil Int; Cons x r ↦ Cons Int (match x { MkBox n ↦ n }) (numbers r) }
fn boxes (n : Nat) : List (Box Int) where Rich (Box Int) = cut (Box Int) d n (Nil (Box Int))
fn answer (n : Nat) : Int = weigh (numbers (boxes n)) 1",
    )
    // 2 + 9·2; and 20·3 more; and 20·4 more.
    .answers("a premise, and a dictionary as a field", [20, 80, 160]);
}

/// AC-1. No class is needed: the prelude's `Pair`, and a name of the program's own around
/// itself, whose parts change places from call to call.
#[test]
fn a_pair_behind_a_name_with_arguments_is_handed_on() {
    Program::new(
        "fn both (n : Nat) (p : Pair Int Bool) : Pair Int Bool = match n {
  Zero ↦ p; Suc m ↦ both m (mk_pair Int Bool (add_int (pair_fst Int Bool p) 2) True) }
const Two (a : Type) (b : Type) : Type = (x : a) × b
fn turn (n : Nat) (p : Two (Two Int Int) (Two Bool Int)) : Two (Two Int Int) (Two Bool Int) = match n {
  Zero ↦ p; Suc m ↦ turn m ((p.1.2, add_int p.1.1 5), (True, add_int p.2.2 1)) }
fn start (n : Int) : Two (Two Int Int) (Two Bool Int) = ((n, 20), (False, 3))
fn sum (p : Two (Two Int Int) (Two Bool Int)) : Int =
  add_int (add_int (mul_int 2 p.1.1) p.1.2) (match p.2.1 { True ↦ p.2.2; False ↦ 0 })
fn answer (n : Nat) : Int =
  let p : Pair Int Bool = both n (mk_pair Int Bool 40 False) in
  add_int (sum (turn n (start 40))) (match pair_snd Int Bool p { True ↦ pair_fst Int Bool p; False ↦ 1 })",
    )
    // 100 + 1; 89 + 42; 120 + 44.
    .answers("pairs", [101, 131, 164]);
}

/// AC-0's rows for an answer: a function that recurs also answers such a pair, and a number
/// with a proof, which is stored as the number.
#[test]
fn a_recursive_function_answers_a_pair_behind_a_name_with_arguments() {
    let numbers = "const Two (a : Type) (b : Type) : Type = (x : a) × b
fn number (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ add_int 1 (number m) }
fn list (n : Nat) : List Int = Cons Int 9 (Cons Int (number n) (Cons Int 4 (Nil Int)))";
    Program::new(&format!(
        "{numbers}
fn both (d : Two Int Int) (xs : List Int) : Int = match xs {{
  Nil ↦ sub_int (mul_int 3 d.1) d.2; Cons y r ↦ add_int (mul_int y d.1) (both d r) }}
fn pick (n : Nat) : Two Int Int = match n {{
  Zero ↦ (2, 5); Suc m ↦ match m {{ Zero ↦ (4, 1); Suc _ ↦ pick m }} }}
fn answer (n : Nat) : Int = both (pick n) (list n)"
    ))
    .answers("chosen by a match", [29, 71, 75]);
    Program::new(&format!(
        "{numbers}
fn both (d : Two Int Int) (xs : List Int) : Int = match xs {{
  Nil ↦ sub_int (mul_int 3 d.1) d.2;
  Cons y r ↦ add_int (mul_int y d.1) (both (d.2, add_int d.1 1) r) }}
fn answer (n : Nat) : Int = both (number n, 1) (list n)"
    ))
    .answers("another one at each call", [21, 34, 47]);
    Program::new(&format!(
        "{numbers}
fn Same (n : Int) : Type = (x : Int) × Equal Int x x
axiom same : (x : Int) → Equal Int x x
fn walk (n : Int) (xs : List Int) (s : Same n) : Same n = match xs {{
  Nil ↦ s;
  Cons y r ↦ match leq_int y n {{
    True ↦ walk n r (add_int s.1 y, same (add_int s.1 y));
    False ↦ walk n r (sub_int s.1 1, same (sub_int s.1 1)) }} }}
fn answer (n : Nat) : Int = (walk 5 (list n) (number n, same (number n))).1"
    ))
    .answers("a number with a proof", [5, 7, 9]);
}

/// A field that faults does so though nobody reads it: the pair is strict. The same if its
/// parts are passed as arguments, because a function is beside it.
#[test]
fn a_fault_in_a_field_that_nobody_reads_still_counts() {
    for (first, value, read) in [
        ("low : a", "low = 2", "d.low"),
        ("next : a → a", "next = λx. add_int x 1", "(d.next x)"),
    ] {
        let program = Program::new(&format!(
            "class Marks a {{ {first} ; high : a }}
fn bad (n : Int) : Int = div_int 7 n
instance Marks Int {{ {value} ; high = bad 0 }}
fn cut (a : Type) (d : Marks a) (n : Nat) (x : a) : List a =
  match n {{ Zero ↦ Cons a {read} (Nil a); Suc m ↦ cut a d m x }}
fn answer (n : Nat) : Int = weigh (cut Int Marks_instance_Int n 1) 1"
        ));
        let native = program.built().unwrap();
        let run = program.interpreted(1);
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(
            !run.status.success() && said.contains("zero divisor"),
            "{run:?}"
        );
        let run = Command::new(native).arg("a").output().unwrap();
        let said = String::from_utf8_lossy(&run.stderr);
        assert!(
            !run.status.success() && said.contains("ken native trap"),
            "{run:?}"
        );
    }
}

/// Sorts by the dictionary: `put` and `sorted` hand it on.
const SORTS: &str = "
fn put (a : Type) (d : Before a) (x : a) (xs : List a) : List a = match xs {
  Nil ↦ Cons a x (Nil a);
  Cons y ys ↦ match d.before x y { True ↦ Cons a x (Cons a y ys); False ↦ Cons a y (put a d x ys) } }
fn sorted (a : Type) (d : Before a) (xs : List a) : List a =
  match xs { Nil ↦ Nil a; Cons y ys ↦ put a d y (sorted a d ys) }";

/// `n + 1`, and the list 9, n + 1, 4.
const NUMBERS: &str = "
fn number (n : Nat) : Int = match n { Zero ↦ 1; Suc m ↦ add_int 1 (number m) }
fn three (n : Nat) : List Int = Cons Int 9 (Cons Int (number n) (Cons Int 4 (Nil Int)))";

const AT_MOST: &str = "before = λx y. leq_int x y";

/// AC-1. The class's fields beside `before`, the instance's, and a use of `sorted`.
fn sorts(fields: &str, values: &str) -> Program {
    Program::new(&format!(
        "class Before a {{ {fields} }}
instance Before Int {{ {values} }}{SORTS}{NUMBERS}
fn answer (n : Nat) : Int = weigh (sorted Int Before_instance_Int (three n)) 1"
    ))
}

/// AC-1. Native code has no value for a function, so the parts of a pair that holds one are
/// passed as arguments.
#[test]
fn a_class_with_a_function_and_another_field_is_handed_on() {
    // 1, 4, 9; 2, 4, 9; 3, 4, 9.
    sorts(
        "before : a → a → Bool ; other : Int",
        &format!("{AT_MOST} ; other = 7"),
    )
    .answers("a function and a number", [36, 37, 38]);
}

/// AC-1. A law is a proof argument, which native code leaves out, at any place.
#[test]
fn laws_beside_a_function_are_handed_on() {
    let same = "axiom same : (x : Int) → Equal Bool (leq_int x x) True";
    for (name, fields, values) in [
        (
            "a law between",
            "before : a → a → Bool ; refl : (x : a) → Equal Bool (before x x) True ; other : a",
            format!("{AT_MOST} ; refl = same ; other = 7"),
        ),
        (
            "a law first",
            "refl : (x : a) → Equal a x x ; before : a → a → Bool ; other : a",
            format!("refl = is_itself ; {AT_MOST} ; other = 7"),
        ),
    ] {
        Program::new(&format!(
            "{same}
axiom is_itself : (x : Int) → Equal Int x x
class Before a {{ {fields} }}
instance Before Int {{ {values} }}{SORTS}{NUMBERS}
fn answer (n : Nat) : Int = weigh (sorted Int Before_instance_Int (three n)) 1"
        ))
        .answers(name, [36, 37, 38]);
    }
}

/// AC-1. Two classes side by side, an instance with a premise, and a dictionary that is a
/// field of another one: the parts of the inner pair are arguments too.
#[test]
fn several_dictionaries_with_functions_are_handed_on() {
    Program::new(&format!(
        "class Before a {{ before : a → a → Bool ; low : a }}
class Num a {{ plus : a → a → a ; one : a }}
instance Before Int {{ {AT_MOST} ; low = 3 }}
instance Num Int {{ plus = λx y. add_int x y ; one = 1 }}
fn go (a : Type) (d : Before a) (e : Num a) (xs : List a) : List a = match xs {{
  Nil ↦ Cons a e.one (Nil a);
  Cons y ys ↦ match d.before y d.low {{
    True ↦ go a d e ys; False ↦ Cons a (e.plus y e.one) (go a d e ys) }} }}{NUMBERS}
fn answer (n : Nat) : Int = weigh (go Int Before_instance_Int Num_instance_Int (three n)) 1"
    ))
    // 10, 5, 1: the middle number is at most 3.
    .answers("two classes", [23, 23, 23]);
    Program::new(&format!(
        "class Before a {{ before : a → a → Bool ; low : a }}
class Rich a {{ base : Before a ; high : a }}
data Box a = MkBox a
fn unbox (a : Type) (b : Box a) : a = match b {{ MkBox x ↦ x }}
instance Before Int {{ {AT_MOST} ; low = 3 }}
instance Before (Box a) where Before a {{
  before = λx y. d.before (unbox a x) (unbox a y) ; low = MkBox a d.low }}
instance Rich (Box Int) {{ base = Before_instance_Box Int Before_instance_Int ; high = MkBox Int 8 }}
fn clip (a : Type) (d : Rich a) (xs : List a) : List a = match xs {{
  Nil ↦ Cons a d.high (Cons a (d.base).low (Nil a));
  Cons y ys ↦ match (d.base).before y d.high {{
    True ↦ Cons a y (clip a d ys); False ↦ Cons a d.high (clip a d ys) }} }}
fn boxes (xs : List Int) : List (Box Int) =
  match xs {{ Nil ↦ Nil (Box Int); Cons x r ↦ Cons (Box Int) (MkBox Int x) (boxes r) }}
fn numbers (xs : List (Box Int)) : List Int =
  match xs {{ Nil ↦ Nil Int; Cons x r ↦ Cons Int (unbox Int x) (numbers r) }}{NUMBERS}
fn all (xs : List (Box Int)) : List (Box Int) where Rich (Box Int) = clip (Box Int) d xs
fn answer (n : Nat) : Int = weigh (numbers (all (boxes (three n)))) 1"
    ))
    // 8, n + 1, 4, 8, 3.
    .answers("a premise, and a dictionary as a field", [69, 71, 73]);
}

/// AC-1. Without a class: a record that a function makes from a number of the run. What the
/// number is computed from is computed once, in front of the call. And two functions that
/// call each other.
#[test]
fn a_record_with_a_function_is_handed_on() {
    let record = "record Cmp { before : Int → Int → Bool, other : Int }";
    Program::new(&format!(
        "{record}
fn put (d : Cmp) (x : Int) (xs : List Int) : List Int = match xs {{
  Nil ↦ Cons Int x (Nil Int);
  Cons y ys ↦ match d.before x y {{ True ↦ Cons Int x (Cons Int y ys); False ↦ Cons Int y (put d x ys) }} }}
fn sorted (d : Cmp) (xs : List Int) : List Int =
  match xs {{ Nil ↦ Cons Int d.other (Nil Int); Cons y ys ↦ put d y (sorted d ys) }}
fn by (n : Int) : Cmp = {{ before = λx y. leq_int (add_int x n) (mul_int y 2), other = n }}{NUMBERS}
fn answer (n : Nat) : Int = weigh (sorted (by (number n)) (three n)) 1"
    ))
    .answers("from a number of the run", [51, 54, 57]);
    Program::new(&format!(
        "{record}
fn odd_ones (d : Cmp) (xs : List Int) : List Int = match xs {{
  Nil ↦ Cons Int d.other (Nil Int);
  Cons y ys ↦ match d.before y d.other {{ True ↦ Cons Int y (even_ones d ys); False ↦ even_ones d ys }} }}
fn even_ones (d : Cmp) (xs : List Int) : List Int =
  match xs {{ Nil ↦ Nil Int; Cons y ys ↦ Cons Int d.other (odd_ones d ys) }}{NUMBERS}
fn answer (n : Nat) : Int = weigh (odd_ones {{ {AT_MOST}, other = 5 }} (three n)) 1"
    ))
    // 5, 4.
    .answers("two functions that call each other", [13, 13, 13]);
}

/// AC-1. A dictionary that is another one at each call.
#[test]
fn a_dictionary_may_change_from_call_to_call() {
    Program::new(&format!(
        "class Before a {{ before : a → a → Bool ; other : a }}
instance Before Int {{ {AT_MOST} ; other = 5 }}
fn turned (a : Type) (d : Before a) : Before a = {{ before = λp q. d.before q p, other = d.other }}
fn zig (a : Type) (d : Before a) (xs : List a) : List a = match xs {{
  Nil ↦ Nil a;
  Cons y ys ↦ match d.before y d.other {{
    True ↦ Cons a y (zig a (turned a d) ys); False ↦ Cons a d.other (zig a (turned a d) ys) }} }}{NUMBERS}
fn answer (n : Nat) : Int = weigh (zig Int Before_instance_Int (three n)) 1"
    ))
    // 5, 5, 4.
    .answers("another dictionary at each call", [27, 27, 27]);
}

/// AC-0's third cause: a function that is handed on and that nothing calls has no value
/// either. Of two functions with one type each is used alone, which tells their places
/// apart. The last program has no pair, and its function reads a number of the run.
#[test]
fn a_function_that_nothing_calls_is_handed_on() {
    let before = "before : a → a → Bool";
    let after = "after : a → a → Bool";
    for (name, fields, values, answers) in [
        (
            "the first of two functions",
            format!("{before} ; {after}"),
            format!("{AT_MOST} ; after = λx y. leq_int y x"),
            [36, 37, 38],
        ),
        (
            "the second of two functions, downwards",
            format!("{after} ; {before}"),
            "after = λx y. leq_int x y ; before = λx y. leq_int y x".to_string(),
            [20, 23, 26],
        ),
        (
            "two functions and a number",
            format!("{before} ; is : a → a → Bool ; other : Int"),
            format!("{AT_MOST} ; is = λx y. eq_int x y ; other = 7"),
            [36, 37, 38],
        ),
    ] {
        sorts(&fields, &values).answers(name, answers);
    }
    Program::new(&format!(
        "fn go (n : Nat) (g : Int → Int) : Int = match n {{ Zero ↦ 5; Suc m ↦ add_int 1 (go m g) }}{NUMBERS}
fn answer (n : Nat) : Int = go n (λx. add_int x (number n))"
    ))
    .answers("no pair", [5, 6, 7]);
}

/// A dictionary with a function that is chosen while the program runs is no written pair,
/// and stays refused: native code would have to keep the function. The control is the same
/// program with the choice made before.
#[test]
fn a_pair_with_a_function_that_the_run_chooses_is_refused() {
    let with = |chosen: &str| {
        Program::new(&format!(
            "record Cmp {{ before : Int → Int → Bool, other : Int }}
const up : Cmp = {{ before = λx y. leq_int x y, other = 5 }}
const down : Cmp = {{ before = λx y. leq_int y x, other = 6 }}
fn by (n : Nat) : Cmp = match n {{ Zero ↦ up; Suc _ ↦ down }}
fn below (d : Cmp) (xs : List Int) : Int = match xs {{
  Nil ↦ d.other;
  Cons y ys ↦ match d.before y d.other {{ True ↦ add_int y (below d ys); False ↦ below d ys }} }}{NUMBERS}
fn answer (n : Nat) : Int = below (by {chosen}) (three n)"
        ))
    };
    // 1 + 4 + 5; 2 + 4 + 5; 3 + 4 + 5.
    with("Zero").answers("chosen before", [10, 11, 12]);
    assert!(with("n").built().is_err());
}
