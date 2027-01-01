//! RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR,
//! RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-DATA-OVER-A-VALUE and
//! RT-NATIVE-KEPT-FUNCTION-ANSWER-FIELD-DECIDED-BY-A-FIELD: a function that native
//! code compiles once may hold a match on a value of the run that answers a `Char`,
//! a record with a proof, data with a pair in a field, or data with any parameter,
//! if its fields are such values. An earlier field may decide the type of a field.
//!
//! **Source.** The packages in `docs/program/issues/` and the Architect's rulings
//! `evt_3f33zrn7wfe64`, `evt_2t17ybdwqbb22` and `evt_1n2k6c1ayvnv8`: no spec section
//! says which functions are compiled once. `spec/40-runtime/45-native-backend.md`
//! section 4 for the agreement of the lanes.
//!
//! **Promise class.** Durable invariant: each program builds and both lanes end
//! alike. The refusal in `with_a_need_of_its_own` is a transition sentinel: it goes
//! when native code can take a function from the run in a field that another decides.
//! That the chain keeps its functions is a normative vector of the ruling
//! (`ken_elaborator::omega_erasure::kept_functions`).
//!
//! **MEASURED:** the program first ends with the stated status under `ken run`, and
//! then natively, both without output, for operands that take and that miss the arm
//! with the match; the size of the object file of the chains; and the text of a
//! refused build.
//! **CLAIMED:** native code takes such an answer from the run, so the match asks for
//! no constant; and where native code does not take it, a constant that decides the
//! match is still used. **GAP:** functions on a `Char` or on a pair, which are not
//! compiled once; a quotient, for which a program has no form; data in which one
//! constructor holds a function that the program never makes, which is refused; and a
//! function with a parameter that has a field decided by another, which is not
//! compiled once.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";

/// The large function `f0`: in its fourth arm it answers `special`.
fn large(head: &str, special: &str) -> String {
    let arms = (0..7).rev().fold("n".to_string(), |rest, i| {
        let answer = match i {
            3 => special.to_string(),
            _ => format!("add_int n ({} : Int)", 20 + i),
        };
        format!("match leq_int n ({i} : Int) {{ True ↦ {answer}; False ↦\n    {rest} }}")
    });
    format!("fn {head} (n : Int) : Int =\n    {arms}\n")
}

/// The program exits with `status`, over the length `n` of its argument.
fn exits(functions: &str, status: &str) -> String {
    format!(
        "program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

data Style = Plain | Double
{functions}
fn status (n : Int) : Int = {status}

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {{
    MkProcessInput arguments _ _ ↦ match arguments {{
      Nil ↦ host_pure FullAccess ExitCode ExitCode.Success;
      Cons text _ ↦
        host_pure FullAccess ExitCode (ExitCode.Failure (int_to_uint8_raw (status (bytes_length text))))
    }}
  }}
"
    )
}

/// A match on the number `n` that answers a `ty`.
fn by_number(ty: &str, small: &str, large: &str) -> String {
    format!(
        "fn v (n : Int) : {ty} =
  match leq_int n (2 : Int) {{ True ↦ {small}; False ↦ {large} }}\n"
    )
}

/// The same, decided by `s`.
fn by_style(ty: &str, plain: &str, double: &str) -> String {
    format!(
        "fn v (s : Style) (n : Int) : {ty} =
  match s {{ Plain ↦ {plain}; Double ↦ {double} }}\n"
    )
}

/// `f0` looks at the number `m` of a record, and with it reads a value of the run
/// that `v` answers. The record's other field is a constant that `weight` needs. Both
/// belong to one parameter, so if the first match asks for a constant too, the call
/// is not written out, and native code refuses the function given to `twice`.
fn beside_a_constant(v: &str, read: &str) -> String {
    let functions = format!(
        "data Opts = MkOpts Style Int
fn weight (s : Style) (n : Int) : Int → Int =
  match s {{ Plain ↦ (λx. add_int x n); Double ↦ (λx. mul_int x (2 : Int)) }}
fn twice (g : Int → Int) (k : Nat) (x : Int) : Int =
  match k {{ Zero ↦ g x; Suc less ↦ add_int (g x) (twice g less (add_int x (1 : Int))) }}
{v}{}",
        large(
            "f0 (p : Opts)",
            &format!(
                "match p {{ MkOpts s m ↦ add_int ({read}) (twice (weight s n) (Suc Zero) n) }}"
            )
        )
    );
    exits(&functions, "f0 (MkOpts Double n) n")
}

