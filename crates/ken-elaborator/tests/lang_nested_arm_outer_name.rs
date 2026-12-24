//! After an inner match refines an outer arm's names, the outer scrutinee's
//! name still denotes the outer arm's constructor pattern (spec 34 §3.3), and
//! its value agrees with the types of the pattern's fields.
//! Promise class: durable typed-admission/refusal invariant.
//!
//! MEASURED: each row's verdict, and the value of each call. CLAIMED: the name
//! and the written-out constructor are interchangeable in every inner arm. THE
//! GAP: an inner constructor with a constant index that solves a name bound by
//! the outer arm is still refused, and no row covers it.

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{normalize, Context, KernelError};

// The adjacent indexed-match suite measured a 1,982,464-byte prelude peak.
// Eight MiB states more than fourfold headroom for these nested methods.
const ELABORATION_STACK_BYTES: usize = 8 * 1024 * 1024;

const FIXTURES: &[&str] = &[
    "data Vec (a : Type) : Nat → Type where { VNil : Vec a Zero; VCons : (n : Nat) → a → Vec a n → Vec a (Suc n) }",
    "data Fin : Nat → Type where { FZero : (n : Nat) → Fin (Suc n); FSuc : (n : Nat) → Fin n → Fin (Suc n) }",
    "fn len (n : Nat) (v : Vec Nat n) : Nat = match v { VNil ↦ Zero; VCons m h t ↦ Suc (len m t) }",
    "fn first (n : Nat) (v : Vec Nat n) : Nat = match v { VNil ↦ Zero; VCons m h t ↦ h }",
    "fn val (n : Nat) (x : Fin n) : Nat = match x { FZero _ ↦ Zero; FSuc m i ↦ Suc (val m i) }",
    "fn isz (n : Nat) (x : Fin n) : Bool = match x { FZero m ↦ True; FSuc m i ↦ False }",
    "fn samev (n : Nat) (a : Vec Nat n) (b : Vec Nat n) (e : Equal (Vec Nat n) a b) : Nat = len n a",
    "const one : Nat = Suc Zero",
    "const two : Nat = Suc one",
    "const three : Nat = Suc two",
    "const v0 : Vec Nat Zero = VNil Nat",
    "const v1 : Vec Nat one = VCons Nat Zero three v0",
    "const v2 : Vec Nat two = VCons Nat one two v1",
];

/// An inner match on `u` in the only arm of a match on `v`.
const VECTORS: &str = "(m : Nat) (u : Vec Nat m) (v : Vec Nat (Suc m)) : Nat =";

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

/// `source` declares `t`; each call must normalize to its own `Nat`.
fn accepts(source: &str, calls: &[(&str, &str)]) {
    let source = source.to_string();
    let calls: Vec<(String, String)> = calls
        .iter()
        .map(|(call, value)| (call.to_string(), value.to_string()))
        .collect();
    on_elaboration_stack(move |mut env| {
        let trust = env.env.trusted_base();
        env.elaborate_decl(&source)
            .unwrap_or_else(|error| panic!("expected admission: {source}: {error:?}"));
        for (index, (call, value)) in calls.iter().enumerate() {
            let mut normal = |name: &str, body: &str| {
                let id = env
                    .elaborate_decl(&format!("const {name}{index} : Nat = {body}"))
                    .unwrap_or_else(|error| panic!("{body}: {error:?}"));
                let body = env.env.transparent_body(id).expect("checked const").1;
                normalize(&env.env, &Context::new(), &body)
            };
            assert_eq!(
                normal("got", call),
                normal("want", value),
                "{call} = {value}"
            );
        }
        assert_eq!(env.env.trusted_base(), trust, "{source} adds no trust");
    });
}

fn refusal(source: &str, check: impl FnOnce(&str, ElabError) + Send + 'static) {
    let source = source.to_string();
    on_elaboration_stack(move |mut env| {
        let trust = env.env.trusted_base();
        let error = env
            .elaborate_decl(&source)
            .expect_err("an ill-typed term must be refused");
        check(&source, error);
        assert_eq!(env.env.trusted_base(), trust, "refusal adds no trust");
    });
}

#[test]
fn the_outer_name_is_usable_in_the_first_inner_arm() {
    accepts(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ len (Suc m) v; VCons c i s ↦ Zero }} }}"),
        &[("t Zero v0 v1", "one"), ("t one v1 v2", "Zero")],
    );
}

#[test]
fn the_written_out_constructor_is_usable_in_the_same_place() {
    accepts(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ len (Suc m) (VCons Nat b h r); VCons c i s ↦ Zero }} }}"),
        &[("t Zero v0 v1", "one"), ("t one v1 v2", "Zero")],
    );
}

#[test]
fn the_outer_name_is_usable_in_the_second_inner_arm() {
    accepts(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ Zero; VCons c i s ↦ first (Suc m) v }} }}"),
        &[("t Zero v0 v1", "Zero"), ("t one v1 v2", "two")],
    );
}

#[test]
fn the_outer_name_has_the_type_the_outer_pattern_gives_it() {
    accepts(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ len (Suc b) v; VCons c i s ↦ len (Suc b) v }} }}"),
        &[("t Zero v0 v1", "one"), ("t one v1 v2", "two")],
    );
}

#[test]
fn the_inner_match_may_be_on_another_family() {
    accepts(
        "fn t (m : Nat) (u : Fin m) (v : Vec Nat (Suc m)) : Nat = \
         match v { VCons b h r ↦ match u { FZero k ↦ len (Suc m) v; FSuc k j ↦ first (Suc b) v } }",
        &[("t one (FZero Zero) v2", "two")],
    );
}

