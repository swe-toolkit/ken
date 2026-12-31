//! RT-NATIVE-NODES-DOUBLE-PER-CONNECTION AC-1: a recursive call that a helper
//! uses more than once runs once per level in a native program, as it does in
//! the interpreter.
//!
//! Each row is one small recursion over the program's arguments. The status
//! packs the lengths of the two lists it returns, so it depends on every
//! level. It starts at 20, clear of the 1 that an exhausted profile exits with.
//! At 19 levels a program that doubles its work needs more than a million
//! boundary nodes, and the profile allows 65,536 (`PROFILE`). On the base each
//! row but the control exits 1 there, except `an_argument_used_inside_a_fold`,
//! which the base refuses to build (`E0079`).
//!
//! LANG-NATIVE-REFINED-CALL-IN-CONSTRUCTOR-SHARED adds the rows built by
//! `refined_walk`: the repeated call stands inside a constructor or a pair, and
//! its premise or the pair's type fits only once a recursive function unfolds.
//!
//! **Promise classes.** That both lanes agree at a depth where doubled work
//! does not fit is a durable invariant (`spec/40-runtime/42-evaluation.md` §2).
//! Each status is a normative compatibility vector, counted from the program.
//!
//! **MEASURED:** the exit status of both lanes at depths 0, 1 and 19, or 0, 1
//! and 3 for a function in a pair.
//! **CLAIMED:** native preparation does not copy a call that leads back into
//! the definition it normalizes. **GAP:** a repeated argument whose value is a
//! function or a host computation is still copied, and no row runs one deep. A
//! recursive result (`recursive result for x`) that is used more than once is in
//! `rt_native_recursive_result_shared`.

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;

use ken_runtime::{RuntimeDeclarationKind, RuntimeProgram};

const PROFILE: &str = "tests/fixtures/rt_native_result_join_phase/profile.json";
const DEEP: usize = 19;

const PRELUDE: &str = r#"program capabilities FS FullAccess

import Capability.Process.Exit (host_pure)

fn units (xs : List Bytes) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons _ rest ↦ Cons Unit MkUnit (units rest) }

fn size (xs : List Unit) : Int =
  match xs { Nil ↦ (0 : Int); Cons _ rest ↦ add_int (1 : Int) (size rest) }

data Out = MkOut (List Unit) (List Unit)

const none : Out = MkOut (Nil Unit) (Nil Unit)

fn first (o : Out) : List Unit = match o { MkOut a _ ↦ a }

fn second (o : Out) : List Unit = match o { MkOut _ b ↦ b }

fn keep (x : Unit) (o : Out) : Out = MkOut (Cons Unit x (first o)) (second o)

proc main (input : ProcessInput) (_caps : ProgramCaps FullAccess) : HostIO FullAccess ExitCode visits [FS] =
  match input {
    MkProcessInput arguments _ _ ↦
      match walk (units arguments) {
        MkOut a b ↦
          host_pure FullAccess ExitCode
            (ExitCode.Failure
              (int_to_uint8_raw
                (add_int (20 : Int) (add_int (size a) (mul_int (10 : Int) (size b))))))
      }
  }
"#;

/// `walk`, whose step is `step` over `x` and `rest`.
fn walk(step: &str) -> String {
    format!(
        "fn walk (xs : List Unit) : Out =\n  match xs {{ Nil ↦ none; Cons x rest ↦ {step} }}\n"
    )
}

struct Built {
    directory: tempfile::TempDir,
    source: PathBuf,
}

