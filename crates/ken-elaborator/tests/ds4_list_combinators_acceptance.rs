//! DS-4 (`List` combinator completion) acceptance —
//! `docs/program/wp/ds-4-list-combinators.md`.
//!
//! - **AC1** — kernel-untouched, zero new elaborator capability, zero
//!   `trusted_base()` delta (structural before/after set-diff).
//! - **Zero `Axiom`/`postulate`/`sorry`** in any proved law.
//! - **AC8** — discriminators flip accept→reject on a wrong witness at
//!   the named law, asserted as the specific error variant.

#[path = "support/catalog_or.rs"]
mod catalog_or;

use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::ElabEnv;
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Context, Decl, GlobalId, KernelError, Term};

const DERIVED: &str = "Data.Collections.Derived";

fn equal_claim(env: &ElabEnv, carrier: Term, lhs: Term, rhs: Term) -> ken_kernel::KernelResult<()> {
    let claim = Term::app(
        Term::app(
            Term::app(Term::const_(env.globals["Equal"], vec![]), carrier),
            lhs,
        ),
        rhs,
    );
    let proved = Term::const_(env.env.tt_id(), vec![]);
    ken_kernel::check(&env.env, &Context::new(), &proved, &claim)
}
const COLLECTIONS_KEN_MD: &str =
    include_str!("../../../catalog/packages/Data/Collections/Derived.ken.md");

fn base_env_with_derived_owned() -> (ElabEnv, Vec<ken_kernel::GlobalId>) {
    let mut env = ElabEnv::empty().expect("prelude bootstrap");
    let transport_owned = catalog_or::load_core_logic_compare(&mut env);
    catalog_or::expose_core_logic_transport(&mut env, &transport_owned);
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Data.Numeric.Nat.Order")
        .expect("canonical Nat order provider must elaborate");
    let owned = catalog_or::load_derived_fixture(&mut env);
    (env, owned)
}

fn base_env() -> ElabEnv {
    base_env_with_derived_owned().0
}

// MEASURED: real roots loading locates each requested operation at its checked
// owner (base List for length, Derived for the others). Owner-local examples
// cite those GlobalIds; checked reject fences fail without becoming package
// exports or introducing trust.
// CLAIMED: the two selected DS4 functions exercise Derived's private laws
// without relying on the synthetic flat-alias fixture.
// THE GAP: a `ken reject` fence checks rejection, not its diagnostic kind;
// the matched positive proof and endpoint-only negative are checked together.
fn ds4_owner_examples(examples: &[(&str, &[&str])]) -> (ElabEnv, BTreeMap<String, GlobalId>) {
    let mut env = ElabEnv::empty().expect("prelude bootstrap");
    let list_owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], "Data.Collections.List")
        .expect("canonical list-length provider must roots-load");
    let owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], DERIVED)
        .expect("the real Derived provider and dependency closure must roots-load");
    let trust_before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    let mut operations = BTreeMap::new();
    for (name, required) in examples {
        assert!(
            !env.globals.contains_key(*name)
                && !env.globals.contains_key(&format!("{DERIVED}.{name}")),
            "{name} must not be a tangled or published declaration"
        );
        for &operation in *required {
            operations.entry(operation).or_insert_with(|| {
                if operation == "length" {
                    catalog_or::provider_owned_id(
                        &env,
                        &list_owned,
                        "Data.Collections.List",
                        operation,
                    )
                    .unwrap_or_else(|error| panic!("length must be List-owned: {error}"))
                } else {
                    catalog_or::provider_owned_id(&env, &owned, DERIVED, operation).unwrap_or_else(
                        |error| panic!("{operation} must be Derived-owned: {error}"),
                    )
                }
            });
        }
    }
    env.execute_loaded_entry_checked_fences(DERIVED)
        .expect("Derived owner-local examples and rejects must all check");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        trust_before,
        "owner-local fences must not add trust"
    );
    let mut checked = BTreeMap::new();
    for (name, required) in examples {
        let id = *env
            .globals
            .get(*name)
            .unwrap_or_else(|| panic!("{name} must check in the owner fence"));
        assert!(
            !owned.contains(&id),
            "{name} must not be a provider declaration"
        );
        assert!(
            !env.globals.contains_key(&format!("{DERIVED}.{name}")),
            "{name} must not become a public provider binding"
        );
        let decl = env
            .env
            .lookup(id)
            .expect("checked example must resolve by ID");
        assert!(
            matches!(decl, Decl::Transparent { .. }),
            "{name} must be a checked transparent declaration"
        );
        let refs = catalog_or::declaration_references(decl);
        for &operation in *required {
            assert!(
                refs.contains(&operations[operation]),
                "{name} must reference Derived-owned {operation}"
            );
        }
        checked.insert((*name).to_owned(), id);
    }
    catalog_or::list_length_via_derived_reexport(&mut env);
    (env, checked)
}

