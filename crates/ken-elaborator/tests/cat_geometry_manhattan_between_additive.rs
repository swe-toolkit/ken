//! Spec 67 §30. Embedded clients from the reviewed waypoint-additivity seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv};
use ken_kernel::{Decl, GlobalId, Term};

const NAT_BOX: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "manhattan_between_additive";
const PRIVATE: [&str; 4] = [
    "axis_distance_from_zero",
    "axis_distance_ordered",
    "axis_distance_between_zero",
    "axis_distance_between",
];

const OPEN: &str = r#"
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Point, MkPoint, MkBox, hull, contains, manhattan,
   manhattan_between_additive)

theorem manhattan_between_additive_open
      (a : Point) (b : Point) (c : Point)
    : CatalogIsTrue (contains (hull (MkBox a a) (MkBox c c)) b)
      → Equal Nat
          (manhattan a c)
          (add (manhattan a b) (manhattan b c)) =
  λwithin. manhattan_between_additive a b c within
"#;

const MIXED: &str = r#"
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox
  (Point, MkPoint, MkBox, hull, contains, manhattan,
   manhattan_between_additive)

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const three : Nat = Suc two
const five : Nat = Suc (Suc (Suc (Suc (Suc zero))))

const a : Point = MkPoint zero three
const c : Point = MkPoint two zero
const b : Point = MkPoint one one

theorem waypoint_is_in_coordinate_hull :
  CatalogIsTrue (contains (hull (MkBox a a) (MkBox c c)) b) = Proved

theorem endpoint_box_does_not_contain_waypoint :
  Equal Bool (contains (MkBox a c) b) False = Proved

theorem mixed_direct_distance_is_five :
  Equal Nat (manhattan a c) five = Proved

theorem mixed_first_leg_is_three :
  Equal Nat (manhattan a b) three = Proved

theorem mixed_second_leg_is_two :
  Equal Nat (manhattan b c) two = Proved

theorem mixed_split_by_public_law :
  Equal Nat
    (manhattan a c)
    (add (manhattan a b) (manhattan b c)) =
  manhattan_between_additive a b c Proved
"#;

const OUTSIDE_VALUES: &str = r#"
const outside : Point = MkPoint three one

theorem outside_point_is_not_in_coordinate_hull :
  Equal Bool
    (contains (hull (MkBox a a) (MkBox c c)) outside)
    False = Proved

theorem outside_direct_distance_is_five :
  Equal Nat (manhattan a c) five = Proved

theorem outside_first_leg_is_five :
  Equal Nat (manhattan a outside) five = Proved

theorem outside_second_leg_is_two :
  Equal Nat (manhattan outside c) two = Proved

"#;

const OUTSIDE_CLAIM: &str = r#"
theorem false_outside_split_claim :
  Equal Nat
    (manhattan a c)
    (add (manhattan a outside) (manhattan outside c)) = Proved
"#;

const NO_PREMISE: &str = r#"
theorem refused_without_containment
      (a : Point) (b : Point) (c : Point)
    : Equal Nat
        (manhattan a c)
        (add (manhattan a b) (manhattan b c)) =
  manhattan_between_additive a b c
"#;

const MIXED_COORDINATES: &str = r#"
theorem first_corner_coordinates : Equal Point a (MkPoint Zero (Suc (Suc (Suc Zero)))) = Refl
theorem second_corner_coordinates : Equal Point c (MkPoint (Suc (Suc Zero)) Zero) = Refl
theorem waypoint_coordinates : Equal Point b (MkPoint (Suc Zero) (Suc Zero)) = Refl
"#;

const OUTSIDE_COORDINATES_AND_SUM: &str = r#"
theorem outside_coordinates : Equal Point outside (MkPoint (Suc (Suc (Suc Zero))) (Suc Zero)) = Refl

theorem outside_sum_is_seven : Equal Nat
  (add (manhattan a outside) (manhattan outside c)) (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))) = Proved
"#;

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn nat_box() -> (ElabEnv, Vec<GlobalId>) {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust set must be populated");
    let owned = env
        .elaborate_module_from_roots(&roots, NAT_BOX)
        .expect("NatBox must roots-load");
    let after = trusted(&env);
    assert_eq!(before, after, "NatBox must add no trusted GlobalIds");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "no trusted ID belongs to NatBox"
    );
    eprintln!(
        "NatBox trusted GlobalIds: {} → {}, zero owned",
        before.len(),
        after.len()
    );
    (env, owned)
}

fn checked(env: &mut ElabEnv, source: &str, label: &str) -> Vec<GlobalId> {
    let before = trusted(env);
    let ids = env
        .elaborate_file(source)
        .unwrap_or_else(|error| panic!("{label} must check: {error:?}"));
    assert_eq!(before, trusted(env), "{label} must add no trusted ID");
    ids
}

fn body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to the checked unit"
    );
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must be Transparent");
    };
    body
}

fn law_arguments<'a>(mut term: &'a Term, law: GlobalId, row: &str) -> Vec<&'a Term> {
    let mut arguments = Vec::new();
    while let Term::App(fun, arg) = term {
        arguments.push(arg.as_ref());
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "{row} must apply the owned NatBox law"
    );
    arguments.reverse();
    arguments
}

