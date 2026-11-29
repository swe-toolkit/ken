//! Selecting from a sorted shortlist (spec 72 §4.10).
//! The inline clients mirror the AC-0 seed rows. The closed values and
//! isolated refusals distinguish narrowing from widening or losing tie order.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const DERIVED: &str = "Data.Collections.Derived";
const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const FIXED: &str = "Data.Collections.Derived.sort::sorted_fixed";
const SHORTLIST: &str = "Algorithm.Optimization.Argmin.least_k_shortlist";

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn loaded() -> (ElabEnv, GlobalId, GlobalId) {
    let roots = &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.List",
        "Data.Collections.NonEmpty",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "providers inherit trusted identities");
    let derived = env
        .elaborate_module_from_roots(roots, DERIVED)
        .expect("Derived roots-loads");
    let after_derived = trusted(&env);
    assert_eq!(after_derived, before, "Derived adds no trusted identity");
    let fixed = owned_proof(&env, &derived, FIXED);
    let argmin = env
        .elaborate_module_from_roots(roots, ARGMIN)
        .expect("Argmin roots-loads");
    let after_argmin = trusted(&env);
    assert_eq!(
        after_argmin, after_derived,
        "Argmin adds no trusted identity"
    );
    eprintln!(
        "trusted GlobalIds, providers → Derived → Argmin: {} → {} → {}",
        before.len(),
        after_derived.len(),
        after_argmin.len()
    );
    let shortlist = owned_proof(&env, &argmin, SHORTLIST);
    (env, fixed, shortlist)
}

fn owned_proof(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(owned.contains(&id), "{name} is declared by its owner");
    checked_body(env, id, name);
    id
}

fn checked_body<'a>(env: &'a ElabEnv, id: GlobalId, name: &str) -> &'a Term {
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        _ => panic!("{name} must have a checked transparent body"),
    }
}

fn cites(body: &Term, owner: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == owner)
        || body.children().into_iter().any(|child| cites(child, owner))
}

const W_GEN: &str = r#"import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)

import Data.Numeric.Nat.Arithmetic (add)

theorem least_k_shortlist_generic
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (least_k a cost k (least_k a cost (add k m) xs)) (least_k a cost k xs) =
  least_k_shortlist a cost k m xs
"#;

const FIXED_CLIENT: &str = r#"import Data.Collections.Derived (sort, is_sorted as catalog_is_sorted)

theorem sort_sorted_fixed_generic (a : Type) (le : a → a → Bool) (xs : List a)
    : catalog_is_sorted a le xs → Equal (List a) (sort a le xs) xs =
  (proof sorted_fixed for sort) a le xs
"#;

const ACCEPTED_SWAP: &str = r#"import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)

import Data.Numeric.Nat.Arithmetic (add)

const one : Nat = Suc Zero

const two : Nat = Suc one

fn identity_cost (x : Nat) : Nat = x

const input : List Nat = Cons Nat one (Cons Nat two (Nil Nat))

theorem v_least_one
    : Equal (List Nat) (least_k Nat identity_cost one input) (Cons Nat one (Nil Nat)) =
  Refl

theorem v_least_two
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one) input)
        (Cons Nat one (Cons Nat two (Nil Nat))) =
  Refl

theorem v_widen_short
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one) (least_k Nat identity_cost one input))
        (Cons Nat one (Nil Nat)) =
  Refl

theorem c_closed_shortlist
    : Equal
        (List Nat)
        (least_k Nat identity_cost one (least_k Nat identity_cost (add one one) input))
        (least_k Nat identity_cost one input) =
  Refl

theorem c_law_shortlist
    : Equal
        (List Nat)
        (least_k Nat identity_cost one (least_k Nat identity_cost (add one one) input))
        (least_k Nat identity_cost one input) =
  least_k_shortlist Nat identity_cost one one input
"#;

const X_SWAP: &str = r#"theorem x_swapped_nesting
    : Equal
        (List Nat)
        (least_k Nat identity_cost (add one one) (least_k Nat identity_cost one input))
        (least_k Nat identity_cost (add one one) input) =
  Refl
"#;

const ACCEPTED_TIE: &str = r#"import Algorithm.Optimization.Argmin (least_k, least_k_shortlist)

import Data.Numeric.Nat.Arithmetic (add)

data Candidate : Type where {
  A : Candidate;
  B : Candidate;
  C : Candidate;
  D : Candidate
}

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))

theorem v_shortlist
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost (add two one) input)
        (Cons Candidate B (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_narrowed
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two (least_k Candidate seed_cost (add two one) input))
        (Cons Candidate B (Cons Candidate A (Nil Candidate))) =
  Refl

theorem c_law_tie
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two (least_k Candidate seed_cost (add two one) input))
        (least_k Candidate seed_cost two input) =
  least_k_shortlist Candidate seed_cost two one input
"#;

const X_TIE: &str = r#"theorem x_tie_later
    : Equal
        (List Candidate)
        (least_k Candidate seed_cost two (least_k Candidate seed_cost (add two one) input))
        (Cons Candidate B (Cons Candidate C (Nil Candidate))) =
  Refl
