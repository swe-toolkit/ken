//! Checked public distributivity law in the real Derived catalog package.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::ElabEnv;
use ken_kernel::{Decl, Level, Term};

const MODULE: &str = "Data.Collections.Derived";
/// The home of `list_append`, which Derived imports and exports again.
const LIST: &str = "Data.Collections.List";

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn load_derived() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[catalog_root()], MODULE)
        .expect("Derived must roots-load with the checked distributivity law");
    env
}

fn applied(head: Term, args: impl IntoIterator<Item = Term>) -> Term {
    args.into_iter().fold(head, Term::app)
}

/// Promise class: durable invariant.
///
/// MEASURED: a roots-loaded, kernel-checked public theorem has the exact raw
/// five-binder type, canonical GlobalIds and de Bruijn-bound endpoints.
/// CLAIMED: the theorem proves `concat_map` distributes over `list_append` on
/// arbitrary input, rather than a reflexive or narrower substitute.
/// THE GAP: exact raw type plus a transparent checked proof closes this claim;
/// this does not claim an axiom-free imported provider closure.
#[test]
fn concat_map_append_has_the_exact_raw_checked_proposition() {
    let env = load_derived();
    let theorem = env.globals[&format!("{MODULE}.concat_map_append")];
    let Decl::Transparent { ty, .. } = env.env.lookup(theorem).expect("law must be loaded") else {
        panic!("concat_map_append must be a kernel-checked proof, not an assumption");
    };

    let global = |name: &str| Term::const_(env.globals[name], vec![]);
    let list = |item: Term| applied(Term::indformer(env.globals["List"], vec![]), [item]);
    let append = |item: Term, xs: Term, ys: Term| {
        applied(global(&format!("{LIST}.list_append")), [item, xs, ys])
    };
    let concat = |a: Term, b: Term, f: Term, xs: Term| {
        applied(global(&format!("{MODULE}.concat_map")), [a, b, f, xs])
    };

    // Under five binders, a=4, b=3, f=2, xs=1, ys=0.
    let lhs = concat(
        Term::var(4),
        Term::var(3),
        Term::var(2),
        append(Term::var(4), Term::var(1), Term::var(0)),
    );
    let rhs = append(
        Term::var(3),
        concat(Term::var(4), Term::var(3), Term::var(2), Term::var(1)),
        concat(Term::var(4), Term::var(3), Term::var(2), Term::var(0)),
    );
    let proposition = applied(global("Equal"), [list(Term::var(3)), lhs, rhs]);
    let expected = Term::pi(
        Term::ty(Level::Zero),
        Term::pi(
            Term::ty(Level::Zero),
            Term::pi(
                Term::pi(Term::var(1), list(Term::var(1))),
                Term::pi(
                    list(Term::var(2)),
                    Term::pi(list(Term::var(3)), proposition),
                ),
            ),
        ),
    );
    assert_eq!(
        ty, &expected,
        "concat_map_append's raw checked proposition changed"
    );
}

/// Promise class: durable invariant for visibility and closure trust.
///
/// MEASURED: a real selective import of the law from outside Derived succeeds,
/// and a client theorem stated at the law's own proposition elaborates with a
/// body that cites Derived's `concat_map_append` GlobalId; trust sets are
/// captured at the prelude, provider and Derived stages in the same
/// roots-loaded environment. CLAIMED: the theorem is part of Derived's public
/// export surface, and publishing it does not grow the provider-loaded trust
/// ledger. THE GAP: a relative no-growth result does not mean that imported
/// providers themselves are axiom-free; their inherited entries are reported.
#[test]
fn concat_map_append_is_published_and_adds_no_provider_closure_trust() {
    let mut env = ElabEnv::new().expect("base environment");
    let prelude: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    for provider in [
        "Data.Numeric.Nat.Order",
        "Core.Logic.Compare",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Or",
        "Core.Logic.OrdResult",
        "Core.Logic.Transport",
    ] {
        env.elaborate_module_from_roots(&[catalog_root()], provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let providers: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&[catalog_root()], MODULE)
        .expect("Derived must roots-load through the provider closure");
    let with_derived: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let inherited_axioms: Vec<_> = providers
        .difference(&prelude)
        .filter_map(|id| match env.env.lookup(*id) {
            Some(Decl::Opaque { name, .. }) => Some(name.clone()),
            _ => None,
        })
        .collect();
    eprintln!(
        "Derived closure trust: prelude={} providers={} with_Derived={} inherited_axioms={inherited_axioms:?}",
        prelude.len(),
        providers.len(),
        with_derived.len()
    );
    assert_eq!(
        providers, with_derived,
        "the checked distributivity law must add no trust beyond providers"
    );

    env.elaborate_file(
        "import Data.Collections.Derived (concat_map, concat_map_append, list_append)\n\
         theorem concat_law_outside_client \
           (a : Type) (b : Type) (f : a → List b) (xs : List a) (ys : List a) \
           : Equal (List b) \
               (concat_map a b f (list_append a xs ys)) \
               (list_append b (concat_map a b f xs) (concat_map a b f ys)) = \
           concat_map_append a b f xs ys\n",
    )
    .expect("the public law imports and proves its proposition outside Derived");
    let law = env.globals[&format!("{MODULE}.concat_map_append")];
    let (_, body) = env
        .env
        .transparent_body(env.globals["concat_law_outside_client"])
        .expect("checked outside client body");
    let mut pending = vec![&body];
    let mut cited = false;
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == law) {
            cited = true;
            break;
        }
        pending.extend(term.children());
    }
    assert!(
        cited,
        "the outside client must cite Derived's concat_map_append, not a copy"
    );
}
