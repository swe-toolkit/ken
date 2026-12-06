//! Greatest-k prefix composition, spec 72 §5.4 and Architect AC-0.
//! Inline clients check the package without running the conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const LAW: &str = "Algorithm.Optimization.Argmin.greatest_k_prefix";
const IMPORTS: &str = r#"import Algorithm.Optimization.Argmin (greatest_k, greatest_k_prefix)
import Data.Collections.Derived (take, reverse)
import Data.Numeric.Nat.Arithmetic (add)
"#;

const OPEN: &str = r#"
theorem greatest_k_prefix_open
      (a : Type) (cost : a → Nat) (k : Nat) (m : Nat) (xs : List a)
    : Equal (List a) (greatest_k a cost k xs) (take a k (greatest_k a cost (add k m) xs)) =
  greatest_k_prefix a cost k m xs
"#;

const ACCEPTED: &str = r#"
data Candidate = A | B | C | D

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

fn last_two (xs : List Candidate) : List Candidate =
  reverse Candidate (take Candidate two (reverse Candidate xs))

theorem v_greatest_two
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (Cons Candidate D (Cons Candidate A (Nil Candidate))) =
  Refl

theorem v_greatest_three
    : Equal (List Candidate) (greatest_k Candidate seed_cost (add two one) input)
        (Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))) =
  Refl

theorem v_last_two_of_three
    : Equal (List Candidate) (last_two (greatest_k Candidate seed_cost (add two one) input))
        (Cons Candidate A (Cons Candidate C (Nil Candidate))) =
  Refl

theorem c_closed_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  Refl

theorem c_law_prefix
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (take Candidate two (greatest_k Candidate seed_cost (add two one) input)) =
  greatest_k_prefix Candidate seed_cost two one input
"#;

const X_SAME: &str = r#"theorem x_same_list
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (greatest_k Candidate seed_cost (add two one) input) =
  Refl
"#;

const X_LAST: &str = r#"theorem x_last_two
    : Equal (List Candidate) (greatest_k Candidate seed_cost two input)
        (last_two (greatest_k Candidate seed_cost (add two one) input)) =
  Refl
"#;

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load() -> (ElabEnv, GlobalId) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.List",
        "Data.Collections.NonEmpty",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(std::slice::from_ref(&root), provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let before = trusted(&env);
    let owned = env
        .elaborate_module_from_roots(&[root], ARGMIN)
        .expect("Argmin must roots-load");
    let after = trusted(&env);
    assert_eq!(
        after, before,
        "Argmin must add no trusted GlobalId identity"
    );
    eprintln!(
        "trusted GlobalIds, providers → Argmin: {} → {}",
        before.len(),
        after.len()
    );
    let id = env.globals[LAW];
    assert!(owned.contains(&id), "Argmin must own greatest_k_prefix");
    assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    (env, id)
}

fn client_body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(owned.contains(&id), "the client must declare {name}");
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        other => panic!("{name} needs a checked Transparent body: {other:?}"),
    }
}

/// Durable invariant. MEASURED: Argmin preserves the provider trust identities
/// and owns a Transparent law whose public client applies it to five bound
/// variables. CLAIMED: clients can use the §5.4 type without extra trust or a
/// premise. THE GAP: the identity check measures the local delta, not provider
/// trust; the kernel, not the client check, verifies the public proof body.
#[test]
fn greatest_k_prefix_is_public_open_and_adds_no_trust() {
    let (mut env, law) = load();
    let before = trusted(&env);
    let clients = env
        .elaborate_file(&[IMPORTS, OPEN].concat())
        .expect("open client applies the public law");
    let mut body = client_body(&env, &clients, "greatest_k_prefix_open");
    for binder in ["a", "cost", "k", "m", "xs"] {
        let Term::Lam(_, inner) = body else {
            panic!("open client must abstract {binder}");
        };
        body = inner;
    }
    for (index, binder) in ["xs", "m", "k", "cost", "a"].into_iter().enumerate() {
        let Term::App(head, argument) = body else {
            panic!("open client must pass {binder}");
        };
        assert_eq!(argument.as_ref(), &Term::Var(index), "pass open {binder}");
        body = head;
    }
    assert!(matches!(body, Term::Const { id, .. } if *id == law));
    assert_eq!(trusted(&env), before, "the open client adds no trust");
}

fn assert_own_refl_refusal(row: &str) {
    let (mut env, _) = load();
    let before = trusted(&env);
    env.elaborate_file(&[IMPORTS, ACCEPTED].concat())
        .expect("the closed values, same-form Refl and law application must check");
    assert_eq!(trusted(&env), before, "the accepted prefix adds no trust");

    let decls = parse_decls(row).expect("the isolated twin parses");
    let [SourceDecl::TheoremDecl { name, body, .. }] = decls.as_slice() else {
        panic!("expected a single refused theorem");
    };
    match env.elaborate_file(row) {
        Err(ElabError::TypeMismatch { span, .. }) if &span == body.span() => {
            assert_eq!(row.get(span.start..span.end), Some("Refl"));
            eprintln!("{name}: TypeMismatch at its own Refl");
        }
        other => panic!("{name} must type-mismatch at its own Refl: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the exact-value controls and the true prefix
/// equality check with Refl; false length and suffix equalities each refuse at
/// their own Refl after a fresh copy of the accepted prefix. CLAIMED: neither
/// the entire wider list nor its last two can replace this narrower prefix.
/// THE GAP: the fixed tied input refutes those replacements in general; it
/// does not assert that they differ on every input or replace the open law.
#[test]
fn full_wider_list_and_suffix_each_refuse_after_fresh_accepted_prefix() {
    assert_own_refl_refusal(X_SAME);
    assert_own_refl_refusal(X_LAST);
}
