//! Implicit instance-head binders use their checked telescope positions.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Level, Term};

const PROBE: &str = "class Probe A { probe_value : Nat }";
const IDX: &str = "data Idx : Nat -> Type where { MkIdx : (n : Nat) -> Idx n }";

fn env_with_probe() -> ElabEnv {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_decl(PROBE).unwrap();
    env
}

fn assert_probe_resolution(env: &mut ElabEnv, requested: &str, registered: &str) {
    let instance = env.class_env.instance_search("Probe", registered).unwrap();
    env.resolution_provenance.clear();
    env.elaborate_decl(&format!(
        "const observed : Nat where Probe ({requested}) = d.probe_value"
    ))
    .unwrap_or_else(|error| panic!("Probe ({requested}): {}: {error}", error.code().as_str()));
    assert!(env
        .resolution_provenance
        .iter()
        .any(|selected| selected.instance_id == instance));
    env.elaborate_decl("theorem observed_result : Equal Nat observed (Suc Zero) = Proved")
        .expect("the dictionary body returns the inferred index");
}

// Durable invariant. MEASURED: a checked application selects the actual
// registered dictionary and its field reduces to the requested index.
// CLAIMED: a fresh family gets a Nat head binder, not just the known Fin.
// GAP: the common fixture covers one closed request, not all heads.
#[test]
fn indexed_head_checks_and_resolves() {
    let mut env = env_with_probe();
    env.elaborate_decl(IDX).unwrap();
    env.elaborate_decl("instance Probe (Idx n) { probe_value = n }")
        .unwrap_or_else(|error| {
            panic!(
                "Idx instance must check; {}: {error}",
                error.code().as_str()
            )
        });
    assert_probe_resolution(&mut env, "Idx (Suc Zero)", "Idx");
}

// Durable invariant. MEASURED: checked sort payloads identify the conflict;
// CLAIMED: repetition requires conversion; GAP: the sorts here are rigid.
#[test]
fn repeated_head_variable_reports_both_incompatible_sorts() {
    let mut env = env_with_probe();
    env.elaborate_decl("data Mixed (A : Type) : Nat -> Type where { MkMixed : Mixed A Zero }")
        .unwrap();
    let error = env
        .elaborate_decl("instance Probe (Mixed same same) { probe_value = Zero }")
        .expect_err("one head variable cannot be both a type and a Nat");
    let nat = Term::IndFormer {
        id: env.globals["Nat"],
        level_args: vec![],
    };
    assert!(
        matches!(&error, ElabError::InstanceHeadSortMismatch { name, first, second, .. }
        if name == "same" && **first == Term::ty(Level::Zero) && **second == nat),
        "{error}"
    );
    assert_eq!(error.code().as_str(), "E0091");
    assert!(error.to_string().contains("`same`"));
}

// Durable invariant. MEASURED: the constrained instance resolves and computes
// with both slots; CLAIMED: a Type binder followed by a Nat index works in a
// constrained instance too; GAP: a dependent domain is tested separately.
#[test]
fn type_parameter_precedes_the_nat_index() {
    let mut env = env_with_probe();
    env.elaborate_file(
        "data Vec (A : Type) : Nat -> Type where { MkVec : Vec A Zero }
         class Seed A { seed : Nat }
         instance Seed Bool { seed = Zero }
         instance Probe (Vec a n) where Seed a { probe_value = n }",
    )
    .unwrap();
    assert_probe_resolution(&mut env, "Vec Bool (Suc Zero)", "Vec");
}

// Durable invariant. The spine must instantiate its final domain with n.
// The checked dictionary application measures dependency, not just ordering.
#[test]
fn later_sort_mentions_the_earlier_index() {
    let mut env = env_with_probe();
    env.elaborate_decl(IDX).unwrap();
    env.elaborate_file(
        "data Nested : (n : Nat) -> Idx n -> Type where { MkNested : Nested Zero (MkIdx Zero) }
         instance Probe (Nested n i) { probe_value = n }",
    )
    .unwrap();
    assert_probe_resolution(&mut env, "Nested (Suc Zero) (MkIdx (Suc Zero))", "Nested");
}