/// Every call of `f0` gives the constant that decides `v`.
fn decided(v: &str, read: &str) -> String {
    exits(
        &format!("{v}{}", large("f0 (s : Style)", read)),
        "f0 Double n",
    )
}

/// The native build of a program, and the directory that holds it.
fn build(text: &str) -> (tempfile::TempDir, Output) {
    // Under the workspace, so that the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let [program, artifact] = ["program.ken", "artifact"].map(|name| directory.path().join(name));
    std::fs::write(&program, text).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([program, artifact])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    (directory, built)
}

/// The program builds, and for each argument both lanes end with its status and
/// write nothing. Answers the octets of the object file with the program's own code.
#[track_caller]
fn assert_ends(text: &str, rows: &[(&str, i32)]) -> u64 {
    let (directory, built) = build(text);
    let path = |name: &str| -> PathBuf { directory.path().join(name) };
    assert!(built.status.success(), "native build: {built:?}");
    let ended = |run: Output| {
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        (run.status.code(), text(&run.stdout), text(&run.stderr))
    };
    for (argument, status) in rows {
        let interpreted = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(path("program.ken"))
            .args(["--", argument])
            .output()
            .unwrap();
        let stated = (Some(*status), String::new(), String::new());
        assert_eq!(ended(interpreted), stated, "ken run, {argument:?}");
        let native = Command::new(path("artifact/ken-starter"))
            .arg(argument)
            .output()
            .unwrap();
        assert_eq!(ended(native), stated, "native, {argument:?}");
    }
    let object = std::fs::metadata(path("artifact/ken-entrypoint.o")).unwrap();
    object.len()
}

/// `Char` is a number with a proof about it.
const CODE: &str = "fn code (c : Char) : Int = match c { 'a' ↦ (1 : Int); _ ↦ (2 : Int) }\n";

const RECORD: &str = "data R = MkR ";

fn letter() -> String {
    CODE.to_string() + &by_number("Char", "'a'", "'b'")
}

#[test]
fn a_char_beside_a_constant() {
    let source = beside_a_constant(&letter(), "code (v m)");
    assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
}

/// Any proposition, on any type.
#[test]
fn a_restricted_value_beside_a_constant() {
    let v = "def Three = { b : Bytes | Equal Int (bytes_length b) (bytes_length b) }\n".to_string()
        + &by_number("Three", "(b\"abc\", Refl)", "(b\"de\", Refl)");
    let source = beside_a_constant(&v, "bytes_length ((v m).1)");
    assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
}

#[test]
fn a_proof_in_a_field_beside_a_constant() {
    let v = "data Held : Type where { MkHeld : (n : Int) → Equal Int n n → Held }
fn held (h : Held) : Int = match h { MkHeld m _ ↦ m }\n"
        .to_string()
        + &by_number("Held", "MkHeld (1 : Int) Proved", "MkHeld (2 : Int) Proved");
    let source = beside_a_constant(&v, "held (v m)");
    assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
}

/// The proposition is an argument of the family.
#[test]
fn a_proposition_as_a_parameter_beside_a_constant() {
    let truth = "Int (Equal Bool True True)";
    let v = format!(
        "data Box (A : Type) (P : Prop) : Type where {{ MkBox : A → P → Box A P }}
fn held (h : Box {truth}) : Int = match h {{ MkBox x _ ↦ x }}\n"
    ) + &by_number(
        &format!("Box {truth}"),
        &format!("MkBox {truth} n Proved"),
        &format!("MkBox {truth} (2 : Int) Proved"),
    );
    let source = beside_a_constant(&v, "held (v m)");
    assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
}

