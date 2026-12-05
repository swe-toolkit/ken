//! Greatest-k cost-order invariance, spec 72 §5.3 and frame AC-2.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId};

const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const LAW: &str = "Algorithm.Optimization.Argmin.greatest_k_cost_order_invariant";
const IMPORTS: &str = r#"
import Algorithm.Optimization.Argmin (greatest_k, greatest_k_cost_order_invariant)
import Core.Function.Combinators (comp)
import Data.Numeric.Nat.Order (lt_nat)
"#;

const GENERIC_CLIENT: &str = r#"
theorem greatest_k_generic (a : Type) (cost : a → Nat) (f : Nat → Nat)
    (same_order : (i : Nat) → (j : Nat) → Equal Bool (lt_nat (f i) (f j)) (lt_nat i j))
    (k : Nat) (xs : List a)
  : Equal (List a) (greatest_k a (comp a Nat Nat f cost) k xs) (greatest_k a cost k xs) =
  greatest_k_cost_order_invariant a cost f same_order k xs
"#;

const FIXTURE: &str = r#"
data Item = A | B | C | D
const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
fn item_cost (x : Item) : Nat = match x { A ↦ two; B ↦ one; C ↦ two; D ↦ three }
fn flatten (n : Nat) : Nat = Zero
const items : List Item = Cons Item A (Cons Item B (Cons Item C (Cons Item D (Nil Item))))

theorem original_shortlist : Equal (List Item) (greatest_k Item item_cost two items)
    (Cons Item D (Cons Item A (Nil Item))) = Refl
theorem flattened_shortlist : Equal (List Item)
    (greatest_k Item (comp Item Nat Nat flatten item_cost) two items)
    (Cons Item A (Cons Item B (Nil Item))) = Refl
theorem original_comparison : Equal Bool (lt_nat one two) True = Proved
theorem flattened_comparison : Equal Bool (lt_nat (flatten one) (flatten two)) False = Proved
"#;

const REFUSED_TWIN: &str = r#"
theorem flattened_keeps_original : Equal (List Item)
    (greatest_k Item (comp Item Nat Nat flatten item_cost) two items)
    (Cons Item D (Cons Item A (Nil Item))) = Refl
"#;

fn roots_load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_providers() -> ElabEnv {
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
        roots_load(&mut env, provider);
    }
    env
}

/// Durable invariant. MEASURED: Argmin preserves the exact provider trust set,
/// owns a Transparent theorem, and a separate client can import and apply it
/// at open costs, transform, bound and input list. CLAIMED: §5.3 exports a
/// checked law usable with only `same_order` and adds no trust. THE GAP: this
/// compares local trust deltas; the providers' inherited trust is unchanged.
#[test]
fn greatest_k_order_is_public_checked_and_adds_no_trust() {
    let mut env = load_providers();
    let before = trusted(&env);
    let owned = roots_load(&mut env, ARGMIN);
    let after = trusted(&env);
    assert_eq!(
        before, after,
        "Argmin must add no trusted GlobalId identity"
    );
    eprintln!(
        "Argmin trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );

    let id = env.globals[LAW];
    assert!(owned.contains(&id), "Argmin must own the exported law");
    assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    env.elaborate_file(&[IMPORTS, GENERIC_CLIENT].concat())
        .expect("the open client must apply the exported law with only same_order");
    assert_eq!(after, trusted(&env), "the client must add no trust");
}

/// Durable invariant. MEASURED: kernel-checked closed rows pin the two
/// literal shortlists and opposite `lt_nat` outcomes at (1, 2); the isolated
/// twin reuses the original shortlist assertion with flattened costs and is
/// refused. CLAIMED: dropping `same_order` makes invariance false on this
/// shared input. THE GAP: the finite witness disproves an unconditional law,
/// not invariance for every transform that violates the premise.
#[test]
fn flattening_breaks_a_strict_comparison_and_changes_the_shortlist() {
    let mut env = load_providers();
    roots_load(&mut env, ARGMIN);
    env.elaborate_file(&[IMPORTS, FIXTURE].concat())
        .expect("original [D, A], flattened [A, B], and opposite comparisons must check");
    let refusal = env
        .elaborate_file(REFUSED_TWIN)
        .expect_err("flattened costs must not give the original [D, A] shortlist");
    assert!(
        matches!(&refusal, ElabError::TypeMismatch { span, .. }
            if REFUSED_TWIN.get(span.start..span.end) == Some("Refl")),
        "expected a type mismatch at the twin's proof: {refusal:?}"
    );
}