// Durable invariant. A nested application derives its own argument sort.
#[test]
fn nested_application_uses_its_own_telescope() {
    let mut env = env_with_probe();
    env.elaborate_decl(IDX).unwrap();
    env.elaborate_file(
        "data Outer (A : Type) : Type where { MkOuter : A -> Outer A }
         instance Probe (Outer (Idx n)) { probe_value = n }",
    )
    .unwrap();
    assert_probe_resolution(&mut env, "Outer (Idx (Suc Zero))", "Outer");
}

// Durable invariant. A whole-variable head gets the class parameter's sort.
#[test]
fn whole_variable_head_uses_the_class_parameter_kind() {
    let mut env = ElabEnv::new().unwrap();
    env.elaborate_file(
        "class IndexProbe (index : Nat) { probe_value : Nat }
         instance IndexProbe n { probe_value = n }
         const picked : IndexProbe (Suc Zero) = IndexProbe_instance_n (Suc Zero)
         const observed : Nat = picked.probe_value
         theorem observed_result : Equal Nat observed (Suc Zero) = Proved",
    )
    .unwrap();
}

// Durable invariant. Repetition compares sorts by conversion, not syntax.
#[test]
fn repeated_head_variable_accepts_convertible_sorts() {
    let mut env = env_with_probe();
    env.elaborate_file(
        "def IndexAlias = Nat
         data Twin : Nat -> IndexAlias -> Type where { MkTwin : Twin Zero Zero }
         instance Probe (Twin n n) { probe_value = n }",
    )
    .unwrap();
    assert_probe_resolution(&mut env, "Twin (Suc Zero) (Suc Zero)", "Twin");
}

// Durable invariant. The existing catalog's type-parameterized Pair instance
// continues to resolve and distinguish equal and unequal concrete pairs.
#[test]
fn catalog_pair_deceq_checks_and_resolves() {
    let mut env = ElabEnv::new().unwrap();
    let transport = catalog_or::load_core_logic_compare(&mut env);
    catalog_or::expose_core_logic_transport(&mut env, &transport);
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Core.Classes.LawfulClasses")
        .expect("the existing class owner admits the Pair instance");
    let pair = env
        .class_env
        .instance_search("Core.Classes.LawfulClasses.DecEq", "Pair")
        .unwrap();
    env.elaborate_file(
        "import Core.Classes.LawfulClasses (DecEq)
         const same : Bool where DecEq (Pair Bool Bool) =
             d.eq (mk_pair Bool Bool True False) (mk_pair Bool Bool True False)
         const different : Bool where DecEq (Pair Bool Bool) =
             d.eq (mk_pair Bool Bool True False) (mk_pair Bool Bool False False)
         theorem same_result : Equal Bool same True = Proved
         theorem different_result : Equal Bool different False = Proved",
    )
    .unwrap();
    assert!(env
        .resolution_provenance
        .iter()
        .any(|row| row.instance_id == pair));
}

// Durable invariant. A later occurrence cannot impose a sort mentioning a
// parameter that follows this variable in the generalized telescope.
#[test]
fn later_binder_cannot_escape_into_an_earlier_sort() {
    let mut env = env_with_probe();
    env.elaborate_decl(
        "data Forward : Nat -> (A : Type) -> A -> Type where { MkForward : Forward Zero Nat Zero }",
    )
    .unwrap();
    let error = env
        .elaborate_decl("instance Probe (Forward n a n) { probe_value = Zero }")
        .expect_err("the final n would have a sort mentioning later binder a");
    assert!(
        matches!(&error, ElabError::TypeMismatch { reason, .. }
        if reason == "instance head variable `n` has a sort that depends on a non-earlier binder"),
        "{error}"
    );
}
