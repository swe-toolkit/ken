//! NatBox hull-intersection bound (Spec 67 §29), checked against the
//! Architect's AC-0 clients without depending on the separate CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.area_hull_intersect_bound";
const PRIVATE_HELPERS: [&str; 16] = [
    "axis_meet_span_left",
    "axis_meet_span_right",
    "axis_span_join_meet",
    "sub_join_meet",
    "sub_join_low",
    "add_sub_after",
    "leq_nat_eq_left",
    "leq_nat_suc_add_lift",
    "leq_nat_add_cancel_r",
    "span_product_bound",
    "excess_hull_bound",
    "add_two_after",
    "excess_product_bound",
    "hull_product_expand",
    "corner_excess_bound",
    "corner_product_expand",
];

const PREFIX: &str = r#"
import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue, leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (Box, MkPoint, MkBox, area, hull, intersect, area_hull_intersect_bound)

theorem bound_open (b : Box) (c : Box)
    : CatalogIsTrue (leq_nat (add (area b) (area c)) (add (area (hull b c)) (area (intersect b c)))) =
  area_hull_intersect_bound b c

const cell_low : Box = MkBox (MkPoint Zero Zero) (MkPoint Zero Zero)
const cell_high : Box = MkBox (MkPoint (Suc (Suc Zero)) (Suc (Suc Zero))) (MkPoint (Suc (Suc Zero)) (Suc (Suc Zero)))
const square_low : Box = MkBox (MkPoint Zero Zero) (MkPoint (Suc Zero) (Suc Zero))
const square_mid : Box = MkBox (MkPoint (Suc Zero) (Suc Zero)) (MkPoint (Suc (Suc Zero)) (Suc (Suc Zero)))

theorem disjoint_cells_slack
    : CatalogIsTrue (leq_nat (add (area cell_low) (area cell_high)) (add (area (hull cell_low cell_high)) (area (intersect cell_low cell_high)))) =
  Proved

theorem disjoint_cells_hull_nine : Equal Nat (area (hull cell_low cell_high)) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero))))))))) = Proved

theorem disjoint_cells_meet_zero : Equal Nat (area (intersect cell_low cell_high)) Zero = Proved

theorem overlap_squares_slack
    : CatalogIsTrue (leq_nat (add (area square_low) (area square_mid)) (add (area (hull square_low square_mid)) (area (intersect square_low square_mid)))) =
  Proved

theorem overlap_meet_one : Equal Nat (area (intersect square_low square_mid)) (Suc Zero) = Proved
"#;

const TWIN: &str = r#"
theorem dropped_meet_twin
    : CatalogIsTrue (leq_nat (add (area square_low) (area square_low)) (area (hull square_low square_low))) =
  Proved
"#;

// Establish the actual operand values, not just that each inequality happens
// to hold. In particular, overlap alone does not distinguish a dropped meet.
const AREA_VALUES: &str = r#"
const four : Nat = Suc (Suc (Suc (Suc Zero)))
const eight : Nat = add four four
const nine : Nat = Suc eight
const ten : Nat = Suc nine

theorem disjoint_sum_two
    : Equal Nat (add (area cell_low) (area cell_high)) (Suc (Suc Zero)) = Proved

theorem disjoint_bound_nine
    : Equal Nat (add (area (hull cell_low cell_high)) (area (intersect cell_low cell_high))) nine =
  Proved

theorem overlap_sum_eight : Equal Nat (add (area square_low) (area square_mid)) eight = Proved

theorem overlap_hull_nine : Equal Nat (area (hull square_low square_mid)) nine = Proved

theorem overlap_bound_ten
    : Equal Nat (add (area (hull square_low square_mid)) (area (intersect square_low square_mid))) ten =
  Proved
"#;

const TIGHT_CONTROL: &str = r#"
theorem identical_sum_eight : Equal Nat (add (area square_low) (area square_low)) (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))) = Proved

theorem identical_hull_four : Equal Nat (area (hull square_low square_low)) (Suc (Suc (Suc (Suc Zero)))) = Proved

theorem identical_meet_four : Equal Nat (area (intersect square_low square_low)) (Suc (Suc (Suc (Suc Zero)))) = Proved

theorem with_meet_tight
    : CatalogIsTrue (leq_nat (add (area square_low) (area square_low)) (add (area (hull square_low square_low)) (area (intersect square_low square_low)))) =
  Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn checked_body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a checked Transparent body");
    };
    body
}

