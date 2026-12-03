//! Argmin/argmax duality (Spec 72 §3.10), using the checked AC-0 client
//! rather than an unassembled conformance seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Optimization.Argmin";
const LAW: &str = "Algorithm.Optimization.Argmin.argmin_reversed_cost_argmax";
const PRIVATE_HELPERS: [&str; 2] = ["select_from_order_agree", "costlier"];

const ACCEPTED: &str = r#"
import Algorithm.Optimization.Argmin (argmin, argmax, argmin_reversed_cost_argmax)
import Data.Collections.NonEmpty (NonEmpty, nonempty_cons)
import Data.Numeric.Nat.Order (lt_nat)

const one : Nat = Suc Zero
const two : Nat = Suc one

fn label_cost (n : Nat) : Nat =
  match n {
    Zero ↦ one;
    Suc m ↦ two
  }

fn reversed_cost (n : Nat) : Nat =
  match n {
    Zero ↦ one;
    Suc m ↦ Zero
  }

const labelled : NonEmpty Nat =
  nonempty_cons Nat Zero (Cons Nat one (Cons Nat two (Nil Nat)))

const pair : NonEmpty Nat =
  nonempty_cons Nat Zero (Cons Nat one (Nil Nat))

theorem reversed_open
      (a : Type) (cost : a → Nat) (reversed : a → Nat)
      (reverses : (x : a) → (y : a) → Equal Bool (lt_nat (reversed x) (reversed y)) (lt_nat (cost y) (cost x)))
      (xs : NonEmpty a)
    : Equal a (argmin a reversed xs) (argmax a cost xs) =
  argmin_reversed_cost_argmax a cost reversed reverses xs

theorem reverses_labels (x : Nat) (y : Nat)
    : Equal Bool (lt_nat (reversed_cost x) (reversed_cost y)) (lt_nat (label_cost y) (label_cost x)) =
  match x {
    Zero ↦ match y { Zero ↦ Proved; Suc m ↦ Proved };
    Suc n ↦ match y { Zero ↦ Proved; Suc m ↦ Proved }
  }

theorem argmax_tie_earliest : Equal Nat (argmax Nat label_cost labelled) one = Proved

theorem argmin_tie_earliest : Equal Nat (argmin Nat reversed_cost labelled) one = Proved

theorem tie_instance
    : Equal Nat (argmin Nat reversed_cost labelled) (argmax Nat label_cost labelled) =
  argmin_reversed_cost_argmax Nat label_cost reversed_cost reverses_labels labelled

theorem pair_argmin : Equal Nat (argmin Nat label_cost pair) Zero = Proved

theorem pair_argmax : Equal Nat (argmax Nat label_cost pair) one = Proved
"#;

// Check the actual AC-0 input, not another list that happens to contain a tie.
const TIE_POPULATION: &str = r#"
import Data.Collections.NonEmpty (nonempty_to_list)

theorem labelled_population
    : Equal (List Nat) (nonempty_to_list Nat labelled)
        (Cons Nat Zero (Cons Nat (Suc Zero) (Cons Nat (Suc (Suc Zero)) (Nil Nat)))) =
  Refl
"#;

const TIE_BEHAVIOR: &str = r#"
theorem cost_head : Equal Nat (label_cost Zero) (Suc Zero) = Proved

theorem cost_first_tied : Equal Nat (label_cost (Suc Zero)) (Suc (Suc Zero)) = Proved

theorem cost_second_tied : Equal Nat (label_cost (Suc (Suc Zero))) (Suc (Suc Zero)) = Proved

theorem reversed_head : Equal Nat (reversed_cost Zero) (Suc Zero) = Proved

theorem reversed_first_tied : Equal Nat (reversed_cost (Suc Zero)) Zero = Proved

theorem reversed_second_tied : Equal Nat (reversed_cost (Suc (Suc Zero))) Zero = Proved

const swapped_tie : NonEmpty Nat =
  nonempty_cons Nat Zero (Cons Nat (Suc (Suc Zero)) (Cons Nat (Suc Zero) (Nil Nat)))

theorem argmax_swapped_tie_earliest
    : Equal Nat (argmax Nat label_cost swapped_tie) (Suc (Suc Zero)) = Proved

theorem argmin_swapped_tie_earliest
    : Equal Nat (argmin Nat reversed_cost swapped_tie) (Suc (Suc Zero)) = Proved
"#;

const TWIN: &str = r#"
theorem unreversed_twin
    : Equal Nat (argmin Nat label_cost pair) (argmax Nat label_cost pair) =
  Proved
"#;

fn load(env: &mut ElabEnv, package: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], package)
        .unwrap_or_else(|err| panic!("{package} must root-load: {err:?}"))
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

