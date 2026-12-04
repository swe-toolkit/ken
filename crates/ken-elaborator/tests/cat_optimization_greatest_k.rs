//! Spec 72 §5: greatest-k laws and the AC-0 closed controls.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv};
use ken_kernel::{Decl, GlobalId, Term};

const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const LAW_CLIENTS: [(&str, &str, &[&str]); 8] = [
    (
        "checked_length",
        "greatest_k_length",
        &["a", "cost", "k", "xs"],
    ),
    (
        "checked_member",
        "greatest_k_member",
        &["a", "cost", "k", "xs", "y"],
    ),
    (
        "checked_sorted",
        "greatest_k_sorted",
        &["a", "cost", "k", "xs"],
    ),
    (
        "checked_ties",
        "greatest_k_ties_earliest",
        &["a", "cost", "k", "xs", "w"],
    ),
    (
        "checked_costlier_class",
        "greatest_k_costlier_class_selected",
        &["a", "cost", "k", "xs", "y", "z"],
    ),
    (
        "checked_separation",
        "greatest_k_separation",
        &["a", "cost", "k", "xs", "y", "z"],
    ),
    ("checked_one_nil", "greatest_k_one_nil", &["a", "cost"]),
    (
        "checked_one_cons",
        "greatest_k_one_cons",
        &["a", "cost", "x", "rest"],
    ),
];

const PREFIX: &str = r#"
import Algorithm.Optimization.Argmin
  (argmax, cost_ge, greatest_k, greatest_k_length, greatest_k_member,
    greatest_k_sorted, greatest_k_ties_earliest, greatest_k_costlier_class_selected,
    greatest_k_separation, greatest_k_one_nil, greatest_k_one_cons)
import Core.Classes.LawfulClasses (IsTrue, leq_nat)
import Data.Collections.Derived
  (take, filter, eq_from_ord, is_sorted as derived_sorted, length, list_elem)
import Data.Collections.NonEmpty (nonempty_cons)
import Data.Numeric.Nat.Order (min, lt_nat)

theorem checked_length (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
  : Equal Nat (length a (greatest_k a cost k xs)) (min k (length a xs)) =
  greatest_k_length a cost k xs

theorem checked_member (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a)
  : list_elem a y (greatest_k a cost k xs) → list_elem a y xs =
  greatest_k_member a cost k xs y

theorem checked_sorted (a : Type) (cost : a → Nat) (k : Nat) (xs : List a)
  : derived_sorted a (cost_ge a cost) (greatest_k a cost k xs) =
  greatest_k_sorted a cost k xs

theorem checked_ties (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (w : a)
  : Equal (List a)
      (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs))
      (take a
        (length a (filter a (eq_from_ord a (cost_ge a cost) w) (greatest_k a cost k xs)))
        (filter a (eq_from_ord a (cost_ge a cost) w) xs)) =
  greatest_k_ties_earliest a cost k xs w

theorem checked_costlier_class
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
  : list_elem a y (greatest_k a cost k xs)
    → list_elem a z xs
    → Equal Bool (lt_nat (cost y) (cost z)) True
    → Equal (List a)
        (filter a (eq_from_ord a (cost_ge a cost) z) (greatest_k a cost k xs))
        (filter a (eq_from_ord a (cost_ge a cost) z) xs) =
  greatest_k_costlier_class_selected a cost k xs y z

theorem checked_separation
    (a : Type) (cost : a → Nat) (k : Nat) (xs : List a) (y : a) (z : a)
  : list_elem a y (greatest_k a cost k xs)
    → list_elem a z xs
    → (list_elem a z (greatest_k a cost k xs) → Bottom)
    → IsTrue (leq_nat (cost z) (cost y)) =
  greatest_k_separation a cost k xs y z

theorem checked_one_nil (a : Type) (cost : a → Nat)
  : Equal (List a) (greatest_k a cost (Suc Zero) (Nil a)) (Nil a) =
  greatest_k_one_nil a cost

theorem checked_one_cons (a : Type) (cost : a → Nat) (x : a) (rest : List a)
  : Equal (List a) (greatest_k a cost (Suc Zero) (Cons a x rest))
      (Cons a (argmax a cost (nonempty_cons a x rest)) (Nil a)) =
  greatest_k_one_cons a cost x rest

data Item = A | B | C | D
const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
fn item_cost (x : Item) : Nat = match x { A ↦ two; B ↦ one; C ↦ two; D ↦ three }
const items : List Item = Cons Item A (Cons Item B (Cons Item C (Cons Item D (Nil Item))))

theorem control_k0 : Equal (List Item) (greatest_k Item item_cost Zero items) (Nil Item) = Proved

theorem control_k1 : Equal (List Item) (greatest_k Item item_cost one items) (Cons Item D (Nil Item)) = Refl

theorem control_k2 : Equal (List Item) (greatest_k Item item_cost two items)
    (Cons Item D (Cons Item A (Nil Item))) = Refl

theorem control_k4 : Equal (List Item) (greatest_k Item item_cost four items)
    (Cons Item D (Cons Item A (Cons Item C (Cons Item B (Nil Item))))) = Refl
"#;

const TWIN: &str = r#"
theorem refused_late_tie : Equal (List Item) (greatest_k Item item_cost two items)
    (Cons Item D (Cons Item C (Nil Item))) = Refl
"#;

const FIXTURE: &str = r#"
theorem population : Equal (List Item) items (Cons Item A (Cons Item B (Cons Item C (Cons Item D (Nil Item))))) = Refl

theorem a_cost : Equal Nat (item_cost A) (Suc (Suc Zero)) = Proved
theorem b_cost : Equal Nat (item_cost B) (Suc Zero) = Proved
theorem c_cost : Equal Nat (item_cost C) (Suc (Suc Zero)) = Proved
theorem d_cost : Equal Nat (item_cost D) (Suc (Suc (Suc Zero))) = Proved

theorem swapped_tie_chooses_c : Equal (List Item)
  (greatest_k Item item_cost two (Cons Item C (Cons Item B (Cons Item A (Cons Item D (Nil Item))))))
  (Cons Item D (Cons Item C (Nil Item))) = Refl
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Order",
        "Data.Collections.List",
        "Data.Collections.Derived",
        "Data.Collections.NonEmpty",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(&mut env, ARGMIN);
    let after = trusted(&env);
    assert_eq!(before, after, "Argmin must add no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "Argmin owns no trusted identity"
    );
    let clients = env
        .elaborate_file(PREFIX)
        .expect("the complete AC-0 prefix must check");
    assert_eq!(
        trusted(&env),
        after,
        "the prefix must add no trusted identity"
    );
    eprintln!(
        "Argmin trusted GlobalIds: {} → {}; AC-0 prefix: {} declarations",
        before.len(),
        after.len(),
        clients.len()
    );
    (env, owned, clients)
}

