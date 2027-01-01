//! LANG-NATIVE-CLASS-WITH-TWO-FIELDS-HANDED-ON: a recursive function takes a pair whose
//! type is a name with arguments, and hands it to its own next call. The dictionary of a
//! class with two or more plain fields is such a pair.
//! LANG-NATIVE-PAIR-BEHIND-A-LET: the pair is given to the function behind a `let`.
//!
//! **Source.** `spec/40-runtime/42-evaluation.md` section 3 (a pair is strict, and a part is
//! read by its place) and `spec/30-surface/33-declarations.md` section 5 (a class is the
//! nested pair of its fields).
//!
//! **Promise class.** Durable invariant, unless a row says otherwise. **MEASURED:** how the
//! interpreter and the native program end, for zero to three arguments. **CLAIMED:**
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
            "program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
fn count (xs : List Bytes) : Nat = match xs {{ Nil ↦ Zero; Cons _ r ↦ Suc (count r) }}
fn weigh (xs : List Int) (w : Int) : Int =
  match xs {{ Nil ↦ 0; Cons h r ↦ add_int (mul_int w h) (weigh r (add_int w 1)) }}
{declarations}
proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [Console] =
  match input {{ MkProcessInput arguments _ _ ↦
    host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (answer (count arguments)))) }}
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
            .args(&["a", "b", "c"][..arguments])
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

    /// Both lanes end with `answers`, for zero, one, two and maybe three arguments.
    #[track_caller]
    fn answers<const N: usize>(&self, name: &str, answers: [i32; N]) {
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
                .args(&["a", "b", "c"][..arguments])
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

// LANG-NATIVE-PAIR-BEHIND-A-LET. A number of the run that a pair uses twice has a name in
// front of the pair. The argument then does not begin as a pair, and its type still comes
// from the function that it is given to.

/// `go` reads `low` at its end and `high` at each step.
const MADE: &str = "
record Two2 { low : Int, high : Int }
fn go (d : Two2) (n : Nat) (acc : Int) : Int =
  match n { Zero ↦ add_int acc d.low; Suc m ↦ go d m (add_int acc d.high) }
fn by (n : Int) : Two2 = { low = mul_int n 3, high = add_int n 4 }";

/// AC-1. Each way to write the argument is a program of its own, so that a refusal names it.
#[test]
fn a_record_made_from_a_number_that_it_reads_twice_is_handed_on() {
    for (name, declarations, answer) in [
        ("a call", "", "go (by (number n)) n 0"),
        (
            "a call with a name",
            "",
            "let d : Two2 = by (number n) in go d n 0",
        ),
        (
            "the number with a name",
            "",
            "let k : Int = number n in go (by k) n 0",
        ),
        (
            "a `let` written there",
            "",
            "go (let k : Int = number n in { low = mul_int k 3, high = add_int k 4 }) n 0",
        ),
    ] {
        made(declarations, answer).answers(name, [3, 12, 23, 36]);
    }
}

/// AC-1. The same with a function between, a plain pair, a `let` in the function that makes
/// the record, and the record under a constructor.
#[test]
fn a_record_behind_a_let_is_handed_on_from_another_function() {
    for (name, declarations, answer) in [
        (
            "in a function",
            "fn all (n : Nat) : Int = go (by (number n)) n 0",
            "all n",
        ),
        (
            "by its parameter",
            "fn all (k : Int) (n : Nat) : Int = go (by k) n 0",
            "all (number n) n",
        ),
        (
            "a plain pair",
            "fn gos (d : (a : Int) × Int) (n : Nat) (acc : Int) : Int =
  match n { Zero ↦ add_int acc d.1; Suc m ↦ gos d m (add_int acc d.2) }
fn bys (n : Int) : (a : Int) × Int = (mul_int n 3, add_int n 4)",
            "gos (bys (number n)) n 0",
        ),
        (
            "a `let` in the maker",
            "fn made (n : Int) : Two2 = let k : Int = add_int n 1 in { low = sub_int (mul_int k 3) 3, high = add_int k 3 }",
            "go (made (number n)) n 0",
        ),
        (
            "under a constructor",
            "fn chosen (o : Option Two2) (n : Nat) : Int = match o { None ↦ 1; Some d ↦ go d n 0 }",
            "chosen (Some Two2 (by (number n))) n",
        ),
    ] {
        made(declarations, answer).answers(name, [3, 12, 23, 36]);
    }
}

fn made(declarations: &str, answer: &str) -> Program {
    Program::new(&format!(
        "{NUMBERS}{MADE}\n{declarations}\nfn answer (n : Nat) : Int = {answer}"
    ))
}

/// AC-2. A `let` in a `let`, a record in a record, a proof in one half, and a type that is a
/// parameter.
#[test]
fn a_pair_behind_a_let_has_parts_of_every_kind() {
    made(
        "fn deep (n : Int) (k : Int) : Two2 =
  let s : Int = add_int (mul_int n n) k in
  let t : Int = add_int (mul_int s s) n in { low = add_int s t, high = sub_int t s }",
        "go (deep (number n) 2) n 0",
    )
    .answers("a `let` in a `let`", [13, 76]);
    made(
        "record Outer { inner : Two2, more : Int }
fn outer (n : Int) : Outer = { inner = by (mul_int n 2), more = add_int n 1 }
fn goo (d : Outer) (n : Nat) (acc : Int) : Int = match n {
  Zero ↦ add_int acc d.inner.low; Suc m ↦ goo d m (add_int acc (add_int d.more d.inner.high)) }",
        "goo (outer (number n)) n 0",
    )
    .answers("a record in a record", [6, 23, 46, 75]);
    made(
        "theorem same (n : Int) : Equal Int n n = Refl
fn gop (d : (p : Two2) × Equal Int p.low p.low) (n : Nat) (acc : Int) : Int = match n {
  Zero ↦ add_int acc d.1.low; Suc m ↦ gop d m (add_int acc d.1.high) }
fn proved (n : Int) : (p : Two2) × Equal Int p.low p.low =
  ({ low = mul_int n 3, high = add_int n 4 }, same (mul_int n 3))",
        "gop (proved (number n)) n 0",
    )
    .answers("a proof in one half", [3, 12, 23, 36]);
    made(
        "fn gog (t : Type) (f : t → Int) (d : Pair t t) (n : Nat) (acc : Int) : Int = match n {
  Zero ↦ add_int acc (f (pair_fst t t d)); Suc m ↦ gog t f d m (add_int acc (f (pair_snd t t d))) }
fn twice (n : Int) : Pair Int Int = mk_pair Int Int (mul_int n 3) (add_int n 4)",
        "gog Int (λx. add_int x 1) (twice (number n)) n 0",
    )
    .answers("a type that is a parameter", [4, 14, 26, 40]);
}