/// Durable invariant. MEASURED: the law and two helpers have checked,
/// package-owned bodies; the helpers refuse selective imports; the exact
/// inherited trust set persists. CLAIMED: Argmin exports the duality law
/// without adding trust. THE GAP: this is not a census of all private names
/// and does not discharge assumptions inherited from providers.
#[test]
fn reversed_cost_law_and_helpers_are_checked_owned_and_trust_neutral() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.List",
        "Data.Collections.Derived",
        "Data.Collections.NonEmpty",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    eprintln!(
        "Argmin trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert!(!before.is_empty(), "provider trust must be populated");
    assert_eq!(after, before, "Argmin adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "Argmin owns no trusted identity"
    );
    let law = checked_body(&env, &owned, LAW);
    for helper in PRIVATE_HELPERS {
        let qualified = format!("{PACKAGE}.{helper}");
        checked_body(&env, &owned, &qualified);
        assert!(
            cites(law, env.globals[&qualified]),
            "the checked law must cite {qualified}"
        );
    }
    for helper in PRIVATE_HELPERS {
        let mut client = ElabEnv::new().expect("compiler base");
        load(&mut client, PACKAGE);
        match client.elaborate_file(&format!("import {PACKAGE} ({helper})")) {
            Err(ElabError::UnboundName { name, span }) => {
                assert_eq!(name, format!("{PACKAGE}.{helper}"));
                eprintln!("{name} refuses selective import at {span:?}");
            }
            other => panic!("{helper} must stay unimportable: {other:?}"),
        }
    }
}

fn check_accepted() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let client = env
        .elaborate_file(ACCEPTED)
        .expect("the complete AC-0 accepted client checks");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, client)
}

fn assert_open_application(mut term: &Term, law: GlobalId) {
    let params = ["a", "cost", "reversed", "reverses", "xs"];
    for param in params {
        let Term::Lam(_, inner) = term else {
            panic!("reversed_open must abstract {param}");
        };
        term = inner;
    }
    for (index, param) in params.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = term else {
            panic!("reversed_open must pass {param} to the owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "reversed_open must pass the open variable {param} to the owned law"
        );
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "reversed_open must apply the exact owned law"
    );
}

/// Durable invariant. MEASURED: the selectively imported law checks in an
/// open client with all five arguments and in a concrete non-head tie.
/// The checked list view contains both distinct candidates in order, the cost
/// checks establish the tie under both costs, and swapping the tied candidates
/// changes both results. CLAIMED: both selectors keep the earlier tied label
/// in these instances. THE GAP: the closed computations alone do not
/// establish the generic law.
#[test]
fn open_and_tie_clients_apply_the_law_with_independent_controls() {
    let (mut env, client) = check_accepted();
    let law = env.globals[LAW];
    assert_open_application(checked_body(&env, &client, "reversed_open"), law);
    assert!(
        cites(checked_body(&env, &client, "tie_instance"), law),
        "tie_instance must cite the exact owned law"
    );
    for control in [
        "reverses_labels",
        "argmax_tie_earliest",
        "argmin_tie_earliest",
        "pair_argmin",
        "pair_argmax",
    ] {
        assert!(
            !cites(checked_body(&env, &client, control), law),
            "{control} must check independently of the law"
        );
    }
    let before = trusted(&env);
    env.elaborate_file(TIE_POPULATION)
        .expect("labelled must contain Zero, one, and two in order for the non-head tie");
    env.elaborate_file(TIE_BEHAVIOR).expect(
        "both non-head candidates tie under both costs and swapping them changes the winner",
    );
    assert_eq!(trusted(&env), before, "the tie witnesses add no trust");
    eprintln!(
        "AC-0 client: {} declarations; both selectors choose one on [0, 1, 2] and two on [0, 2, 1]",
        client.len()
    );
}

fn assert_refusal(source: &str, subject: &str, proof: &str) {
    let decls = parse_decls(source).expect("the isolated probe parses");
    let [SourceDecl::TheoremDecl { name, span, .. }] = decls.as_slice() else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let proof_start = source.rfind(proof).expect("probe proof is present");
    let proof_end = proof_start + proof.len();
    let (mut env, _) = check_accepted();
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason })
            if proof == "Refl"
                && reason == "Refl: the two sides of the goal are not convertible"
                && (at.start, at.end) == (proof_start, proof_end) =>
        {
            eprintln!("{subject}: {reason} at {at:?}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof != "Refl"
            && span.start <= at.start
            && at.start <= proof_start
            && proof_end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the direct, non-reversed equality refuses in
/// the same `Proved` form as both accepted value controls. CLAIMED: the twin
/// separates the selectors on costs 1 then 2. THE GAP: this is not a census
/// of all costs that fail the reversal premise.
#[test]
fn unreversed_pair_refuses_after_a_fresh_accepted_prefix() {
    assert_refusal(TWIN, "unreversed_twin", "Proved");
}

/// Durable invariant. MEASURED: two bare proof forms refuse on the open goal;
/// the otherwise valid application refuses with the premise arguments swapped.
/// CLAIMED: computation alone does not close this client and the pointwise
/// premise is oriented. THE GAP: this does not prescribe a unique proof.
#[test]
fn open_goal_refuses_computation_and_the_swapped_premise() {
    let decls = parse_decls(ACCEPTED).expect("accepted client parses");
    let mut open = decls.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, body, span, ..
        } if name == "reversed_open" => Some(&ACCEPTED[span.start..body.span().start]),
        _ => None,
    });
    let prefix = open.next().expect("reversed_open is present");
    assert!(open.next().is_none(), "reversed_open is unique");
    for (name, body) in [
        ("probe_refl", "Refl"),
        ("probe_proved", "Proved"),
        (
            "probe_swapped_premise",
            "argmin_reversed_cost_argmax a cost reversed (λx. λy. reverses y x) xs",
        ),
    ] {
        let probe = format!("{}{body}\n", prefix.replacen("reversed_open", name, 1));
        assert_refusal(&probe, name, body);
    }
}