/// Native code takes the pair where it is read out of the field.
#[test]
fn a_pair_in_a_field_beside_a_constant() {
    let v = format!("{CODE}{RECORD}((x : Char) × Int)\n")
        + &by_number("R", "MkR ('a', n)", "MkR ('b', n)");
    let read = "match v m { MkR p ↦ add_int (code (p.1)) (p.2) }";
    let source = beside_a_constant(&v, read);
    assert_ends(&source, &[("ab", 24), ("abc", 19), ("abcd", 28)]);
}

#[test]
fn a_pair_with_a_proof_first_in_a_field_beside_a_constant() {
    let v = format!("{RECORD}((x : Equal Bool True True) × Int)\n")
        + &by_number("R", "MkR (Proved, n)", "MkR (Proved, (2 : Int))");
    let source = beside_a_constant(&v, "match v m { MkR p ↦ p.2 }");
    assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
}

/// `f0` is given a constant `Style`, which decides the pair, and beside it a tree of
/// the run, whose fold stays. Native code refuses to read this pair from the run, so
/// the fold must not hide that the constant leaves less.
#[test]
fn a_pair_in_a_field_beside_a_fold_of_the_run() {
    let functions = format!(
        "data Rose = MkRose Int (List Rose)
fn tips (t : Rose) : Int = match t {{
  MkRose k kids ↦ match kids {{
    Nil ↦ k;
    Cons x rest ↦ add_int (recursive result for x) (recursive result for rest) }} }}
fn rose (n : Int) (k : Nat) : Rose = match k {{
  Zero ↦ MkRose n (Nil Rose);
  Suc less ↦ MkRose n (Cons Rose (rose (add_int n (1 : Int)) less) (Nil Rose)) }}
fn depth (n : Int) : Nat = match leq_int n (3 : Int) {{ True ↦ Suc Zero; False ↦ Zero }}
data P = MkP Style Rose
{}{}",
        nested(by_style),
        large(
            "f0 (p : P)",
            &format!("match p {{ MkP s t ↦ add_int (tips t) ({NESTED}) }}")
        )
    );
    let source = exits(&functions, "f0 (MkP Double (rose n (depth n))) n");
    assert_ends(&source, &[("ab", 24), ("abc", 13), ("abcd", 28)]);
}

/// A pair in a pair, in a field.
fn nested(v: impl Fn(&str, &str, &str) -> String) -> String {
    let plain = "MkR ((n, (1 : Int)), (3 : Int))";
    let double = "MkR (((2 : Int), n), (3 : Int))";
    format!("{RECORD}((x : (y : Int) × Int) × Int)\n") + &v("R", plain, double)
}

const NESTED: &str = "match v s n { MkR q ↦ add_int ((q.1).2) (q.2) }";

/// Native code refuses each of these answers, or how it is read, if it comes from
/// the run. The constant that decides it is still used.
mod decided_by_a_constant {
    use super::*;

    #[test]
    fn a_pair() {
        let v = by_style("(x : Int) × Int", "(n, (1 : Int))", "((2 : Int), n)");
        let source = decided(&v, "let p = v s n in add_int (p.1) (p.2)");
        assert_ends(&source, &[("ab", 24), ("abc", 5), ("abcd", 28)]);
    }

    #[test]
    fn a_pair_with_a_proof_first() {
        let v = by_style(
            "(x : Equal Bool True True) × Int",
            "(Proved, n)",
            "(Proved, (2 : Int))",
        );
        let source = decided(&v, "(v s n).2");
        assert_ends(&source, &[("ab", 24), ("abc", 2), ("abcd", 28)]);
    }

    #[test]
    fn a_pair_in_a_pair_in_a_field() {
        let source = decided(&nested(by_style), NESTED);
        assert_ends(&source, &[("ab", 24), ("abc", 6), ("abcd", 28)]);
    }

    #[test]
    fn a_pair_after_a_number_in_a_field() {
        let v = format!("{RECORD}((x : Int) × ((y : Int) × Int))\n")
            + &by_style(
                "R",
                "MkR (n, ((1 : Int), (3 : Int)))",
                "MkR ((2 : Int), (n, (3 : Int)))",
            );
        let read = "match v s n { MkR p ↦ add_int (p.1) ((p.2).1) }";
        assert_ends(&decided(&v, read), &[("ab", 24), ("abc", 5), ("abcd", 28)]);
    }

