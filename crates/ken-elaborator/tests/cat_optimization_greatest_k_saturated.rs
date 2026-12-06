//! Spec 72 §5.5: a greatest-k shortlist covering its input is the stable
//! descending sort. Inline package clients do not run the conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const DERIVED: &str = "Data.Collections.Derived";
const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const LAW: &str = "Algorithm.Optimization.Argmin.greatest_k_saturated";

const ACCEPTED: &str = r#"import Algorithm.Optimization.Argmin (greatest_k, cost_ge, greatest_k_saturated)
import Core.Classes.LawfulClasses (leq_nat)
import Data.Collections.Derived (sort)
import Data.Collections.List (length)

theorem greatest_k_saturated_open
      (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
    : Equal Bool (leq_nat (length a xs) k) True
      → Equal (List a) (greatest_k a cost k xs) (sort a (cost_ge a cost) xs) =
  greatest_k_saturated a cost k xs

data Candidate : Type where {
  A : Candidate;
  B : Candidate;
  C : Candidate;
  D : Candidate
}

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const nine : Nat = Suc (Suc (Suc (Suc (Suc four))))

fn seed_cost (x : Candidate) : Nat =
  match x {
    A ↦ two;
    B ↦ one;
    C ↦ two;
    D ↦ three
  }

const input : List Candidate =
  Cons Candidate A (Cons Candidate B (Cons Candidate C (Cons Candidate D (Nil Candidate))))
const descending : List Candidate =
  Cons Candidate D (Cons Candidate A (Cons Candidate C (Cons Candidate B (Nil Candidate))))
const top_three : List Candidate =
  Cons Candidate D (Cons Candidate A (Cons Candidate C (Nil Candidate)))
const reversed_ascending : List Candidate =
  Cons Candidate D (Cons Candidate C (Cons Candidate A (Cons Candidate B (Nil Candidate))))

theorem v_sort : Equal (List Candidate) (sort Candidate (cost_ge Candidate seed_cost) input) descending =
  Refl

theorem v_greatest_four : Equal (List Candidate) (greatest_k Candidate seed_cost four input) descending =
  Refl

theorem v_greatest_nine : Equal (List Candidate) (greatest_k Candidate seed_cost nine input) descending =
  Refl

theorem v_greatest_three : Equal (List Candidate) (greatest_k Candidate seed_cost three input) top_three =
  Refl

theorem v_short_bound : Equal Bool (leq_nat (length Candidate input) three) False = Proved

theorem c_law_four
    : Equal (List Candidate) (greatest_k Candidate seed_cost four input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost four input Proved

theorem c_law_nine
    : Equal (List Candidate) (greatest_k Candidate seed_cost nine input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost nine input Proved
"#;

const X_INPUT_VALUE: &str = r#"theorem reject_input_order_value
    : Equal (List Candidate) (greatest_k Candidate seed_cost four input) input =
  Refl
"#;

const X_INPUT_LAW: &str = r#"theorem reject_input_order_law
    : Equal (List Candidate) (greatest_k Candidate seed_cost four input) input =
  greatest_k_saturated Candidate seed_cost four input Proved
"#;

const X_REVERSED_VALUE: &str = r#"theorem reject_reversed_ascending_value
    : Equal (List Candidate) (greatest_k Candidate seed_cost four input) reversed_ascending =
  Refl
"#;

const X_REVERSED_LAW: &str = r#"theorem reject_reversed_ascending_law
    : Equal (List Candidate) (greatest_k Candidate seed_cost four input) reversed_ascending =
  greatest_k_saturated Candidate seed_cost four input Proved
"#;

const X_SHORT_VALUE: &str = r#"theorem reject_short_full_sort_value
    : Equal (List Candidate) (greatest_k Candidate seed_cost three input) descending =
  Refl
"#;

const X_SHORT_LAW: &str = r#"theorem reject_short_full_sort_law
    : Equal (List Candidate) (greatest_k Candidate seed_cost three input)
        (sort Candidate (cost_ge Candidate seed_cost) input) =
  greatest_k_saturated Candidate seed_cost three input Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn cites(body: &Term, law: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == law)
        || body.children().into_iter().any(|child| cites(child, law))
}

/// Durable invariant. MEASURED: the exact trusted identities survive each
/// provider/module boundary after the baseline, and the accepted clients.
/// The generic and two saturated clients use the owned Transparent proof;
/// the independent value rows do not.
/// CLAIMED: the checked saturation law is reusable without new trust.
/// THE GAP: provider trust is inherited, and the finite fixture is not a
/// proof of the open statement.
#[test]
fn saturation_is_owned_generic_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    assert!(
        !env.globals
            .contains_key("Data.Collections.Derived.take::saturated"),
        "the provider prefix must not have loaded Derived"
    );
    let before = trusted(&env);
    load(&mut env, DERIVED);
    let after_derived = trusted(&env);
    assert_eq!(before, after_derived, "Derived adds no trusted identity");
    // NonEmpty brings in Derived, so it must not precede the baseline.
    load(&mut env, "Data.Collections.NonEmpty");
    let after_nonempty = trusted(&env);
    assert_eq!(
        after_derived, after_nonempty,
        "NonEmpty adds no trusted identity"
    );
    let owned = load(&mut env, ARGMIN);
    let after_argmin = trusted(&env);
    assert_eq!(
        after_nonempty, after_argmin,
        "Argmin adds no trusted identity"
    );
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "Argmin owns the law");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));

    env.elaborate_file(ACCEPTED)
        .expect("open law and all closed controls check");
    for (client, uses_law) in [
        ("greatest_k_saturated_open", true),
        ("c_law_four", true),
        ("c_law_nine", true),
        ("v_sort", false),
        ("v_greatest_four", false),
        ("v_greatest_nine", false),
        ("v_greatest_three", false),
        ("v_short_bound", false),
    ] {
        let (_, body) = env
            .env
            .transparent_body(env.globals[client])
            .unwrap_or_else(|| panic!("{client} must have a checked body"));
        assert_eq!(cites(&body, law), uses_law, "law citation in {client}");
    }
    let after_clients = trusted(&env);
    assert_eq!(
        after_argmin, after_clients,
        "clients add no trusted identity"
    );
    eprintln!(
        "trusted GlobalIds, providers → Derived → NonEmpty → Argmin → clients: {} → {} → {} → {} → {}",
        before.len(), after_derived.len(), after_nonempty.len(), after_argmin.len(), after_clients.len(),
    );
}