fn build(program: &str) -> Built {
    // Under the workspace, so the program finds `catalog/packages` above it.
    let directory = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let source = directory.path().join("program.ken");
    std::fs::write(&source, format!("{PRELUDE}\n{program}")).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("native-build")
        .arg(&source)
        .arg(directory.path().join("artifact"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join(PROFILE))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "native build: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Built { directory, source }
}

/// Both lanes must exit with `20 + lengths(depth)` at each depth.
#[track_caller]
fn assert_lanes_agree(program: &str, lengths: impl Fn(usize) -> usize) {
    assert_lanes_agree_at(program, [0, 1, DEEP], lengths);
}

#[track_caller]
fn assert_lanes_agree_at(program: &str, depths: [usize; 3], lengths: impl Fn(usize) -> usize) {
    let built = build(program);
    for depth in depths {
        let expected = Some(i32::try_from(20 + lengths(depth)).unwrap());
        let arguments = vec!["a"; depth];
        let interpreted = Command::new(env!("CARGO_BIN_EXE_ken"))
            .arg("run")
            .arg(&built.source)
            .arg("--")
            .args(&arguments)
            .output()
            .unwrap();
        assert_eq!(interpreted.status.code(), expected, "depth {depth}: interpreter");
        let native = Command::new(built.directory.path().join("artifact/ken-starter"))
            .args(&arguments)
            .output()
            .unwrap();
        assert_eq!(native.status.code(), expected, "depth {depth}: native");
    }
}

#[test]
fn a_helper_that_uses_its_argument_twice() {
    assert_lanes_agree(&walk("keep x (walk rest)"), |depth| depth);
}

#[test]
fn a_source_let_that_is_read_twice() {
    let step = "let o : Out = walk rest in MkOut (Cons Unit x (first o)) (second o)";
    assert_lanes_agree(&walk(step), |depth| depth);
}

#[test]
fn an_argument_used_in_a_scrutinee_and_in_an_arm() {
    let program = format!(
        "fn choose (x : Unit) (o : Out) : Out =
  match first o {{ Nil ↦ keep x o; Cons _ _ ↦ MkOut (first o) (Cons Unit x (second o)) }}\n\n{}",
        walk("choose x (walk rest)")
    );
    // The innermost level adds to the first list, every other to the second.
    assert_lanes_agree(&program, |depth| {
        if depth == 0 { 0 } else { 1 + 10 * (depth - 1) }
    });
}

/// One use in the text, inside a function that `again` calls twice.
#[test]
fn an_argument_used_once_inside_a_repeated_function() {
    let program = format!(
        "fn again (xs : List Unit) (f : Unit → Out) : Out =
  match xs {{
    Nil ↦ f MkUnit;
    Cons _ rest ↦ MkOut (first (again rest f)) (second (f MkUnit))
  }}

fn repeat (x : Unit) (o : Out) : Out = again (Cons Unit x (Nil Unit)) (λ_. keep x o)\n\n{}",
        walk("repeat x (walk rest)")
    );
    assert_lanes_agree(&program, |depth| depth);
}

/// `repeat` uses its argument in the method of a fold, once per member.
/// The fold is itself an argument that `keep` uses twice, so it is bound too:
/// two copies of it are refused (`E0079`).
#[test]
fn an_argument_used_inside_a_fold() {
    let program = [
        "data Rose = Leaf | Node (List Rose)

fn leaves (xs : List Unit) : List Rose =
  match xs { Nil ↦ Nil Rose; Cons _ rest ↦ Cons Rose Leaf (leaves rest) }

fn tree (xs : List Unit) : Rose =
  match xs { Nil ↦ Leaf; Cons _ _ ↦ Node (leaves xs) }

fn repeat (o : Out) (r : Rose) : Out =
  match r {
    Leaf ↦ o;
    Node members ↦ match members {
      Nil ↦ o;
      Cons _ rest ↦ longer o (recursive result for rest)
    }
  }

fn longer (a : Out) (b : Out) : Out =
  match first a { Nil ↦ b; Cons _ _ ↦ b }\n\n",
        &walk("keep x (repeat (walk rest) (tree rest))"),
    ]
    .concat();
    assert_lanes_agree(&program, |depth| depth);
}

#[test]
fn a_call_inside_a_constructor_argument() {
    let program = format!(
        "data Box = MkBox Out Unit

fn open (b : Box) : Out = match b {{ MkBox o _ ↦ o }}

fn keep_box (x : Unit) (b : Box) : Out = MkOut (Cons Unit x (first (open b))) (second (open b))\n\n{}",
        walk("keep_box x (MkBox (walk rest) x)")
    );
    assert_lanes_agree(&program, |depth| depth);
}

/// `walk` through `go`, which passes its premise on at `Suc k`. The premise has
/// the callee's type `Holds (small (Suc k))` only once `small` unfolds, and
/// `small` is recursive. `bump` reads its argument twice.
fn refined_walk(helpers: &str, step: &str) -> String {
    format!(
        "fn Holds (b : Bool) : Prop = Equal Bool b True

fn small (n : Nat) : Bool = match n {{ Zero ↦ True; Suc m ↦ small m }}

theorem small_holds (n : Nat) : Holds (small n) =
  match n {{ Zero ↦ Proved; Suc m ↦ small_holds m }}

fn count (xs : List Unit) : Nat = match xs {{ Nil ↦ Zero; Cons _ rest ↦ Suc (count rest) }}

fn unary (n : Nat) : List Unit =
  match n {{ Zero ↦ Nil Unit; Suc m ↦ Cons Unit MkUnit (unary m) }}

fn bump (n : Nat) : Nat = match n {{ Zero ↦ Suc n; Suc _ ↦ Suc n }}

{helpers}

fn go (n : Nat) (k : Nat) (p : Holds (small k)) : Nat =
  match n {{ Zero ↦ Zero; Suc m ↦ {step} }}

fn walk (xs : List Unit) : Out =
  MkOut (unary (go (count xs) (Suc Zero) (small_holds (Suc Zero)))) (Nil Unit)\n"
    )
}

#[test]
fn a_refined_call_inside_a_constructor_argument() {
    let program = refined_walk(
        "data Box = MkBox Nat Unit

fn open (b : Box) : Nat = match b { MkBox n _ ↦ n }

fn bump_box (b : Box) : Nat = match open b { Zero ↦ Suc (open b); Suc _ ↦ Suc (open b) }",
        "bump_box (MkBox (go m (Suc k) p) MkUnit)",
    );
    assert_lanes_agree(&program, |depth| depth);
}

#[test]
fn a_refined_call_inside_an_option() {
    let program = refined_walk(
        "fn open (b : Option Nat) : Nat = match b { None ↦ Zero; Some n ↦ n }

fn bump_option (b : Option Nat) : Nat = match open b { Zero ↦ Suc (open b); Suc _ ↦ Suc (open b) }",
        "bump_option (Some Nat (go m (Suc k) p))",
    );
    assert_lanes_agree(&program, |depth| depth);
}

/// The second type is the control: the same pair type, written out.
#[test]
fn a_refined_call_inside_a_pair_whose_type_is_computed() {
    for pair in ["Computed (Suc Zero)", "(a : Nat) × Nat"] {
        let helpers = format!(
            "fn Computed (n : Nat) : Type = match n {{ Zero ↦ (a : Nat) × Nat; Suc m ↦ Computed m }}

fn bump_pair (b : {pair}) : Nat = match (b).1 {{ Zero ↦ Suc (b).1; Suc _ ↦ Suc (b).1 }}"
        );
        let program = refined_walk(&helpers, "bump_pair (go m (Suc k) p, k)");
        assert_lanes_agree(&program, |depth| depth);
    }
}

#[test]
fn a_refined_call_inside_nested_pairs_whose_types_are_computed() {
    let program = refined_walk(
        "fn Inner (n : Nat) : Type = match n { Zero ↦ (a : Nat) × Nat; Suc m ↦ Inner m }

fn Outer (n : Nat) : Type = match n { Zero ↦ (a : Inner (Suc Zero)) × Nat; Suc m ↦ Outer m }

fn bump_pair (b : Outer (Suc Zero)) : Nat =
  match ((b).1).1 { Zero ↦ Suc ((b).1).1; Suc _ ↦ Suc ((b).1).1 }",
        "bump_pair ((go m (Suc k) p, k), k)",
    );
    assert_lanes_agree(&program, |depth| depth);
}

/// A function in a pair is copied to each use, so the depths are small. Its
/// type is computed, and a binding of it would be refused. The second pair type
/// is the first, written out.
#[test]
fn a_function_of_a_computed_type_inside_a_pair_is_not_bound() {
    for pair in ["Computed (Suc Zero)", "(a : Function (Suc Zero)) × Nat"] {
        let helpers = format!(
            "fn Function (n : Nat) : Type = match n {{ Zero ↦ Nat → Nat; Suc m ↦ Function m }}

fn Computed (n : Nat) : Type =
  match n {{ Zero ↦ (a : Function (Suc Zero)) × Nat; Suc m ↦ Computed m }}

fn pick (n : Nat) : Function (Suc Zero) = match n {{ Zero ↦ λx. Suc x; Suc _ ↦ λx. Suc x }}

fn apply_pair (b : {pair}) : Nat =
  match (b).1 Zero {{ Zero ↦ (b).1 Zero; Suc _ ↦ (b).1 Zero }}"
        );
        let program = refined_walk(&helpers, "apply_pair (pick (go m (Suc k) p), k)");
        assert_lanes_agree_at(&program, [0, 1, 3], |depth| depth.min(1));
    }
}

#[test]
fn a_match_on_the_helpers_result() {
    let step = "match keep x (walk rest) { MkOut a b ↦ MkOut a (match b { Nil ↦ Cons Unit x b; Cons _ _ ↦ b }) }";
    assert_lanes_agree(&walk(step), |depth| depth + 10 * depth.min(1));
}

/// `both` cannot see that the function it calls leads back to `walk`.
#[test]
fn a_call_of_an_unknown_function() {
    let program = format!(
        "fn both (n : List Unit) (f : Unit → Out) : Out =
  match n {{
    Nil ↦ let o : Out = f MkUnit in MkOut (Cons Unit MkUnit (first o)) (second o);
    Cons _ rest ↦ both rest f
  }}\n\n{}",
        walk("both (Cons Unit x (Nil Unit)) (λ_. walk rest)")
    );
    assert_lanes_agree(&program, |depth| depth);
}

#[test]
fn a_call_that_returns_through_another_definition() {
    let program = format!(
        "{}
fn other (xs : List Unit) : Out =
  match xs {{ Nil ↦ none; Cons x rest ↦ keep x (walk rest) }}\n",
        walk("keep x (other rest)")
    );
    assert_lanes_agree(&program, |depth| depth);
}

/// `count` recurs, but never into `walk_list`, so copying its result would cost
/// a constant factor at each level. It is bound all the same.
const OUTSIDE_THE_CYCLE: &str = "fn count (xs : List Unit) (o : Out) : Out =
  match xs { Nil ↦ o; Cons _ rest ↦ count rest o }

fn walk_list (xs : List Unit) : List Unit =
  match xs { Nil ↦ Nil Unit; Cons x rest ↦ step x (count rest (MkOut rest xs)) (walk_list rest) }

fn step (x : Unit) (o : Out) (more : List Unit) : List Unit =
  match first o {
    Nil ↦ match second o { Nil ↦ more; Cons _ _ ↦ Cons Unit x more };
    Cons _ _ ↦ match second o { Nil ↦ more; Cons _ _ ↦ Cons Unit x more }
  }

fn walk (xs : List Unit) : Out = MkOut (walk_list xs) (Nil Unit)
";

#[test]
fn a_repeated_call_outside_the_cycle() {
    assert_lanes_agree(OUTSIDE_THE_CYCLE, |depth| depth);
}

fn prepared(program: &str) -> RuntimeProgram {
    use ken_elaborator::compiler_driver::{prepare_native_program_sources, CompilerSource};
    let catalog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let source = CompilerSource::new("src/main.ken", format!("{PRELUDE}\n{program}"))
        .with_roots(vec![catalog]);
    prepare_native_program_sources("ken_program", vec![source])
        .expect("native preparation")
        .runtime_program()
        .clone()
}

/// How many values the body of `name` binds before native lowering.
fn bound_values(program: &RuntimeProgram, name: &str) -> usize {
    let declaration = program
        .declarations
        .iter()
        .find(|declaration| declaration.symbol.ends_with(&format!("::{name}")))
        .unwrap_or_else(|| panic!("no executable declaration {name}"));
    let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
        panic!("{name} has no body");
    };
    format!("{body:?}").matches("Let {").count()
}

/// Durable invariant. MEASURED: the values bound in one prepared body.
/// CLAIMED: a call used more than once is bound once, whether or not it leads
/// back into the definition (`42 §2`), and a call used once is not bound. Uses
/// in two arms of one match count as two. The
/// last assertion is the control: the same reader finds no binding there. GAP:
/// three programs; `rt_native_argument_evaluated_once` reads what is built.
#[test]
fn a_repeated_call_is_bound_wherever_it_leads() {
    for (program, name, bound) in [
        (walk("keep x (walk rest)"), "walk", 1),
        // `step` reads both its second and its third argument in several arms.
        (OUTSIDE_THE_CYCLE.to_string(), "walk_list", 2),
        (walk("MkOut (Cons Unit x (first (walk rest))) (Nil Unit)"), "walk", 0),
    ] {
        assert_eq!(bound_values(&prepared(&program), name), bound, "{program}");
    }
}