    #[test]
    fn a_function_in_a_field() {
        let function = "(Int → Int)";
        let v = "fn sum (g : Int → Int) (k : Nat) (x : Int) : Int =
  match k { Zero ↦ g x; Suc less ↦ add_int (g x) (sum g less (add_int x (1 : Int))) }\n"
            .to_string()
            + &by_style(
                &format!("Option {function}"),
                &format!("None {function}"),
                &format!("Some {function} (λx. add_int x n)"),
            );
        let read = "match v s n { None ↦ (1 : Int); Some g ↦ sum g (Suc Zero) n }";
        assert_ends(&decided(&v, read), &[("ab", 24), ("abc", 13), ("abcd", 28)]);
    }

    #[test]
    fn a_float_in_a_field() {
        let v = format!("{RECORD}Float Int\n") + &by_style("R", "MkR 1.5 n", "MkR 2.5 (2 : Int)");
        let source = decided(&v, "match v s n { MkR _ x ↦ x }");
        assert_ends(&source, &[("ab", 24), ("abc", 2), ("abcd", 28)]);
    }

    /// Controls: native code also takes these from the run, and may leave the call.
    /// The `Char` changes at each turn of a recursion.
    #[test]
    fn a_char_that_a_recursion_changes() {
        let v = CODE.to_string()
            + "fn w (k : Nat) (c : Char) : Int = match k { Zero ↦ code c;
  Suc less ↦ add_int (code c) (w less (match c { 'a' ↦ 'b'; _ ↦ 'a' })) }\n"
            + &by_style("Char", "'a'", "'b'");
        let source = decided(&v, "w (Suc (Suc Zero)) (v s n)");
        assert_ends(&source, &[("ab", 24), ("abc", 5), ("abcd", 28)]);
    }

    /// The restricted record is rebuilt at each turn, with its fields exchanged.
    #[test]
    fn a_restricted_record_that_a_recursion_rebuilds() {
        let v = format!(
            "{RECORD}Int Int
def S = {{ r : R | Equal Bool True True }}
fn w (k : Nat) (x : S) : Int = match k {{ Zero ↦ match x.1 {{ MkR a b ↦ a }};
  Suc less ↦ match x.1 {{ MkR a b ↦ add_int b (w less (MkR b a, Proved)) }} }}\n"
        ) + &by_style(
            "S",
            "(MkR n (1 : Int), Proved)",
            "(MkR (2 : Int) n, Proved)",
        );
        let source = decided(&v, "w (Suc (Suc Zero)) (v s n)");
        assert_ends(&source, &[("ab", 24), ("abc", 7), ("abcd", 28)]);
    }
}

/// Data with a parameter that no field holds as it stands.
const TAG: &str = "data Tag (n : Int) : Type where { MkTag : Int → Tag n }
const three : Int = 3\n";

const NUMBER_IN_TAG: &str = "fn number_in (t : Tag three) : Int = match t { MkTag x ↦ x }\n";

fn tagged() -> String {
    format!("{TAG}{NUMBER_IN_TAG}")
        + &by_number("Tag three", "MkTag three n", "MkTag three (2 : Int)")
}

/// What `b` decides about a field.
const PICK: &str = "fn Sel (b : Bool) : Type = match b { True ↦ Int; False ↦ Int → Int }
data Pick (b : Bool) : Type where { MkPick : Sel b → Pick b }\n";

/// What `F` decides about a field.
const WRAP: &str = "data Wrap (F : Type → Type) : Type where { MkWrap : F Int → Wrap F }\n";

/// The answer has a parameter that says nothing, or something, about its fields. Native
/// code takes the fields from the run, so the match asks for no constant.
mod data_over_a_value {
    use super::*;