/// The half without a function stays one pair where the other half is passed as an argument
/// of its own, and it may stand behind a `let` too (evt_2amrak7mq4a6f).
#[test]
fn a_half_behind_a_let_beside_a_function_is_handed_on() {
    Program::new(&format!(
        "const Two (a : Type) (b : Type) : Type = (x : a) × b
fn go (d : Two (Int → Int) (Two Int Int)) (n : Nat) : Int =
  match n {{ Zero ↦ d.1 d.2.1; Suc m ↦ add_int d.2.2 (go d m) }}{NUMBERS}
fn answer (n : Nat) : Int =
  go ((λx. add_int x 1), (let v : Int = mul_int (number n) 3 in (v, add_int v v))) n"
    ))
    .answers("a half", [4, 19, 46, 85]);
}

/// AC-1. The function comes out of a data value by a match, so it is a variable where it is
/// called, and the type of its argument comes from its binder. So does the type of an answer
/// that is read in halves. With one number of the run in the pair, no `let` is in front.
#[test]
fn a_function_out_of_a_data_value_takes_and_gives_a_record() {
    for (name, field, first, later, before, call, answers) in [
        (
            "no `let`",
            "Two2 → Int",
            "λp. add_int p.low (mul_int 10 p.high)",
            "λp. p.low",
            "",
            "f { low = k, high = 5 }",
            [51, 2, 3],
        ),
        (
            "a name before the match",
            "Two2 → Int",
            "λp. add_int p.low (mul_int 10 p.high)",
            "λp. p.low",
            "let q : Two2 = { low = k, high = 5 } in ",
            "f q",
            [51, 2, 3],
        ),
        (
            "a `let`",
            "Handler",
            "λp. add_int p.low p.high",
            "λp. p.low",
            "",
            "f (by k)",
            [8, 6, 9],
        ),
        (
            "after another argument",
            "Int → Handler",
            "λi p. add_int i (add_int p.low p.high)",
            "λi p. mul_int i p.low",
            "",
            "f k (by k)",
            [9, 12, 27],
        ),
        (
            "an answer",
            "Int → Two2",
            "λi. { low = i, high = 7 }",
            "λi. { low = add_int i i, high = i }",
            "",
            "add_int (mul_int 10 (f k).low) (f k).high",
            [17, 42, 63],
        ),
    ] {
        made(
            &format!(
                "def Handler = Two2 → Int
data Fn = MkFn ({field})
fn boxed (n : Nat) : Fn = match n {{ Zero ↦ MkFn ({first}); Suc _ ↦ MkFn ({later}) }}
fn act (n : Nat) (k : Int) : Int = {before}match boxed n {{ MkFn f ↦ {call} }}"
            ),
            "act n (number n)",
        )
        .answers(name, answers);
    }
}