#[test]
fn the_outer_match_may_be_on_another_family() {
    accepts(
        "fn t (m : Nat) (u : Fin m) (x : Fin (Suc m)) : Nat = match x { FZero a ↦ Zero; \
         FSuc a j ↦ match u { FZero k ↦ val (Suc m) x; FSuc k l ↦ val (Suc a) x } }",
        &[
            ("t one (FZero Zero) (FZero one)", "Zero"),
            ("t one (FZero Zero) (FSuc one (FZero Zero))", "one"),
        ],
    );
}

#[test]
fn the_outer_name_can_be_returned() {
    accepts(
        "fn t (m : Nat) (u : Vec Nat m) (v : Vec Nat (Suc m)) : Vec Nat (Suc m) = \
         match v { VCons b h r ↦ match u { VNil ↦ v; VCons c i s ↦ v } }",
        &[
            ("first one (t Zero v0 v1)", "three"),
            ("first two (t one v1 v2)", "two"),
        ],
    );
}

#[test]
fn the_outer_name_survives_two_inner_matches() {
    accepts(
        "fn t (m : Nat) (u : Vec Nat m) (w : Vec Nat m) (v : Vec Nat (Suc m)) : Nat = \
         match v { VCons b h r ↦ match u { VNil ↦ match w { VNil ↦ len (Suc m) v }; \
         VCons c i s ↦ match w { VCons d k q ↦ samev (Suc m) v (VCons Nat b h r) Refl } } }",
        &[("t Zero v0 v0 v1", "one"), ("t one v1 v1 v2", "two")],
    );
}

/// The stored type of an outer name is rewritten along with its value. It is
/// read when the name's type is inferred, as a second match on it does; the
/// other rows use the name where its type is already known.
#[test]
fn the_outer_name_can_be_matched_again_in_both_inner_arms() {
    accepts(
        &format!(
            "fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ \
             VNil ↦ match v {{ VCons x y z ↦ y }}; \
             VCons c i s ↦ match v {{ VCons x y z ↦ Suc (len m z) }} }} }}"
        ),
        &[("t Zero v0 v1", "three"), ("t one v1 v2", "two")],
    );
}

#[test]
fn a_premise_about_the_outer_name_is_usable_in_the_inner_arm() {
    accepts(
        "fn t (m : Nat) (u : Vec Nat m) (v : Vec Nat (Suc m)) (p : Equal (Vec Nat (Suc m)) v v) : Nat = \
         match v { VCons b h r ↦ match u { VNil ↦ samev (Suc m) v v p; VCons c i s ↦ samev (Suc m) v v p } }",
        &[("t Zero v0 v1 Refl", "one"), ("t one v1 v2 Refl", "two")],
    );
}

#[test]
fn a_value_whose_type_names_the_outer_name_is_usable_in_the_inner_arm() {
    accepts(
        "fn t (m : Nat) (v : Vec Nat (Suc m)) (u : Vec Nat m) (P : (n : Nat) → Vec Nat n → Type) \
         (p : P (Suc m) v) : P (Suc m) v = match v { VCons b h r ↦ match u { VNil ↦ p; VCons c i s ↦ p } }",
        &[("t one v2 v1 (λn w. Nat) three", "three")],
    );
}

/// The premise is bound before the inner match and names a field that the outer
/// arm bound after it.
#[test]
fn a_premise_may_name_a_field_bound_after_it() {
    accepts(
        "fn t (n : Nat) (x : Fin n) (y : Fin (Suc n)) (p : Equal Bool (isz (Suc n) y) True) : Nat = \
         match y { FZero m ↦ one; FSuc m i ↦ match x { FZero k ↦ Zero; FSuc k j ↦ Zero } }",
        &[("t one (FZero Zero) (FZero one) Proved", "one")],
    );
}

/// The accepted partner of the two refusals below: the equation is true.
#[test]
fn the_outer_name_equals_the_written_out_constructor() {
    accepts(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ Zero; VCons c i s ↦ samev (Suc m) v (VCons Nat b h r) Refl }} }}"),
        &[("t one v1 v2", "two")],
    );
}

#[test]
fn the_outer_name_does_not_equal_a_constructor_over_another_field() {
    for other in ["VCons Nat b h u", "VCons Nat b i r"] {
        refusal(
            &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ Zero; VCons c i s ↦ samev (Suc m) v ({other}) Refl }} }}"),
            |source, error| {
                let ElabError::TypeMismatch { span, .. } = &error else {
                    panic!("expected a refused Refl: {error:?}");
                };
                assert_eq!(&source[span.start..span.end], "Refl", "{error:?}");
            },
        );
    }
}

/// The accepted partner is `the_outer_name_is_usable_in_the_first_inner_arm`,
/// which differs only in the index.
#[test]
fn the_outer_name_is_refused_at_another_index() {
    refusal(
        &format!("fn t {VECTORS} match v {{ VCons b h r ↦ match u {{ VNil ↦ len m v; VCons c i s ↦ Zero }} }}"),
        |_, error| {
            assert!(
                matches!(
                    &error,
                    ElabError::KernelRejected { error, .. }
                        if matches!(error, KernelError::TypeMismatch { .. })
                ),
                "expected the kernel's type mismatch: {error:?}"
            );
        },
    );
}