"#;

fn client_cites(env: &ElabEnv, owned: &[GlobalId], name: &str, law: GlobalId) {
    let body = owned_proof(env, owned, name);
    assert!(
        cites(checked_body(env, body, name), law),
        "{name} cites its law"
    );
}

fn check_closed(prefix: &str, values: &[&str], law_row: &str, refused: &str, name: &str) {
    let (mut env, _, shortlist) = loaded();
    let owned = env
        .elaborate_file(prefix)
        .expect("whole closed prefix checks");
    for value in values {
        let id = owned_proof(&env, &owned, value);
        assert!(
            !cites(checked_body(&env, id, value), shortlist),
            "{value} checks independently of the shortlist law"
        );
    }
    client_cites(&env, &owned, law_row, shortlist);
    let parsed = parse_decls(refused).expect("isolated twin parses");
    let [SourceDecl::TheoremDecl {
        name: actual,
        span: claim,
        body,
        ..
    }] = parsed.as_slice()
    else {
        panic!("{name} must be one theorem");
    };
    assert_eq!(actual, name);
    let proof = body.span();
    assert_eq!(&refused[proof.start..proof.end], "Refl");
    assert!(claim.start <= proof.start && proof.end <= claim.end);
    match env.elaborate_file(refused) {
        Err(ElabError::TypeMismatch { reason, span })
            if &span == proof && reason.contains("Refl expects an `Eq`-shaped goal") =>
        {
            eprintln!("{name}: {reason} at {span:?}");
        }
        other => panic!("{name} must refuse at its own Refl: {other:?}"),
    }
}

/// SOURCE: §4.10 / AC-0 W-GEN. Promise class: durable invariant.
/// MEASURED: exact trust sets survive each package load, the laws are owned
/// and transparent, and both open clients cite their respective owned laws.
/// CLAIMED: the stated open types are available without adding trust.
/// THE GAP: provider trust is inherited; the test does not audit it.
#[test]
fn open_clients_use_owned_laws_without_adding_trust() {
    let (mut env, fixed, shortlist) = loaded();
    let owned = env
        .elaborate_file(W_GEN)
        .expect("open shortlist client checks");
    client_cites(&env, &owned, "least_k_shortlist_generic", shortlist);
    let owned = env
        .elaborate_file(FIXED_CLIENT)
        .expect("open fixed-point client checks");
    client_cites(&env, &owned, "sort_sorted_fixed_generic", fixed);
}

/// SOURCE: §4.10 / AC-0 X-SWAP. Promise class: normative compatibility vector.
/// MEASURED: the closed values give [1] and [1, 2] independently of the law;
/// only the swapped equality refuses, at its own Refl after the prefix checks.
/// CLAIMED: widening the short result does not recover the longer prefix.
/// THE GAP: refusal alone does not establish the unequal values.
#[test]
fn swapped_nesting_refuses_after_both_values_check() {
    check_closed(
        ACCEPTED_SWAP,
        &[
            "v_least_one",
            "v_least_two",
            "v_widen_short",
            "c_closed_shortlist",
        ],
        "c_law_shortlist",
        X_SWAP,
        "x_swapped_nesting",
    );
}

/// SOURCE: §4.10 / AC-0 X-TIE. Promise class: normative compatibility vector.
/// MEASURED: the shortlist is [B, A, C], narrowing gives [B, A], and the
/// alternative [B, C] refuses at its own Refl on a fresh accepted prefix.
/// CLAIMED: narrowing keeps the earlier tied candidate at the cutoff.
/// THE GAP: the closed vector illustrates stable tie order at this cutoff.
#[test]
fn narrowing_keeps_the_earlier_tie_at_the_cutoff() {
    check_closed(
        ACCEPTED_TIE,
        &["v_shortlist", "v_narrowed"],
        "c_law_tie",
        X_TIE,
        "x_tie_later",
    );
}

/// SOURCE: AC-0 promotion. Promise class: durable invariant.
/// MEASURED: the loaded global table has the attached law but no old global,
/// and a selective import of the old name fails to resolve.
/// CLAIMED: the promotion replaces the old declaration rather than wrapping it.
/// THE GAP: this guards the retired identity, not arbitrary equivalent lemmas.
#[test]
fn old_private_fixed_point_is_not_a_global() {
    let (mut env, _, _) = loaded();
    let old = "Data.Collections.Derived.derived_sort_sorted_fixed";
    assert!(
        !env.globals.contains_key(old),
        "retired global {old} must be absent"
    );
    let source = "import Data.Collections.Derived (derived_sort_sorted_fixed)";
    let parsed = parse_decls(source).expect("old-name import parses");
    let [SourceDecl::ImportDecl { span: import, .. }] = parsed.as_slice() else {
        panic!("expected a single import");
    };
    match env.elaborate_file(source) {
        Err(ElabError::UnboundName { name, span })
            if name == old
                && import.start <= span.start
                && span.start < span.end
                && span.end <= import.end =>
        {
            eprintln!("{name}: UnboundName at {span:?}");
        }
        other => panic!("the retired name must refuse in its import: {other:?}"),
    }
}