fn mixed_prefix(env: &mut ElabEnv) -> Vec<GlobalId> {
    let ids = checked(env, MIXED, "mixed orientation through the public law");
    checked(env, MIXED_COORDINATES, "independent literal point controls");
    ids
}

fn refuses(env: &mut ElabEnv, source: &str, label: &str) {
    let parsed = parse_decls(source).expect("the isolated refusal fixture parses");
    let [SourceDecl::TheoremDecl { name, .. }] = parsed.as_slice() else {
        panic!("expected one theorem for {label}");
    };
    assert_eq!(name, label);
    let refusal = env.elaborate_file(source).expect_err(label);
    eprintln!("{label} refused (observed diagnostic): {refusal:?}");
}

/// Durable invariant. MEASURED: a provider-first load preserves the exact
/// trust set, the four checked helpers are not importable, and an open
/// client applies the owned law to three variables and its hypothesis.
/// CLAIMED: the guarded theorem is usable without exposing its helpers or
/// adding trust. THE GAP: existing provider trust remains inherited.
#[test]
fn open_client_uses_owned_law_and_nat_box_adds_no_trust() {
    let (mut env, owned) = nat_box();
    let qualified = format!("{NAT_BOX}.{LAW}");
    body(&env, &owned, &qualified);
    let law = env.globals[&qualified];
    let mut family = BTreeSet::from([law]);
    for helper in PRIVATE {
        let name = format!("{NAT_BOX}.{helper}");
        body(&env, &owned, &name);
        assert!(
            family.insert(env.globals[&name]),
            "distinct identity for {name}"
        );
        let import = format!("import {NAT_BOX} ({helper})");
        parse_decls(&import).expect("private helper import fixture parses");
        let refusal = env
            .elaborate_file(&import)
            .expect_err("private NatBox helper must not import");
        eprintln!("{name} is not importable (observed diagnostic): {refusal:?}");
    }
    let ids = checked(&mut env, OPEN, "open between application");
    let mut proof = body(&env, &ids, "manhattan_between_additive_open");
    for binder in ["a", "b", "c", "within"] {
        let Term::Lam(_, next) = proof else {
            panic!("open client must abstract {binder}")
        };
        proof = next;
    }
    let arguments = law_arguments(proof, law, "open client");
    assert!(
        matches!(
            &arguments[..],
            [Term::Var(3), Term::Var(2), Term::Var(1), Term::Var(0)]
        ),
        "open client must pass a, b, c and within in order"
    );
}

/// Durable invariant. MEASURED: literal mixed-orientation points give
/// hull=True, direct box=False, and distances 5, 3 and 2. The checked
/// split cites the owned law on those points. CLAIMED: the hull premise
/// admits this waypoint where the narrower premise does not. THE GAP:
/// this is one finite case rather than a proof of all orientations.
#[test]
fn mixed_orientation_split_applies_the_law_under_hull_containment() {
    let (mut env, _) = nat_box();
    let ids = mixed_prefix(&mut env);
    let proof = body(&env, &ids, "mixed_split_by_public_law");
    let law = env.globals[&format!("{NAT_BOX}.{LAW}")];
    let arguments = law_arguments(proof, law, "mixed split");
    let [a, b, c, _within] = arguments.as_slice() else {
        panic!("mixed split must pass all four arguments")
    };
    for (term, point) in [(a, "a"), (b, "b"), (c, "c")] {
        let point_id = env.globals[point];
        assert!(ids.contains(&point_id));
        assert!(
            matches!(term, Term::Const { id, .. } if *id == point_id),
            "mixed split must pass {point}"
        );
    }
    eprintln!(
        "mixed orientation: hull contains the waypoint, direct box does not; 5 = 3 + 2 by the law"
    );
}

/// Durable invariant. MEASURED: literal outside coordinates give a false
/// containment test and distances 5 versus 5+2. The isolated false split
/// is rejected. CLAIMED: this waypoint does not split the endpoint
/// distance. THE GAP: this does not characterize all outside waypoints or
/// prescribe a diagnostic or proof form.
#[test]
fn outside_waypoint_does_not_split_the_distance() {
    let (mut env, _) = nat_box();
    mixed_prefix(&mut env);
    checked(
        &mut env,
        OUTSIDE_VALUES,
        "outside containment and distances",
    );
    checked(
        &mut env,
        OUTSIDE_COORDINATES_AND_SUM,
        "outside coordinates and independently expected sum",
    );
    eprintln!("outside waypoint: direct 5, legs 5 + 2 = 7");
    refuses(&mut env, OUTSIDE_CLAIM, "false_outside_split_claim");
}

/// Durable invariant. MEASURED: a fresh prefix checks the open guarded
/// citation; a separate bare equality citing the same law without the
/// premise is rejected. CLAIMED: this law requires a containment proof.
/// THE GAP: this does not rule out other proofs at particular points or
/// impose any diagnostic on a missing argument.
#[test]
fn same_form_open_twin_without_the_premise_is_rejected() {
    let (mut env, _) = nat_box();
    checked(&mut env, OPEN, "fresh accepted open prefix");
    refuses(&mut env, NO_PREMISE, "refused_without_containment");
}