fn owned_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    id
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
    };
    body
}

fn assert_open_application(mut proof: &Term, law: GlobalId, row: &str, params: &[&str]) {
    for param in params {
        let Term::Lam(_, next) = proof else {
            panic!("{row} must abstract {param}")
        };
        proof = next;
    }
    for (index, param) in params.iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("{row} must pass open {param}")
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(i) if *i == index),
            "{row} must pass open {param} in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "{row} must apply its exact owned law"
    );
}

/// Durable invariant. MEASURED: the selector and comparator have checked
/// bodies, the eight public signatures accept open applications, and the
/// trusted identity sets are equal. CLAIMED: this API is checked without
/// added trust or a candidate equality constraint. THE GAP: inherited
/// trust still applies; the client does not assert a unique proof route.
#[test]
fn all_open_laws_apply_the_owned_exports_without_new_trust() {
    let (env, owned, clients) = prefix();
    let id = |name| owned_id(&env, &owned, &format!("{ARGMIN}.{name}"));
    let mut exports = BTreeSet::new();
    for name in ["cost_ge", "greatest_k"]
        .into_iter()
        .chain(LAW_CLIENTS.map(|(_, law, _)| law))
    {
        let global = id(name);
        body(&env, global);
        assert!(
            exports.insert(global),
            "distinct Argmin identity for {name}"
        );
    }
    for (row, law, params) in LAW_CLIENTS {
        assert_open_application(
            body(&env, owned_id(&env, &clients, row)),
            id(law),
            row,
            params,
        );
    }
}

/// Durable invariant. MEASURED: the original labelled input at bounds
/// 0, 1, 2 and 4 checks against literal lists, and reversing only the
/// tied candidates reverses the cutoff winner. CLAIMED: this cutoff uses
/// input order, not a fixed label preference. THE GAP: the examples are
/// finite; the public class-prefix law covers the generic property.
#[test]
fn closed_prefixes_keep_the_earlier_of_distinct_tied_candidates() {
    let (mut env, _, clients) = prefix();
    for row in ["control_k0", "control_k1", "control_k2", "control_k4"] {
        body(&env, owned_id(&env, &clients, row));
    }
    env.elaborate_file(FIXTURE).expect(
        "the exact population and costs must check; swapping A and C must change the cutoff winner",
    );
    eprintln!(
        "greatest-k controls: [], [D], [D,A], [D,A,C,B]; swapping A and C at k=2 gives [D,C]"
    );
}

/// Durable invariant. MEASURED: after the same-input [D, A] control
/// checks, the isolated, parsed [D, C] theorem is rejected. CLAIMED: C
/// cannot replace A at the original cutoff. THE GAP: this finite fixture
/// does not characterize every tie, nor does it require a diagnostic.
#[test]
fn late_tie_result_is_rejected_after_the_accepted_prefix() {
    let (mut env, _, _) = prefix();
    let ast = parse_decls(TWIN).expect("isolated twin parses");
    let [SourceDecl::TheoremDecl { name, .. }] = ast.as_slice() else {
        panic!("the twin must be one theorem");
    };
    assert_eq!(name, "refused_late_tie");
    let refusal = env
        .elaborate_file(TWIN)
        .expect_err("the late-tie result [D, C] must be refused");
    eprintln!("refused_late_tie (observed diagnostic): {refusal:?}");
}
