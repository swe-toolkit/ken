//! Spec 68 §29: a shared member bounds hull width by the sum of widths.
//! These AC-0 clients do not read or run the separate conformance seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const INTERVAL: &str = "Algorithm.Numeric.RationalInterval";
const LAW: &str = "Algorithm.Numeric.RationalInterval.interval_width_hull";
const HELPERS: [&str; 4] = [
    "hull_width_bounds",
    "hull_cross_width",
    "hull_low_cases",
    "hull_high_cases",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")
}

fn trust(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn checked_body<'a>(env: &'a ElabEnv, id: GlobalId, label: &str) -> &'a Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{label} must have a checked transparent body");
    };
    body
}

/// Durable invariant: the law and its private proof helpers belong to the
/// checked interval module without adding any trusted GlobalId. The inherited
/// provider identities may evolve; the exact two sets must still agree.
#[test]
fn hull_width_and_private_helpers_are_owned_checked_without_new_trust() {
    let roots = [root()];
    let mut env = ElabEnv::new().expect("prelude bootstrap");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Numeric.Rational",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("loading {provider}: {error:?}"));
    }
    let before = trust(&env);
    assert!(!before.is_empty(), "measure the loaded provider closure");
    let owned = env
        .elaborate_module_from_roots(&roots, INTERVAL)
        .expect("checked RationalInterval owner");
    let after = trust(&env);
    assert_eq!(after, before, "RationalInterval adds no trusted GlobalIds");
    eprintln!(
        "RationalInterval trusted GlobalIds: {} -> {} (equal sets); {} owned declarations",
        before.len(),
        after.len(),
        owned.len()
    );

    let mut identities = BTreeSet::new();
    for qualified in
        std::iter::once(LAW.to_owned()).chain(HELPERS.map(|helper| format!("{INTERVAL}.{helper}")))
    {
        let id = env.globals[&qualified];
        assert!(owned.contains(&id), "{qualified} must be owner-local");
        assert!(
            identities.insert(id),
            "{qualified} must have its own identity"
        );
        checked_body(&env, id, &qualified);
    }

    // A positive import keeps a general loading failure from passing privacy.
    env.elaborate_file(&format!("import {INTERVAL} (interval_width_hull)"))
        .expect("the public law is selectively importable");
    for helper in HELPERS {
        let qualified = format!("{INTERVAL}.{helper}");
        match env.elaborate_file(&format!("import {INTERVAL} ({helper})")) {
            Err(ElabError::UnboundName { name, .. }) if name == qualified => {
                eprintln!("private selective import refused: {qualified}");
            }
            other => panic!("selective import must refuse private {qualified}: {other:?}"),
        }
    }
}

fn prefix() -> ElabEnv {
    let mut env = ElabEnv::new().expect("prelude bootstrap");
    env.elaborate_module_from_roots(&[root()], INTERVAL)
        .expect("RationalInterval and its providers root-load");
    env.elaborate_file(PREFIX)
        .expect("selective imports and closed rational fixtures");
    env
}

fn application(mut term: &Term) -> (&Term, Vec<&Term>) {
    let mut args = Vec::new();
    while let Term::App(fun, arg) = term {
        args.push(arg.as_ref());
        term = fun;
    }
    args.reverse();
    (term, args)
}

fn assert_law_head(head: &Term, law: GlobalId, label: &str) {
    assert!(
        matches!(head, Term::Const { id, .. } if *id == law),
        "{label} must apply the exact checked RationalInterval law"
    );
}

/// Durable invariant for the open checked application. Normative §29
/// compatibility vectors for the closed arithmetic and same-form controls.
/// Closed conversion alone cannot establish the open client or its citation.
#[test]
fn open_and_closed_overlap_apply_owned_law_with_arithmetic_controls() {
    let mut env = prefix();
    let law = env.globals[LAW];
    let open = env.elaborate_decl(OPEN).expect("open §29 law client");
    let mut body = checked_body(&env, open, "open_hull_width");
    for binder in ["i", "j", "x"] {
        let Term::Lam(_, inner) = body else {
            panic!("open_hull_width must abstract the open argument {binder}");
        };
        body = inner;
    }
    let (head, args) = application(body);
    assert_law_head(head, law, "open_hull_width");
    assert!(
        matches!(args.as_slice(), [Term::Var(2), Term::Var(1), Term::Var(0)]),
        "open_hull_width must pass the open variables i, j, x in that order"
    );

    let overlap = env.elaborate_decl(OVERLAP_LAW).expect("overlap by law");
    let (head, args) = application(checked_body(&env, overlap, "overlap_by_law"));
    assert_law_head(head, law, "overlap_by_law");
    assert_eq!(args.len(), 5, "closed application supplies both premises");

    for (name, source) in [
        ("disjoint hull width three", DISJOINT_HULL),
        ("disjoint width sum two", DISJOINT_SUM),
        ("overlapping hull bound by computation", OVERLAP),
        (
            "overlapping hull width three and width sum four",
            OVERLAP_VALUES,
        ),
    ] {
        env.elaborate_file(source)
            .unwrap_or_else(|error| panic!("{name} must check: {error:?}"));
        eprintln!("accepted: {name}");
    }
}

