//! Inside an arm of a match on a variable, that variable's name denotes the
//! arm's constructor pattern (spec 34 §3.3), also when an enclosing arm has
//! already moved the variable to its own index.
//! Promise class: durable typed-admission/refusal invariant.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{normalize, Context};

// The adjacent indexed-match suite measured a 1,982,464-byte prelude peak.
// Eight MiB states more than fourfold headroom for these nested methods.
const ELABORATION_STACK_BYTES: usize = 8 * 1024 * 1024;

const FIXTURES: &[&str] = &[
    "data Fin : Nat → Type where { FZero : (m : Nat) → Fin (Suc m); FSuc : (m : Nat) → Fin m → Fin (Suc m) }",
    "data Vec (a : Type) : Nat → Type where { VNil : Vec a Zero; VCons : (m : Nat) → a → Vec a m → Vec a (Suc m) }",
    "data Two : Nat → Nat → Type where { MkTwo : (a : Nat) → (b : Nat) → Two (Suc a) (Suc b) }",
    "fn val (n : Nat) (x : Fin n) : Nat = match x { FZero _ ↦ Zero; FSuc m i ↦ Suc (val m i) }",
    "fn first (n : Nat) (v : Vec Nat n) : Nat = match v { VNil ↦ Zero; VCons _ a _ ↦ a }",
    "fn isz (n : Nat) (x : Fin n) : Bool = match x { FZero _ ↦ True; FSuc _ _ ↦ False }",
    "fn same (n : Nat) (a : Fin n) (b : Fin n) (e : Equal (Fin n) a b) : Nat = Suc (val n a)",
    "fn samev (n : Nat) (a : Vec Nat n) (b : Vec Nat n) (e : Equal (Vec Nat n) a b) : Nat = Suc (first n a)",
    "fn samen (a : Nat) (b : Nat) (e : Equal Nat a b) : Nat = a",
    "fn nonz (n : Nat) (a : Fin n) (e : Equal Bool (isz n a) False) : Nat = Suc (val n a)",
    "const three : Nat = Suc (Suc (Suc Zero))",
    "const f0 : Fin three = FZero (Suc (Suc Zero))",
    "const f1 : Fin three = FSuc (Suc (Suc Zero)) (FZero (Suc Zero))",
    "const f2 : Fin three = FSuc (Suc (Suc Zero)) (FSuc (Suc Zero) (FZero Zero))",
];

/// `x` and `y` at one index, and a function that asks for a proof that its
/// two arguments are equal.
const PAIR: &str = "(n : Nat) (x : Fin n) (y : Fin n) \
     (h : (a : Fin n) → (b : Fin n) → Equal (Fin n) a b → Nat) : Nat =";

fn on_elaboration_stack(f: impl FnOnce(ElabEnv) + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(ELABORATION_STACK_BYTES)
        .spawn(move || {
            let mut env = ElabEnv::new().expect("prelude");
            for fixture in FIXTURES {
                env.elaborate_decl(fixture)
                    .unwrap_or_else(|error| panic!("fixture {fixture}: {error:?}"));
            }
            f(env)
        })
        .expect("spawn stated-stack elaboration")
        .join()
        .expect("stated-stack elaboration panicked");
}

/// `source` declares `name`; each call must normalize to its own `Nat`.
fn accepts(env: &mut ElabEnv, name: &str, source: &str, calls: &[(&str, &str)]) {
    let trust = env.env.trusted_base();
    env.elaborate_decl(source)
        .unwrap_or_else(|error| panic!("expected admission: {source}: {error:?}"));
    for (index, (args, expected)) in calls.iter().enumerate() {
        let observed = env
            .elaborate_decl(&format!("const {name}_got{index} : Nat = {name} {args}"))
            .unwrap_or_else(|error| panic!("call {name} {args}: {error:?}"));
        let expected_id = env
            .elaborate_decl(&format!("const {name}_want{index} : Nat = {expected}"))
            .unwrap_or_else(|error| panic!("expected {expected}: {error:?}"));
        let normal = |id| {
            let body = env.env.transparent_body(id).expect("checked const").1;
            normalize(&env.env, &Context::new(), &body)
        };
        assert_eq!(
            normal(observed),
            normal(expected_id),
            "{name} {args} = {expected}"
        );
    }
    assert_eq!(env.env.trusted_base(), trust, "{name} adds no trust");
}

/// The refusal must be the `Refl` in the arm that states a false equation.
fn refuses_refl(env: &mut ElabEnv, source: &str) {
    let trust = env.env.trusted_base();
    let error = env
        .elaborate_decl(source)
        .expect_err("false equation must refuse");
    let ElabError::TypeMismatch { span, .. } = &error else {
        panic!("expected a refused Refl: {error:?}");
    };
    assert_eq!(&source[span.start..span.end], "Refl", "{error:?}");
    assert_eq!(source.matches("Refl").count(), 1, "the row has one Refl");
    assert_eq!(env.env.trusted_base(), trust, "refusal adds no trust");
}

