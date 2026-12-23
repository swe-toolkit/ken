//! RT-INTERP-PAIR-TYPE-CAST. Spec 16 §3.2, pair types, and 42 §3.6: a cast
//! between two pair types evaluates as the kernel reduces it, also where
//! erasure stores a refined value `(x, proof)` as `x`. The same answers run
//! under `ken run` and natively in `ken-cli`.

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval_checked, CheckedNatIds, EvalStore};
use ken_kernel::{normalize, Context, Decl, Term};

const ANSWERS: &str = include_str!("../../ken-cli/tests/fixtures/rt_interp_pair_type_cast.ken");

// Elaborating the 1024-level rows needs more than the evaluation they are
// about, so each has its own thread and size, independent of RUST_MIN_STACK.
const ELABORATION_STACK: usize = 64 * 1024 * 1024;
const EVALUATION_STACK: usize = 2 * 1024 * 1024;

/// Each answer in the fixture and the number the kernel gives it.
const EXPECTED: [(&str, u64); 16] = [
    ("pair_of_data", 1),
    ("pair_with_function", 2),
    ("function_to_pair", 2),
    ("option_of_pair", 2),
    ("nested_pair", 2),
    ("refined_number", 1),
    ("proof_packed", 1),
    ("closed_proof_packed", 1),
    ("dependent_proof", 1),
    ("refined_pair", 2),
    ("refined_pair_function", 2),
    ("option_of_refined_pair", 2),
    ("refined_pair_field", 2),
    ("proof_first", 1),
    ("proof_field", 1),
    ("proof_then_refined_field", 2),
];

fn on_stack<T: Send>(bytes: usize, row: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(bytes)
            .spawn_scoped(scope, row)
            .expect("spawn the row's thread")
            .join()
            .expect("the row panicked")
    })
}

fn elaborate(source: &str) -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude");
    env.elaborate_file(source)
        .unwrap_or_else(|error| panic!("{source}: {error:?}"));
    env
}

fn body<'a>(env: &'a ElabEnv, name: &str) -> (&'a Term, &'a Term) {
    match env.env.lookup(env.globals[name]) {
        Some(Decl::Transparent { body, ty, .. }) => (body, ty),
        other => panic!("{name}: expected a transparent answer, got {other:?}"),
    }
}

/// The interpreter's number, or the start of whatever it gave instead.
fn interpreted(env: &ElabEnv, name: &str) -> Result<String, String> {
    let (body, ty) = body(env, name);
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let value = eval_checked(body, ty, &env.env, &mut store).expect("checked erasure");
    match CheckedNatIds::from_prelude(&env.prelude_env).count(&value) {
        Some(count) => Ok(format!("{count:?}")),
        None => Err(format!("{value:.40?}")),
    }
}

/// The number the kernel's normal form stands for, or `None` when stuck.
fn kernel(env: &ElabEnv, name: &str) -> Option<u64> {
    let mut term = normalize(&env.env, &Context::new(), body(env, name).0);
    let mut count = 0;
    loop {
        match term {
            Term::App(function, argument)
                if matches!(&*function, Term::Constructor { id, .. }
                    if *id == env.prelude_env.suc_id) =>
            {
                count += 1;
                term = *argument;
            }
            Term::Constructor { id, .. } if id == env.prelude_env.zero_id => return Some(count),
            _ => return None,
        }
    }
}

/// Promise: durable invariant. AC-1. MEASURED: sixteen answers, each read
/// through a cast at a pair type or at a type holding one, give the kernel's
/// number. CLAIMED: a cast reads types that describe the stored values. A
/// refinement still typed as a pair changes `refined_pair` and
/// `option_of_refined_pair`; a constructor field whose type is read unerased
/// changes `refined_pair_field`. THE GAP: under a false axiom the interpreter
/// can give a value where the kernel is stuck; no row pins that.
#[test]
fn casts_between_pair_types_give_the_kernels_value() {
    on_stack(ELABORATION_STACK, || {
        let env = elaborate(ANSWERS);
        let found = EXPECTED.map(|(name, _)| (name, kernel(&env, name), interpreted(&env, name)));
        let expected = EXPECTED.map(|(name, n)| (name, Some(n), Ok(n.to_string())));
        assert_eq!(found, expected);
    });
}

/// A pair nested 1024 deep, at a type a recursive function builds, cast by an
/// indexed match. `cell` is one level's type and `made` its value.
fn nested(cell: &str, made: &str, read: &str) -> String {
    let arm = "tower (Suc m) depth";
    format!(
        "\
data Fin : Nat → Type where {{
  FZero : (n : Nat) → Fin (Suc n);
  FSuc : (n : Nat) → Fin n → Fin (Suc n)
}}
fn value (n : Nat) (x : Fin n) : Nat =
  match x {{ FZero m ↦ Zero; FSuc m i ↦ Suc (value m i) }}
fn double (n : Nat) : Nat = match n {{ Zero ↦ Zero; Suc k ↦ Suc (Suc (double k)) }}
fn power (n : Nat) : Nat = match n {{ Zero ↦ Suc Zero; Suc k ↦ double (power k) }}
const five : Nat = Suc (Suc (Suc (Suc (Suc Zero))))
const depth : Nat = Suc (power (double five))
fn WithNat (u : Nat) (a : Type) : Type = (x : a) × Nat
fn Tower (n : Nat) (d : Nat) : Type = match d {{ Zero ↦ Fin n → Nat; Suc k ↦ {cell} }}
fn tower (n : Nat) (d : Nat) : Tower n d =
  match d {{ Zero ↦ λz. value n z; Suc k ↦ {made} }}
fn cast (n : Nat) (x : Fin n) (y : Fin n) : Tower n depth =
  match x {{
    FZero m ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }};
    FSuc m i ↦ match y {{ FZero _ ↦ {arm}; FSuc _ j ↦ {arm} }}
  }}
const two : Nat = Suc (Suc Zero)
const answer : Nat = (cast (Suc two) (FZero two) (FSuc two (FZero (Suc Zero)))).{read}
"
    )
}

/// Promise: durable invariant. MEASURED: a pair of 1025 levels, nested on
/// either side, is cast on a 2 MiB evaluation stack. CLAIMED: the push uses the
/// heap, not native stack per level; run natively it overflows this stack.
/// THE GAP: nesting through a data type's parameter is not covered.
#[test]
fn deeply_nested_pairs_are_cast_on_a_small_stack() {
    for (side, source) in [
        (
            "left",
            nested("WithNat Zero (Tower n k)", "(tower n k, Suc Zero)", "2"),
        ),
        (
            "right",
            nested("(h : Nat) × Tower n k", "(Suc Zero, tower n k)", "1"),
        ),
    ] {
        on_stack(ELABORATION_STACK, || {
            let env = elaborate(&source);
            let value = on_stack(EVALUATION_STACK, || interpreted(&env, "answer"));
            assert_eq!(value, Ok("1".to_owned()), "nested on the {side}");
        });
    }
}