/// The type of the function that is called is a name for a function type, also where the
/// pair is a later argument. Or the function is one half of a pair of which the other half
/// is a law, so that the pair stays one parameter.
#[test]
fn a_called_function_has_a_named_type_or_is_a_half_of_a_pair() {
    let two = "const Two (a : Type) (b : Type) : Type = (x : a) × b
fn by (n : Int) : Two Int Int = (mul_int n 3, add_int n 4)";
    Program::new(&format!(
        "{two}{NUMBERS}
const Handler : Type = Two Int Int → Int
fn go (n : Nat) : Handler =
  λp. match n {{ Zero ↦ p.1; Suc m ↦ add_int p.2 (go m (p.1, add_int p.2 1)) }}
fn answer (n : Nat) : Int = go n (by (number n))"
    ))
    .answers("the first argument", [3, 12, 24, 39]);
    Program::new(&format!(
        "{two}{NUMBERS}
const Handler : Type = Two Int Int → Int
const Step : Type = Int → Handler
fn go (n : Nat) : Step =
  λk p. match n {{ Zero ↦ add_int k p.1; Suc m ↦ add_int p.2 (go m (add_int k 1) p) }}
fn answer (n : Nat) : Int = go n 5 (by (number n))"
    ))
    .answers("a later argument", [8, 18, 30, 44]);
    Program::new(&format!(
        "{two}{NUMBERS}
const Pt : Type = Two Int Int
fn total (x : Pt) : Int = add_int x.1 x.2
fn go (n : Nat) (d : (f : Pt → Int) × ((x : Pt) → Equal Int (f x) (f x))) (k : Int) : Int = match n {{
  Zero ↦ d.1 (by k); Suc m ↦ add_int (d.1 (k, 2)) (go m d (add_int k 1)) }}
axiom same : (x : Pt) → Equal Int (total x) (total x)
fn answer (n : Nat) : Int = go n (total, same) (number n)"
    ))
    .answers("a half of a pair", [8, 20, 35]);
}

/// A function that answers a pair is an argument, and its body has the answer's type.
#[test]
fn a_function_that_answers_a_pair_behind_a_let_is_an_argument() {
    made(
        "fn rep (f : Int → Two2) (n : Nat) (acc : Int) : Int =
  match n { Zero ↦ (f acc).low; Suc m ↦ rep f m (add_int acc (f acc).high) }",
        "rep (λx. by x) n (number n)",
    )
    .answers("a function", [3, 24, 72, 180]);
}