/// The frame's program, in both inner arms. The calls show that the name
/// means the value that was matched, not merely some constructor.
#[test]
fn the_name_is_the_inner_arms_constructor() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            &format!(
                "fn s {PAIR} match x {{ \
                 FZero m ↦ match y {{ FZero _ ↦ h y (FZero m) Refl; FSuc _ j ↦ h y (FSuc m j) Refl }}; \
                 FSuc m i ↦ Zero }}"
            ),
            &[
                ("three f0 f0 (same three)", "Suc Zero"),
                ("three f0 f2 (same three)", "three"),
                ("three f1 f2 (same three)", "Zero"),
            ],
        );
    });
}

/// A premise about `y` follows the name: `g y p` and `g (FSuc m j) p` are one
/// call.
#[test]
fn a_premise_follows_the_name() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (p : Equal Bool (isz n y) False) \
             (g : (a : Fin n) → Equal Bool (isz n a) False → Nat) : Nat = match x { \
             FZero m ↦ match y { FZero _ ↦ Zero; FSuc _ j ↦ samen (g y p) (g (FSuc m j) p) Refl }; \
             FSuc m i ↦ Zero }",
            &[
                ("three f0 f1 Proved (nonz three)", "Suc (Suc Zero)"),
                ("three f0 f2 Proved (nonz three)", "three"),
            ],
        );
    });
}

/// Each source name keeps its own meaning, two enclosing arms deep.
#[test]
fn three_nested_names_stay_apart() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            "fn s (n : Nat) (x : Fin n) (y : Fin n) (z : Fin n) \
             (h : (a : Fin n) → (b : Fin n) → Equal (Fin n) a b → Nat) : Nat = match x { \
             FZero m ↦ match y { \
               FZero _ ↦ match z { FZero _ ↦ h x y Refl; FSuc _ k ↦ h z (FSuc m k) Refl }; \
               FSuc _ j ↦ match z { FZero _ ↦ h y (FSuc m j) Refl; FSuc _ k ↦ h z (FSuc m k) Refl } }; \
             FSuc m i ↦ Zero }",
            &[
                ("three f0 f0 f0 (same three)", "Suc Zero"),
                ("three f0 f1 f0 (same three)", "Suc (Suc Zero)"),
                ("three f0 f1 f2 (same three)", "three"),
            ],
        );
    });
}

/// The family has a parameter, and the constructor has fields besides the
/// index.
#[test]
fn a_parameterized_family_reads_the_same() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            "fn s (n : Nat) (v : Vec Nat n) (w : Vec Nat n) \
             (h : (a : Vec Nat n) → (b : Vec Nat n) → Equal (Vec Nat n) a b → Nat) : Nat = match v { \
             VNil ↦ Zero; \
             VCons m a xs ↦ match w { VCons _ b ys ↦ h w (VCons Nat m b ys) Refl } }",
            &[(
                "(Suc Zero) (VCons Nat Zero Zero (VNil Nat)) (VCons Nat Zero three (VNil Nat)) (samev (Suc Zero))",
                "Suc three",
            )],
        );
    });
}

/// A bare-variable index of the inner scrutinee is renamed with it (34 §3.3).
#[test]
fn an_index_of_the_moved_scrutinee_is_renamed() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            "fn s (n : Nat) (x : Fin n) (k : Nat) (t : Two n k) : Nat = match x { \
             FZero m ↦ match t { MkTwo a b ↦ samen k (Suc b) Refl }; FSuc m i ↦ Zero }",
            &[(
                "three f0 (Suc (Suc Zero)) (MkTwo (Suc (Suc Zero)) (Suc Zero))",
                "Suc (Suc Zero)",
            )],
        );
    });
}

/// The name still has the type that the enclosing arm gave it, so what
/// checked before the rename checks now.
#[test]
fn the_name_keeps_its_outer_type() {
    on_elaboration_stack(|mut env| {
        accepts(
            &mut env,
            "s",
            &format!(
                "fn s {PAIR} match x {{ \
                 FZero m ↦ match y {{ FZero _ ↦ let z : Fin n = y in h z z Refl; \
                 FSuc _ j ↦ match j {{ FZero k ↦ h y y Refl; FSuc k l ↦ val (Suc m) y }} }}; \
                 FSuc m i ↦ Zero }}"
            ),
            &[
                ("three f0 f0 (same three)", "Suc Zero"),
                ("three f0 f1 (same three)", "Suc (Suc Zero)"),
                ("three f0 f2 (same three)", "Suc (Suc Zero)"),
            ],
        );
    });
}

/// The name of one arm is not another constructor, nor the same constructor
/// with another field.
#[test]
fn a_wrong_constructor_is_refused_in_its_arm() {
    on_elaboration_stack(|mut env| {
        for (zero, suc) in [
            ("h y (FSuc m i) Refl", "Zero"),
            ("Zero", "h y (FZero m) Refl"),
            ("Zero", "h y (FSuc m i) Refl"),
        ] {
            refuses_refl(
                &mut env,
                &format!(
                    "fn s {PAIR} match x {{ FZero m ↦ Zero; \
                     FSuc m i ↦ match y {{ FZero _ ↦ {zero}; FSuc _ j ↦ {suc} }} }}"
                ),
            );
        }
    });
}