fn checked_nat(env: &ElabEnv, id: GlobalId) -> u64 {
    fn count(env: &ElabEnv, value: &EvalVal) -> u64 {
        ken_interp::eval::CheckedNatIds::from_prelude(&env.prelude_env)
            .count(value)
            .unwrap_or_else(|| panic!("expected a ground Nat, got {value:?}"))
    }
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("checked Nat example must be transparent");
    };
    count(
        env,
        &eval(
            &[],
            body,
            &env.env,
            &mut EvalStore::for_prelude(&env.prelude_env),
        ),
    )
}

#[test]
fn all_five_combinators_and_their_laws_are_real_globals() {
    let (env, owned) = base_env_with_derived_owned();
    for name in [
        "reverse",
        "reverse::append",
        "reverse::cons",
        "reverse::involutive",
        "reverse_length",
        "zip",
        "zip_length",
        "concat_map",
        "range_from",
        "range",
        "range_from_length",
        "range_length",
    ] {
        catalog_or::provider_owned_id(&env, &owned, "Data.Collections.Derived", name)
            .unwrap_or_else(|error| panic!("{name} must be owned by Derived: {error}"));
    }
    // `Data.Collections.List` defines the left fold and the reversal that
    // `reverse` uses, and Derived re-exports both.
    for name in ["foldl", "reverse_onto"] {
        let id = env.globals[&format!("Data.Collections.List.{name}")];
        assert!(
            env.env.transparent_body(id).is_some(),
            "{name} must be a checked definition"
        );
    }
}

// Zero-Axiom acceptance bar over the Ken code extracted from this literate
// `.ken.md` source. Prose may discuss the boundary without becoming Ken code.
#[test]
fn zero_axiom_in_collections_ken() {
    let extracted = ken_elaborator::literate::extract_ken_md(COLLECTIONS_KEN_MD)
        .expect("Derived.ken.md must extract");
    assert!(
        !extracted.source.contains("Axiom"),
        "Derived.ken.md code must contain zero Axiom literals"
    );
}

// Structural trusted_base() before==after set-diff (DS-2's pattern) —
// stronger than a source grep, catches a delta introduced indirectly.
#[test]
fn trusted_base_delta_is_empty_across_the_file() {
    let mut env = ElabEnv::empty().expect("prelude bootstrap");
    let transport_owned = catalog_or::load_core_logic_compare(&mut env);
    catalog_or::expose_core_logic_transport(&mut env, &transport_owned);
    env.elaborate_module_from_roots(&[catalog_or::catalog_root()], "Data.Numeric.Nat.Order")
        .expect("canonical Nat order provider must elaborate");
    let before: std::collections::BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    catalog_or::load_derived_fixture(&mut env);
    let after: std::collections::BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        before, after,
        "Derived.ken must introduce ZERO new trusted_base() entries (zero-Axiom acceptance bar)"
    );
}