fn cites(body: &Term, dependency: GlobalId) -> bool {
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Durable invariant. MEASURED: the law and sixteen helpers have distinct
/// owned checked bodies; the helpers refuse selective import; the exact
/// inherited trust set persists. CLAIMED: NatBox exports the area bound
/// without adding trust. THE GAP: this does not discharge inherited trust
/// or enumerate other private NatBox declarations.
#[test]
fn area_bound_is_owned_checked_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    assert_eq!(after, before, "NatBox adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatBox owns no trusted identity"
    );
    eprintln!(
        "NatBox trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    let body = checked_body(&env, &owned, LAW);
    assert!(cites(
        body,
        env.globals["Algorithm.Geometry.NatBox.span_product_bound"]
    ));
    let mut identities = BTreeSet::from([env.globals[LAW]]);
    for helper in PRIVATE_HELPERS {
        let name = format!("{PACKAGE}.{helper}");
        checked_body(&env, &owned, &name);
        assert!(
            identities.insert(env.globals[&name]),
            "different identities for {name}"
        );
        match env.elaborate_file(&format!("import {PACKAGE} ({helper})")) {
            Err(ElabError::UnboundName {
                name: unbound,
                span,
            }) => {
                assert_eq!(unbound, name);
                eprintln!("{name} refuses selective import at {span:?}");
            }
            other => panic!("{name} must stay unimportable: {other:?}"),
        }
    }
}

fn check_prefix() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let ids = env.elaborate_file(PREFIX).expect("the AC-0 prefix checks");
    assert_eq!(trusted(&env), before, "the AC-0 client adds no trust");
    (env, ids)
}

fn assert_open_application(mut term: &Term, law: GlobalId) {
    for param in ["b", "c"] {
        let Term::Lam(_, inner) = term else {
            panic!("bound_open must abstract {param}");
        };
        term = inner;
    }
    for (index, param) in ["c", "b"].into_iter().enumerate() {
        let Term::App(fun, arg) = term else {
            panic!("bound_open must pass {param} to the owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "bound_open must pass the open variable {param} in order"
        );
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "bound_open must apply the exact owned law"
    );
}

/// Durable invariant. MEASURED: the open row applies the imported law to
/// both inputs, and independent computations give 2 ≤ 9 and 8 ≤ 10 with
/// meet areas 0 and 1. CLAIMED: those finite cases exercise slack, not a
/// restatement of the generic proof. THE GAP: both would also satisfy a
/// hull-only bound, so the tight case is needed to test the meet operand.
#[test]
fn open_client_applies_the_law_and_closed_controls_show_slack() {
    let (mut env, ids) = check_prefix();
    let law = env.globals[LAW];
    assert_open_application(checked_body(&env, &ids, "bound_open"), law);
    for name in [
        "disjoint_cells_slack",
        "disjoint_cells_hull_nine",
        "disjoint_cells_meet_zero",
        "overlap_squares_slack",
        "overlap_meet_one",
    ] {
        assert!(
            !cites(checked_body(&env, &ids, name), law),
            "{name} checks independently of the law"
        );
    }
    env.elaborate_file(AREA_VALUES)
        .expect("slack controls must retain the independently checked 2 vs 9 and 8 vs 10 areas");
    eprintln!(
        "AC-0 client: {} declarations; disjoint 2 vs 9, overlap 8 vs 10",
        ids.len()
    );
}

fn assert_refusal(env: &mut ElabEnv, source: &str, subject: &str, proof: &str) {
    let decls = parse_decls(source).expect("the isolated probe parses");
    let [SourceDecl::TheoremDecl {
        name, body, span, ..
    }] = decls.as_slice()
    else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], proof);
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason })
            if proof == "Refl"
                && &at == token
                && reason == "Refl: the two sides of the goal are not convertible" =>
        {
            eprintln!("{subject}: {reason} at {at:?}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof == "Proved"
            && span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the fresh prefix and 8 ≤ 4 + 4 control
/// check, but dropping the meet gives a typed refusal in the same proof
/// form. CLAIMED: the meet contribution is necessary in this case.
/// THE GAP: the example is not the universal bound.
#[test]
fn dropping_the_meet_refuses_on_identical_squares() {
    let (mut control, _) = check_prefix();
    control
        .elaborate_file(TIGHT_CONTROL)
        .expect("same-square inputs give 8 vs 4 + 4, so Proved accepts with the meet");
    let (mut twin, _) = check_prefix();
    assert_refusal(&mut twin, TWIN, "dropped_meet_twin", "Proved");
}

/// Durable invariant. MEASURED: computation-only proofs refuse on the
/// checked client's open signature. CLAIMED: neither terminal substitutes
/// for the open law application. THE GAP: other checked proofs may exist.
#[test]
fn open_bound_refuses_refl_and_proved_on_fresh_prefixes() {
    let decls = parse_decls(PREFIX).expect("accepted client parses");
    let mut found = decls.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, span, body, ..
        } if name == "bound_open" => Some(&PREFIX[span.start..body.span().start]),
        _ => None,
    });
    let signature = found.next().expect("bound_open is present");
    assert!(found.next().is_none(), "bound_open is unique");
    for (name, proof) in [("open_refl", "Refl"), ("open_proved", "Proved")] {
        let source = format!("{}{proof}\n", signature.replacen("bound_open", name, 1));
        let (mut env, _) = check_prefix();
        assert_refusal(&mut env, &source, name, proof);
    }
}
