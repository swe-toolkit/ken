//! RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR: a function that native code
//! compiles once may hold a match on a value of the run that answers a `Char`, a
//! record with a proof, or data with a pair in a field.
//!
//! **Source.** `docs/program/issues/RT-NATIVE-KEPT-FUNCTION-MATCH-ANSWERS-A-CHAR.md`
//! and the Architect's ruling `evt_3f33zrn7wfe64`: no spec section says which
//! functions are compiled once. `spec/40-runtime/45-native-backend.md` section 4
//! for the agreement of the lanes.
//!
//! **Promise class.** Durable invariant: each program builds and both lanes end
//! alike. That the chain keeps its functions is a normative vector of the ruling
//! (`ken_elaborator::omega_erasure::kept_functions`).
//!
//! **MEASURED:** the program first ends with the stated status under `ken run`, and
//! then natively, both without output, for operands that take and that miss the arm
//! with the match; and the size of the object file of two chains.
//! **CLAIMED:** native code takes such an answer from the run, so the match asks for
//! no constant; and where native code does not take it, a constant that decides the
//! match is still used. **GAP:** functions on a `Char` or on a pair, which are not
//! compiled once; a quotient, for which a program has no form.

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
        "program capabilities FS AFull

import Capability.Process.Exit (host_pure)

data Style = Plain | Double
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

/// The program builds, and for each argument both lanes end with its status and
/// write nothing. Answers the octets of the object file with the program's own code.
#[track_caller]
fn assert_ends(text: &str, rows: &[(&str, i32)]) -> u64 {
    // Under the workspace, so that the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| -> PathBuf { directory.path().join(name) };
    std::fs::write(path("program.ken"), text).unwrap();
    let built = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .args([path("program.ken"), path("artifact")])
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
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

/// A constant is handed down the chain, and decides the match that answers a `Char`.
/// No function is written out for it: the object is as large as with a number in
/// the place of the `Char`, and not 30 times so.
#[test]
fn a_chain_over_a_char_is_kept() {
    let ends = [("ab", 24), ("abc", 173), ("abcd", 28)];
    let number = by_number("Int", "(1 : Int)", "(2 : Int)");
    let number = assert_ends(&chain(&number, "v m"), &ends);
    let char = assert_ends(&chain(&letter(), "code (v m)"), &ends);
    assert!(char < 2 * number, "{char} octets, and {number}");
}