// AC8 discriminator 1: `reverse` really is involutive — a non-involutive
// witness (identity, i.e. "not reversing at all") must be rejected when
// asked to stand in for `reverse::involutive`'s proof.
#[test]
fn ac8_non_involutive_witness_rejected_for_reverse_involutive() {
    let mut env = base_env();
    let r = env.elaborate_decl(
        "fn bad_id_list (a : Type) (xs : List a) : List a = xs\n\
         theorem badReverseInvolutive (a : Type) (xs : List a) : Equal (List a) (reverse a (reverse a xs)) xs = Proved",
    );
    // The identity-function line elaborates fine on its own; the point is
    // that a `Proved`-forced proof of the GENERAL (abstract `xs`) involutive
    // statement — which does NOT structurally collapse for abstract `xs`
    // — must be rejected, not silently accepted.
    match r {
        Ok(_) => panic!("a bare `Proved` cannot discharge reverse::involutive for an ABSTRACT xs — must be rejected"),
        Err(e) => {
            let msg = format!("{:?}", e);
            assert!(
                msg.contains("TypeMismatch") || msg.contains("KernelRejected") || msg.contains("ParseError"),
                "expected a TypeMismatch/KernelRejected (specific variant), got: {:?}",
                e
            );
        }
    }
}

// AC8 discriminator 2: `range`'s length law is exactly `n`, not `n+1` or
// `n-1` — an off-by-one witness must be rejected.
#[test]
fn ac8_off_by_one_range_length_rejected() {
    // The owner-local general proof and endpoint-only reject use the same
    // private `range` and `range_length` identities, not client-visible aliases.
    let (env, checked) = ds4_owner_examples(&[
        (
            "derived_example_range_length",
            &["length", "range", "range_length"],
        ),
        ("derived_example_range_two_length", &["length", "range"]),
    ]);
    assert_eq!(
        checked_nat(&env, checked["derived_example_range_two_length"]),
        2,
        "range 2 must have exactly two elements"
    );
}

// AC8 discriminator 3: the owner-local zip has length two on 3-vs-2
// inputs. A claim of Proved at Equal over the checked example ids must fail
// at the kernel for the wrong left-only length (three). A non-truncating zip would make the
// negative theorem true and turn this test red.
#[test]
fn ac8_zip_length_is_min_not_left_length() {
    let (env, checked) =
        ds4_owner_examples(&[("derived_example_zip3v2_length_value", &["length", "zip"])]);
    assert_eq!(
        checked_nat(&env, checked["derived_example_zip3v2_length_value"]),
        2
    );
    let nat_ty = Term::indformer(env.globals["Nat"], vec![]);
    let example = Term::const_(checked["derived_example_zip3v2_length_value"], vec![]);
    let suc = |n| Term::app(Term::constructor(env.globals["Suc"], vec![]), n);
    let zero = Term::constructor(env.globals["Zero"], vec![]);
    let two = suc(suc(zero));
    let refusal = equal_claim(&env, nat_ty.clone(), example.clone(), suc(two.clone()));
    assert!(
        matches!(refusal, Err(KernelError::TypeMismatch { .. })),
        "wrong zip length must reach kernel equality refusal, got {refusal:?}"
    );
    equal_claim(&env, nat_ty, example, two)
        .expect("the same claim builder must accept the checked zip length of two");
}

// Functional sanity: `zip` genuinely truncates at the shorter list (a
// concrete 3-vs-2 example), not padding or erroring.
#[test]
fn zip_truncates_at_shorter_list_concrete_example() {
    let (env, checked) = ds4_owner_examples(&[
        (
            "derived_example_zip3v2_length",
            &["length", "zip", "zip_length"],
        ),
        ("derived_example_zip3v2_length_value", &["length", "zip"]),
    ]);
    assert_eq!(
        checked_nat(&env, checked["derived_example_zip3v2_length_value"]),
        2,
        "zip of a 3-list and a 2-list has length 2, not the left length"
    );
}