/// AC-4, for LANG-NATIVE-PAIR-FROM-A-MATCH-ARM: a pair that is an arm of a match, answered
/// by a recursive function, read in halves, given to a function, put into a list, and with a
/// division in one half behind a constructor.
#[test]
fn a_pair_from_the_arm_of_a_match_is_read_and_handed_on() {
    Program::new(&format!(
        "{NUMBERS}
fn f (n : Nat) (x : Int) : Pair Int Int = match n {{
  Zero ↦ mk_pair Int Int x (add_int x 1); Suc m ↦ f m (add_int x 2) }}
fn arm (x : Int) : Pair Int Int =
  match eq_int x 2 {{ True ↦ mk_pair Int Int x 5; False ↦ mk_pair Int Int x 9 }}
fn half (p : Pair Int Int) : Int = sub_int (mul_int 2 (pair_snd Int Int p)) (pair_fst Int Int p)
fn tag (n : Nat) (k : Int) : List (Pair Int Bool) = match n {{
  Zero ↦ Cons (Pair Int Bool) (mk_pair Int Bool 9 True) (Nil (Pair Int Bool));
  Suc m ↦ Cons (Pair Int Bool) (match eq_int (number m) 1 {{
    True ↦ mk_pair Int Bool 5 False; False ↦ mk_pair Int Bool k (eq_int k 7) }}) (tag m k) }}
fn total (ps : List (Pair Int Bool)) (t : Int) : Int = match ps {{
  Nil ↦ t;
  Cons p r ↦ total r (match pair_snd Int Bool p {{
    True ↦ add_int t (pair_fst Int Bool p); False ↦ sub_int t (pair_fst Int Bool p) }}) }}
fn parts (n : Nat) (k : Int) : List (Pair Int Int) = match n {{
  Zero ↦ Nil (Pair Int Int);
  Suc m ↦ Cons (Pair Int Int) (mk_pair Int Int k (div_int 6 (number m))) (parts m k) }}
fn firsts (ps : List (Pair Int Int)) (t : Int) : Int =
  match ps {{ Nil ↦ t; Cons p r ↦ firsts r (add_int t (pair_fst Int Int p)) }}
fn answer (n : Nat) : Int =
  weigh (Cons Int (pair_snd Int Int (f n 0)) (Cons Int (half (f n 1))
    (Cons Int (half (arm (number n))) (Cons Int (total (tag n 7) 0)
    (Cons Int (firsts (parts n 7) 0) (Nil Int)))))) 1"
    ))
    // 1 + 3·2 + 17·3 + 9·4; 3 + 5·2 + 8·3 + 4·4 + 7·5; 5 + 7·2 + 15·3 + 11·4 + 14·5.
    .answers("arms", [94, 88, 178]);
    Program::new(&format!(
        "{NUMBERS}
const P : Type = Pair Int (Pair Int (List Int))
fn grow (n : Nat) (x : Int) : List Int = match n {{ Zero ↦ Nil Int; Suc m ↦ Cons Int x (grow m x) }}
fn make (n : Nat) (x : Int) : Pair Int (List Int) =
  match n {{ Zero ↦ mk_pair Int (List Int) x (Nil Int); Suc m ↦ make2 m x n }}
fn make2 (m : Nat) (x : Int) (n : Nat) : Pair Int (List Int) = mk_pair Int (List Int) x (grow n x)
fn pairs (n : Nat) (x : Int) : List P = match n {{
  Zero ↦ Nil P;
  Suc m ↦ Cons P (mk_pair Int (Pair Int (List Int)) x (mk_pair Int (List Int) x (grow n x))) (pairs m x) }}
fn head (ps : List P) : Int = match ps {{
  Nil ↦ 3; Cons p _ ↦ weigh (pair_snd Int (List Int) (pair_snd Int (Pair Int (List Int)) p)) 1 }}
fn answer (n : Nat) : Int =
  add_int (weigh (pair_snd Int (List Int) (make n 7)) 1) (mul_int 2 (head (pairs n 5)))"
    ))
    // 0 + 3·2; 7 + 5·2; 7·3 + 5·3·2.
    .answers("a half of a half", [6, 17, 51]);
}