/// Normative §29 refusal vectors, each with a fresh checked prefix and a
/// same-form positive first. The closed twin ground is 3 ≤ 2, not a failure
/// to find a proof. The by-law twin cannot supply its second membership.
#[test]
fn open_computation_and_disjoint_twins_refuse_in_their_own_proofs() {
    for (label, accepted, refused, token) in [
        ("open Refl", OPEN, OPEN_REFL, "Refl"),
        ("open Proved", OPEN, OPEN_PROVED, "Proved"),
        ("disjoint bound", OVERLAP, DISJOINT, "Proved"),
        ("disjoint by law", OVERLAP_LAW, DISJOINT_LAW, "Proved"),
    ] {
        let mut env = prefix();
        env.elaborate_decl(accepted)
            .unwrap_or_else(|error| panic!("{label} accepted control: {error:?}"));
        let start = refused.rfind(token).expect("the refusal's own proof token");
        let end = start + token.len();
        match env.elaborate_decl(refused) {
            Err(ElabError::TypeMismatch { span, reason })
                if token == "Refl"
                    && span.start == start
                    && span.end == end
                    && reason == "Refl: the two sides of the goal are not convertible" =>
            {
                eprintln!("{label}: TypeMismatch at its Refl token {span:?}");
            }
            Err(ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                span,
            }) if token == "Proved"
                && span.start <= start
                && span.end >= end
                && span.end <= refused.len() =>
            {
                eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
            }
            other => panic!("{label} must refuse within its own theorem at {token}: {other:?}"),
        }
    }
}

const PREFIX: &str = r#"import Core.Classes.LawfulClasses (IsTrue)
import Data.Numeric.Rational (Rational, MkRational, rational_add, rational_leq, rational_equiv)
import Algorithm.Numeric.RationalInterval (Interval, MkInterval, interval_contains, interval_hull, interval_width, interval_width_hull)
const r0 : Rational = MkRational Zero Zero
const r1 : Rational = MkRational (Suc Zero) Zero
const r2 : Rational = MkRational (Suc (Suc Zero)) Zero
const r3 : Rational = MkRational (Suc (Suc (Suc Zero))) Zero
const r4 : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero

"#;
const OPEN: &str = r#"theorem open_hull_width (i : Interval) (j : Interval) (x : Rational) : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = interval_width_hull i j x"#;
const OVERLAP_LAW: &str = r#"theorem overlap_by_law : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3)))) = interval_width_hull (MkInterval r0 r2) (MkInterval r1 r3) r1 Proved Proved"#;
const DISJOINT_HULL: &str = r#"theorem disjoint_hull_three : rational_equiv (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) r3 = Proved"#;
const DISJOINT_SUM: &str = r#"theorem disjoint_sum_two : rational_equiv (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3))) r2 = Proved"#;
const OVERLAP: &str = r#"theorem overlap_hull_width : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3)))) = Proved"#;
const OVERLAP_VALUES: &str = r#"theorem overlap_hull_three : rational_equiv (interval_width (interval_hull (MkInterval r0 r2) (MkInterval r1 r3))) r3 = Proved
theorem overlap_sum_four : rational_equiv (rational_add (interval_width (MkInterval r0 r2)) (interval_width (MkInterval r1 r3))) r4 = Proved"#;
const OPEN_REFL: &str = r#"theorem open_hull_refl (i : Interval) (j : Interval) (x : Rational) : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = λh1. λh2. Refl"#;
const OPEN_PROVED: &str = r#"theorem open_hull_proved (i : Interval) (j : Interval) (x : Rational) : IsTrue (interval_contains i x) → IsTrue (interval_contains j x) → IsTrue (rational_leq (interval_width (interval_hull i j)) (rational_add (interval_width i) (interval_width j))) = λh1. λh2. Proved"#;
const DISJOINT: &str = r#"theorem disjoint_hull_width : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3)))) = Proved"#;
const DISJOINT_LAW: &str = r#"theorem disjoint_by_law : IsTrue (rational_leq (interval_width (interval_hull (MkInterval r0 r1) (MkInterval r2 r3))) (rational_add (interval_width (MkInterval r0 r1)) (interval_width (MkInterval r2 r3)))) = interval_width_hull (MkInterval r0 r1) (MkInterval r2 r3) r1 Proved Proved"#;