/// Durable invariant. MEASURED: each false value and law application is
/// refused inside its own theorem after a fresh prefix. Refl accepts the
/// expected lists at the same bounds; Proved closes the true law premises
/// but refuses the short bound, whose Bool control evaluates to False.
/// CLAIMED: saturation preserves stable tie order, not input order, and
/// cannot justify replacing a genuinely short prefix by the full sort.
/// THE GAP: these witnesses refute those substitutions, not every claim
/// about inputs outside the saturation premise.
#[test]
fn false_order_and_short_bound_claims_refuse_after_fresh_prefixes() {
    for twin in [
        X_INPUT_VALUE,
        X_INPUT_LAW,
        X_REVERSED_VALUE,
        X_REVERSED_LAW,
        X_SHORT_VALUE,
        X_SHORT_LAW,
    ] {
        let ast = parse_decls(twin).expect("isolated false claim parses");
        let [SourceDecl::TheoremDecl {
            name, span: claim, ..
        }] = ast.as_slice()
        else {
            panic!("expected one isolated false theorem");
        };
        let mut fresh = ElabEnv::new().expect("compiler base");
        load(&mut fresh, ARGMIN);
        fresh
            .elaborate_file(ACCEPTED)
            .unwrap_or_else(|error| panic!("accepted prefix for {name}: {error:?}"));
        let span = match fresh.elaborate_file(twin) {
            Err(ElabError::TypeMismatch { span, .. })
            | Err(ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                span,
            }) => span,
            other => panic!("{name} must refuse the false equality or premise: {other:?}"),
        };
        assert!(
            claim.start <= span.start && span.start < span.end && span.end <= claim.end,
            "{name} must refuse within its own declaration"
        );
        eprintln!("{name}: mismatch within its own declaration");
    }
}