    /// `read` takes the number out of the answer. The answer with a small operand is
    /// made with it, the other one with a 2.
    #[track_caller]
    fn builds(definitions: &str, ty: &str, make: impl Fn(&str) -> String, read: &str) {
        let v = format!("{definitions}fn number_in (t : {ty}) : Int = {read}\n")
            + &by_number(ty, &make("n"), &make("(2 : Int)"));
        let source = beside_a_constant(&v, "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    #[test]
    fn a_number() {
        let source = beside_a_constant(&tagged(), "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    #[test]
    fn a_nat() {
        builds(
            "data NatTag (n : Nat) : Type where { MkTag : Int → NatTag n }\n",
            "NatTag Zero",
            |x| format!("MkTag Zero {x}"),
            "match t { MkTag x ↦ x }",
        );
    }

    #[test]
    fn a_constructor() {
        builds(
            "data StyleTag (s : Style) : Type where { MkTag : Int → StyleTag s }\n",
            "StyleTag Plain",
            |x| format!("MkTag Plain {x}"),
            "match t { MkTag x ↦ x }",
        );
    }

    #[test]
    fn a_function() {
        builds(
            "data Under (f : Int → Int) : Type where { MkUnder : Int → Under f }
fn same (x : Int) : Int = x\n",
            "Under same",
            |x| format!("MkUnder same {x}"),
            "match t { MkUnder x ↦ x }",
        );
    }

    /// The field is an `Option Int`.
    #[test]
    fn a_type_constructor() {
        builds(
            WRAP,
            "Wrap Option",
            |x| format!("MkWrap Option (Some Int {x})"),
            "match t { MkWrap x ↦ match x { None ↦ (1 : Int); Some y ↦ y } }",
        );
    }

    /// Native code has no value for a `Float`, and needs none.
    #[test]
    fn a_type_that_no_field_holds() {
        builds(
            "data Ghost (a : Type) : Type where { MkGhost : Int → Ghost a }\n",
            "Ghost Float",
            |x| format!("MkGhost Float {x}"),
            "match t { MkGhost x ↦ x }",
        );
    }

    /// The field is an `Int`.
    #[test]
    fn a_value_that_decides_the_type_of_a_field() {
        builds(
            PICK,
            "Pick True",
            |x| format!("MkPick True {x}"),
            "match t { MkPick x ↦ x }",
        );
    }

    #[test]
    fn a_number_with_a_proof_about_it_in_a_field() {
        builds(
            "const three : Int = 3
data Near (n : Int) : Type where { MkNear : (x : Int) → Equal Int n n → Near n }\n",
            "Near three",
            |x| format!("MkNear three {x} Proved"),
            "match t { MkNear x _ ↦ x }",
        );
    }

    #[test]
    fn a_list_of_data_over_a_number() {
        builds(
            TAG,
            "List (Tag three)",
            |x| format!("Cons (Tag three) (MkTag three {x}) (Nil (Tag three))"),
            "match t { Nil ↦ (1 : Int); Cons first _ ↦ match first { MkTag x ↦ x } }",
        );
    }

    /// One family twice, with two arguments.
    #[test]
    fn data_over_a_number_in_data_over_another() {
        builds(
            "data Both (n : Int) (a : Type) : Type where { MkBoth : a → Both n a }
const three : Int = 3
const four : Int = 4\n",
            "Both three (Both four Int)",
            |x| format!("MkBoth three (Both four Int) (MkBoth four Int {x})"),
            "match t { MkBoth inner ↦ match inner { MkBoth x ↦ x } }",
        );
    }

    /// The parameter is known only when the program runs.
    #[test]
    fn a_value_of_the_run() {
        let v = "data Told (b : Bool) : Type where { MkTold : Int → Told b }
fn number_in (b : Bool) (t : Told b) : Int = match t { MkTold x ↦ x }
fn make (b : Bool) (n : Int) : Told b =
  match b { True ↦ MkTold True n; False ↦ MkTold False (2 : Int) }\n"
            .to_string()
            + &by_number(
                "Int",
                "number_in (leq_int n (2 : Int)) (make (leq_int n (2 : Int)) n)",
                "(2 : Int)",
            );
        let source = beside_a_constant(&v, "v m");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    /// Nine families of one name stand around the number, and none of them grows.
    #[test]
    fn a_list_nested_nine_deep() {
        let nested = |depth| (0..depth).fold("Int".to_string(), |ty, _| format!("(List {ty})"));
        let [whole, inner, innermost] = [9, 8, 7].map(nested);
        let v = format!(
            "fn number_in (t : {whole}) : Int = match t {{ Nil ↦ (1 : Int); Cons _ _ ↦ (2 : Int) }}\n"
        ) + &by_number(
            &whole,
            &format!("Cons {inner} (Nil {innermost}) (Nil {inner})"),
            &format!("Nil {inner}"),
        );
        let source = beside_a_constant(&v, "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 15), ("abcd", 28)]);
    }
}

/// The type of a field of the answer is a match on an earlier field, so nobody knows it
/// while the program is compiled.
mod a_field_decided_by_another {
    use super::*;

    /// `Dp`, whose last field is `yes` or `no`, as its first field says.
    pub fn data(yes: &str, no: &str) -> String {
        format!(
            "fn Sel (b : Bool) : Type = match b {{ True ↦ {yes}; False ↦ {no} }}
data Dp : Type where {{ MkDp : (b : Bool) → Int → Sel b → Dp }}
fn number_in (t : Dp) : Int = match t {{ MkDp _ x _ ↦ x }}\n"
        )
    }

    pub fn number_or_bytes() -> String {
        data("Int", "Bytes") + &by_number("Dp", "MkDp True n n", "MkDp False (2 : Int) b\"q\"")
    }

    /// Native code takes the field from the run, so the match asks for no constant.
    #[test]
    fn a_number_or_bytes() {
        let source = beside_a_constant(&number_or_bytes(), "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    /// The type calls itself, and so stands in its own arm.
    #[track_caller]
    fn builds_with_a_type_that_calls_itself(row: &str, one: &str) {
        let v = format!(
            "data Both a b = MkBoth a b
fn Row (k : Nat) : Type = match k {{ Zero ↦ Int; Suc j ↦ {row} }}
data Dp : Type where {{ MkDp : (k : Nat) → Int → Row k → Dp }}
fn number_in (t : Dp) : Int = match t {{ MkDp _ x _ ↦ x }}\n"
        ) + &by_number(
            "Dp",
            "MkDp Zero n n",
            &format!("MkDp (Suc Zero) (2 : Int) {one}"),
        );
        let source = beside_a_constant(&v, "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    #[test]
    fn a_type_that_is_its_own_arm() {
        builds_with_a_type_that_calls_itself("Row j", "n");
    }

    #[test]
    fn a_type_that_calls_itself_in_a_field() {
        builds_with_a_type_that_calls_itself("Both Int (Row j)", "(MkBoth Int Int n n)");
    }

    /// Controls: native code does not take these fields from the run. Each builds because
    /// the match still asks for the constant that decides it, and every call gives it.
    #[test]
    fn a_function_in_data_that_a_constant_decides() {
        let v = "data Step = MkStep (Int → Int)\n".to_string()
            + &data("Step", "Int")
            + &by_style(
                "Dp",
                "MkDp True n (MkStep (λx. add_int x n))",
                "MkDp False (2 : Int) n",
            );
        let source = decided(&v, "number_in (v s n)");
        assert_ends(&source, &[("ab", 24), ("abc", 2), ("abcd", 28)]);
    }

    #[test]
    fn a_float_that_a_constant_decides() {
        let v = data("Float", "Int") + &by_style("Dp", "MkDp True n 1.5", "MkDp False (2 : Int) n");
        let source = decided(&v, "number_in (v s n)");
        assert_ends(&source, &[("ab", 24), ("abc", 2), ("abcd", 28)]);
    }

    /// Native code refuses the match in `got` where `b` is known only to the run.
    #[test]
    fn a_field_read_by_its_type_that_a_constant_decides() {
        let v = data("Int", "Bytes")
            + "fn got (b : Bool) : Sel b → Int =
  match b { True ↦ (λx. x); False ↦ (λy. bytes_length y) }
fn length_in (t : Dp) : Int = match t { MkDp b _ s ↦ got b s }\n"
            + &by_style("Dp", "MkDp True n n", "MkDp False (2 : Int) b\"qq\"");
        let source = decided(&v, "length_in (v s n)");
        assert_ends(&source, &[("ab", 24), ("abc", 2), ("abcd", 28)]);
    }
}

/// Twelve families over a number, each with two fields of the one below. Asked about
/// once for each field that holds it, the lowest would be asked about 4096 times.
mod many_small_types {
    use super::*;

    #[track_caller]
    fn builds(level: impl Fn(usize, usize) -> String) {
        let families: String = (1..=12).map(|at| level(at, at - 1)).collect();
        let v = format!(
            "const three : Int = 3
data D0 (p : Int) : Type where {{ MkD0 : Int → D0 p }}
{families}data Hold = MkHold Int (Option (D12 three))
fn number_in (t : Hold) : Int = match t {{ MkHold x _ ↦ x }}\n"
        ) + &by_number(
            "Hold",
            "MkHold n (None (D12 three))",
            "MkHold (2 : Int) (None (D12 three))",
        );
        let source = beside_a_constant(&v, "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }

    #[test]
    fn two_fields_of_one_constructor() {
        builds(|at, below| {
            format!(
                "data D{at} (p : Int) : Type where {{ MkD{at} : D{below} p → D{below} p → D{at} p }}\n"
            )
        });
    }

    /// The number of the family below is another variable in each constructor.
    #[test]
    fn two_constructors_with_a_number_of_their_own() {
        builds(|at, below| {
            format!(
                "data D{at} (p : Int) : Type where {{
  MkD{at} : (k : Int) → D{below} k → D{at} p; MkE{at} : (k : Int) → D{below} k → D{at} p }}\n"
            )
        });
    }
}

/// Beside a constant that decides another match, each of these answers still asks for
/// one of its own. So the call is not written out, and the function that is given to
/// `twice` is chosen while the program runs.
mod with_a_need_of_its_own {
    use super::*;

    fn source(definitions: &str, ty: &str, small: &str, large: &str, read: &str) -> String {
        let v = format!("{definitions}fn number_in (t : {ty}) : Int = {read}\n")
            + &by_number(ty, small, large);
        beside_a_constant(&v, "number_in (v m)")
    }

    /// The program builds, and for a length of three it ends with `status`.
    #[track_caller]
    fn taken(status: i32, [definitions, ty, small, large, read]: [&str; 5]) {
        let source = source(definitions, ty, small, large, read);
        assert_ends(&source, &[("ab", 24), ("abc", status), ("abcd", 28)]);
    }

    #[test]
    fn a_function_in_a_field() {
        taken(
            19,
            [
                "data Holds (a : Type) : Type where { MkHolds : a → Holds a }\n",
                "Holds (Int → Int)",
                "MkHolds (Int → Int) (λx. add_int x n)",
                "MkHolds (Int → Int) (λx. x)",
                "match t { MkHolds g ↦ g (5 : Int) }",
            ],
        );
    }

    #[test]
    fn a_function_that_a_value_decides() {
        taken(
            19,
            [
                PICK,
                "Pick False",
                "MkPick False (λx. add_int x n)",
                "MkPick False (λx. x)",
                "match t { MkPick g ↦ g (5 : Int) }",
            ],
        );
    }

    #[test]
    fn a_function_that_a_type_constructor_decides() {
        taken(
            19,
            [
                &format!("const Reader (a : Type) : Type = Int → a\n{WRAP}"),
                "Wrap Reader",
                "MkWrap Reader (λx. add_int x n)",
                "MkWrap Reader (λx. x)",
                "match t { MkWrap g ↦ g (5 : Int) }",
            ],
        );
    }

    #[test]
    fn a_function_that_another_field_decides() {
        let source = source(
            "fn Sel (b : Bool) : Type = match b { True ↦ Int; False ↦ Int → Int }
data Dp : Type where { MkDp : (b : Bool) → Int → Sel b → Dp }\n",
            "Dp",
            "MkDp True n n",
            "MkDp False (2 : Int) (λx. x)",
            "match t { MkDp _ x _ ↦ x }",
        );
        let (_directory, built) = build(&source);
        assert_eq!(built.status.code(), Some(1), "{built:?}");
        let text = String::from_utf8_lossy(&built.stderr);
        let refusal = "a closure cannot cross the boundary";
        assert!(text.contains(refusal), "{text}");
    }

    /// The type calls itself with another number each time, so the walk over its arms ends
    /// by its bound, and the answer counts as one that asks for a constant.
    #[test]
    fn a_type_that_calls_itself_with_an_argument_that_grows() {
        taken(
            16,
            [
                &format!(
                    "{TAG}data Both a b = MkBoth a b
fn Row (n : Int) (k : Nat) : Type =
  match k {{ Zero ↦ Int; Suc j ↦ Both (Tag n) (Row (add_int n (1 : Int)) j) }}
fn Rows (k : Nat) : Type = Row three k
data Dp : Type where {{ MkDp : (k : Nat) → Int → Rows k → Dp }}\n"
                ),
                "Dp",
                "MkDp Zero n n",
                "MkDp (Suc Zero) (2 : Int) (MkBoth (Tag three) Int (MkTag three n) n)",
                "match t { MkDp _ x _ ↦ x }",
            ],
        );
    }

    /// `F1 t` holds an `F2 (Both t t)`, and so on, so the argument of the last family
    /// has 2^`families` nodes, and the walk over the fields ends by its bound.
    fn growing(families: usize) -> [String; 4] {
        let mut definitions = "data Shape = Point | Both Shape Shape\n".to_string();
        for at in (1..=families).rev() {
            let more = match at + 1 {
                next if next <= families => {
                    format!("; More{at} : Int → F{next} (Both t t) → F{at} t")
                }
                _ => String::new(),
            };
            definitions += &format!(
                "data F{at} (t : Shape) : Type where {{ Stop{at} : Int → F{at} t{more} }}\n"
            );
        }
        [
            definitions + "data Hold = MkHold Int (F1 Point)\n",
            "MkHold n (Stop1 Point n)".into(),
            "MkHold (2 : Int) (More1 Point n (Stop2 (Both Point Point) n))".into(),
            "match t { MkHold x _ ↦ x }".into(),
        ]
    }

    #[test]
    fn families_whose_argument_grows() {
        let [definitions, small, large, read] = growing(14);
        taken(16, [&definitions, "Hold", &small, &large, &read]);
    }

    /// Four such families stay below the bound.
    #[test]
    fn a_few_families_whose_argument_grows_are_taken() {
        let [definitions, small, large, read] = growing(4);
        let v = format!("{definitions}fn number_in (t : Hold) : Int = {read}\n")
            + &by_number("Hold", &small, &large);
        let source = beside_a_constant(&v, "number_in (v m)");
        assert_ends(&source, &[("ab", 24), ("abc", 16), ("abcd", 28)]);
    }
}

/// Seven functions, of which each calls the one below twice.
fn chain(v: &str, read: &str) -> String {
    let mut functions = v.to_string() + &large("f0 (m : Int)", &format!("add_int m ({read})"));
    for link in 1..=6 {
        let below = link - 1;
        functions += &large(
            &format!("f{link} (m : Int)"),
            &format!("add_int (f{below} m n) (f{below} m (add_int n (1 : Int)))"),
        );
    }
    exits(&functions, "mod_int (f6 (3 : Int) n) (200 : Int)")
}

/// A constant is handed down the chain, and decides the match that answers a `Char`, a
/// `Tag` or data with a field that another decides. No function is written out for it: the object is as large as with a number
/// in its place, and not 30 times so.
#[test]
fn a_chain_over_a_char_or_data_is_kept() {
    let ends = [("ab", 24), ("abc", 173), ("abcd", 28)];
    let number = by_number("Int", "(1 : Int)", "(2 : Int)");
    let number = assert_ends(&chain(&number, "v m"), &ends);
    for (v, read) in [
        (letter(), "code (v m)"),
        (tagged(), "number_in (v m)"),
        (
            a_field_decided_by_another::number_or_bytes(),
            "number_in (v m)",
        ),
    ] {
        let other = assert_ends(&chain(&v, read), &ends);
        assert!(other < 2 * number, "{other} octets, and {number}");
    }
}
