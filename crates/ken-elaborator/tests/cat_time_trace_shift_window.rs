//! Spec 69 §30: checked trace shifting and its Nat Order dependencies.
//! The embedded clients are the two Ken fences from CV seed revision
//! a9836eb321f3f56bb5250db271a6cefa7dae9a69; no seed file is needed at runtime.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const ORDER: &str = "Data.Numeric.Nat.Order";
const LAW: &str = "trace_window_shift";
const OPEN: &str = "window_shift";
const LT_CANCEL: &str = "lt_nat::add_cancel_r";
const LEQ_CANCEL: &str = "leq_nat_add_right_equiv";
const DECISION: &str = "event_in_window_shift";
const KEEP: &str = "window_shift_keep";

const PREFIX: &str = r#"
import Core.Classes.LawfulClasses (leq_nat)

import Data.Numeric.Nat.Arithmetic (add)

import Data.Numeric.Nat.Order (leq_nat_add_right_equiv, lt_nat)

import Data.Time.EventTrace (Event, MkEvent, trace_window, event_shift, trace_shift, trace_window_shift)

theorem window_shift
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p (add lo k) (add hi k) (trace_shift p k tr))
        (trace_shift p k (trace_window p lo hi tr)) =
  trace_window_shift p k lo hi tr

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

const early : List (Event Bool) = Cons (Event Bool) (MkEvent Bool one True) (Nil (Event Bool))

theorem shifted_bounds_keep
    : Equal
        (List (Event Bool))
        (trace_window Bool (add Zero two) (add two two) (trace_shift Bool two early))
        (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool))) =
  Refl

theorem unshifted_bounds_empty
    : Equal (List (Event Bool)) (trace_window Bool Zero two (trace_shift Bool two early)) (Nil (Event Bool)) =
  Proved

theorem shifted_window_of_early
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_window Bool Zero two early))
        (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool))) =
  Refl

theorem zero_shift_unshifted_bounds
    : Equal
        (List (Event Bool))
        (trace_window Bool Zero two (trace_shift Bool Zero early))
        (trace_shift Bool Zero (trace_window Bool Zero two early)) =
  Refl

const four : Nat = Suc three
const five : Nat = Suc (Suc three)
const seven : Nat = Suc (Suc five)

const late_event : Event Bool = MkEvent Bool five True
const early_false_event : Event Bool = MkEvent Bool one False
const early_true_event : Event Bool = MkEvent Bool one True
const middle_event : Event Bool = MkEvent Bool four False

const trace_order_probe : List (Event Bool) =
  Cons (Event Bool) late_event
    (Cons (Event Bool) early_false_event
      (Cons (Event Bool) early_true_event
        (Cons (Event Bool) middle_event (Nil (Event Bool)))))

const trace_order_shifted : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool seven True)
    (Cons (Event Bool) (MkEvent Bool three False)
      (Cons (Event Bool) (MkEvent Bool three True)
        (Cons (Event Bool) (MkEvent Bool (Suc five) False) (Nil (Event Bool)))))

theorem event_shift_time_and_payload
    : Equal
        (Event Bool)
        (event_shift Bool two (MkEvent Bool one True))
        (MkEvent Bool three True) =
  Refl

theorem trace_shift_order_payload_and_no_sort
    : Equal
        (List (Event Bool))
        (trace_shift Bool two trace_order_probe)
        trace_order_shifted =
  Refl

const duplicate_event : Event Bool = MkEvent Bool one True
const duplicate_trace : List (Event Bool) =
  Cons (Event Bool) duplicate_event
    (Cons (Event Bool) duplicate_event (Nil (Event Bool)))
const shifted_duplicate_trace : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool three True)
    (Cons (Event Bool) (MkEvent Bool three True) (Nil (Event Bool)))

theorem trace_shift_duplicate_multiplicity
    : Equal
        (List (Event Bool))
        (trace_shift Bool two duplicate_trace)
        shifted_duplicate_trace =
  Refl

theorem leq_add_right_equiv_open
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool
        (leq_nat (add a c) (add b c))
        (leq_nat a b) =
  leq_nat_add_right_equiv a b c

theorem lt_add_cancel_right_open
      (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool
        (lt_nat (add a c) (add b c))
        (lt_nat a b) =
  (proof add_cancel_r for lt_nat) a b c

theorem leq_add_right_true_closed
    : Equal Bool
        (leq_nat (add one two) (add two two))
        (leq_nat one two) =
  Proved

theorem leq_add_right_false_closed
    : Equal Bool
        (leq_nat (add two two) (add one two))
        (leq_nat two one) =
  Proved

theorem lt_add_cancel_right_true_closed
    : Equal Bool
        (lt_nat (add one two) (add two two))
        (lt_nat one two) =
  Proved

theorem lt_add_cancel_right_false_closed
    : Equal Bool
        (lt_nat (add two two) (add one two))
        (lt_nat two one) =
  Proved
"#;

const TWIN: &str = r#"
theorem window_shift_unshifted_bounds
      (p : Type) (k : Nat) (lo : Nat) (hi : Nat) (tr : List (Event p))
    : Equal
        (List (Event p))
        (trace_window p lo hi (trace_shift p k tr))
        (trace_shift p k (trace_window p lo hi tr)) =
  trace_window_shift p k lo hi tr
"#;

// Observe the truth values independently of the seed's equalities between
// two comparisons, which alone would accept a constant comparison.
const ORDER_OUTCOMES: &str = r#"
theorem leq_with_shift_is_true : Equal Bool (leq_nat (add one two) (add two two)) True = Proved
theorem leq_with_shift_is_false : Equal Bool (leq_nat (add two two) (add one two)) False = Proved
theorem lt_with_shift_is_true : Equal Bool (lt_nat (add one two) (add two two)) True = Proved
theorem lt_with_shift_is_false : Equal Bool (lt_nat (add two two) (add one two)) False = Proved
"#;

const ORDER_TWIN: &str = r#"
theorem lt_one_sided (a : Nat) (b : Nat) (c : Nat)
    : Equal Bool (lt_nat (add a c) b) (lt_nat a b) =
  (proof add_cancel_r for lt_nat) a b c
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_trust_neutral(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let before = trusted(env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(env, module);
    let after = trusted(env);
    assert_eq!(before, after, "{module} adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "{module} owns no trusted identity"
    );
    eprintln!(
        "{module} trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    owned
}

fn owned_id(env: &ElabEnv, owned: &[GlobalId], name: &str) -> GlobalId {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    id
}

fn module_id(env: &ElabEnv, owned: &[GlobalId], module: &str, name: &str) -> GlobalId {
    owned_id(env, owned, &format!("{module}.{name}"))
}

fn body(env: &ElabEnv, id: GlobalId) -> &Term {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
    };
    body
}

fn cites(term: &Term, dependency: GlobalId) -> bool {
    matches!(term, Term::Const { id, .. } if *id == dependency)
        || term
            .children()
            .into_iter()
            .any(|child| cites(child, dependency))
}

/// Durable invariant. MEASURED: both packages preserve their provider-first
/// trusted identities, the checked bodies cite the named owned dependencies,
/// and the two window helpers remain private. CLAIMED: translation of the
/// window needs only checked lemmas. THE GAP: inherited trust still applies.
#[test]
fn shift_and_cancellations_are_owned_checked_and_trust_neutral() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Core.Logic.OrdResult",
        "Data.Numeric.Nat.Arithmetic",
    ] {
        load(&mut env, provider);
    }
    let owned_order = load_trust_neutral(&mut env, ORDER);
    let order_ids = [LEQ_CANCEL, LT_CANCEL].map(|law| module_id(&env, &owned_order, ORDER, law));
    for id in order_ids {
        body(&env, id);
    }
    let mut ids: BTreeSet<_> = order_ids.into_iter().collect();
    assert_eq!(ids.len(), order_ids.len(), "distinct owned Order laws");

    for provider in [
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Data.Collections.Derived",
    ] {
        load(&mut env, provider);
    }
    let owned_trace = load_trust_neutral(&mut env, TRACE);
    let id = |name| module_id(&env, &owned_trace, TRACE, name);
    for name in ["event_shift", "trace_shift", LAW, DECISION, KEEP] {
        let global = id(name);
        body(&env, global);
        assert!(ids.insert(global), "distinct checked identity for {name}");
    }
    let law = body(&env, id(LAW));
    for name in [
        KEEP,
        DECISION,
        "trace_shift",
        "event_shift",
        "trace_window",
        "event_in_window",
    ] {
        assert!(cites(law, id(name)), "{LAW} must cite owned {name}");
    }
    let decision = body(&env, id(DECISION));
    for (name, id) in [LEQ_CANCEL, LT_CANCEL].into_iter().zip(order_ids) {
        assert!(
            cites(decision, id),
            "{DECISION} must cite owned {ORDER}.{name}"
        );
    }
    for (module, name) in [
        (TRACE, DECISION),
        (TRACE, KEEP),
        (TRACE, "window_keep"),
        (ORDER, "leq_nat_cong_two"),
    ] {
        match env.elaborate_file(&format!("import {module} ({name})")) {
            Err(ElabError::UnboundName { name: unbound, .. }) => {
                assert_eq!(unbound, format!("{module}.{name}"))
            }
            other => panic!("{module}.{name} must stay unimportable: {other:?}"),
        }
    }
}

fn assert_application(mut proof: &Term, law: GlobalId, name: &str, params: &[&str]) {
    for param in params {
        let Term::Lam(_, inner) = proof else {
            panic!("{name} must abstract {param}")
        };
        proof = inner;
    }
    for (index, param) in params.iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("{name} must pass {param} to the owned law")
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{name} must pass open {param} in order"
        );
        proof = fun;
    }
    assert!(
        matches!(proof, Term::Const { id, .. } if *id == law),
        "{name} must apply the exact owned law"
    );
}

fn accepted_prefix(env: &mut ElabEnv) -> Vec<GlobalId> {
    let before = trusted(env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("full CV accepted fence checks");
    assert_eq!(trusted(env), before, "the accepted client adds no trust");
    clients
}

fn trace_client() -> (ElabEnv, GlobalId, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, TRACE);
    let law = module_id(&env, &owned, TRACE, LAW);
    let clients = accepted_prefix(&mut env);
    (env, law, clients)
}

/// Durable invariant. MEASURED: the open row passes all five variables to
/// the checked law, while the four closed controls use independent proofs.
/// CLAIMED: the k=2 case separates the twin's endpoints and k=0 does not.
/// THE GAP: these finite controls do not prove the generic theorem.
#[test]
fn open_client_uses_the_law_and_closed_controls_ground_the_twin() {
    let (mut env, law, clients) = trace_client();
    let client = |name| body(&env, owned_id(&env, &clients, name));
    assert_application(client(OPEN), law, OPEN, &["p", "k", "lo", "hi", "tr"]);
    for name in [
        "shifted_bounds_keep",
        "unshifted_bounds_empty",
        "shifted_window_of_early",
        "zero_shift_unshifted_bounds",
    ] {
        assert!(
            !cites(client(name), law),
            "{name} must check independently of the open law"
        );
    }
    // Keep the concrete shift and expected timestamp independent of the
    // fixture aliases used by the closed controls.
    env.elaborate_file(
        r#"
        theorem shift_input_is_two : Equal Nat two (Suc (Suc Zero)) = Proved
        theorem shifted_time_is_three : Equal Nat three (Suc (Suc (Suc Zero))) = Proved
    "#,
    )
    .expect("the closed controls must use the ruled k=2 shift and time 3");
    eprintln!(
        "CV prefix: {} checked declarations; k=2 separates the endpoints, k=0 agrees",
        clients.len()
    );
}

/// Durable invariant. MEASURED: the three closed CV shift rows check direct
/// equalities against concrete events or lists. CLAIMED: these examples
/// distinguish changed payload, either sort direction, a swapped tie, and
/// lost multiplicity. THE GAP: they do not characterize all traces or types.
#[test]
fn closed_shift_rows_preserve_payload_order_and_duplicates() {
    let (env, _, clients) = trace_client();
    for (name, operation) in [
        ("event_shift_time_and_payload", "event_shift"),
        ("trace_shift_order_payload_and_no_sort", "trace_shift"),
        ("trace_shift_duplicate_multiplicity", "trace_shift"),
    ] {
        let id = owned_id(&env, &clients, name);
        let Some(Decl::Transparent { ty, .. }) = env.env.lookup(id) else {
            panic!("{name} must be checked");
        };
        let operation = env.globals[&format!("{TRACE}.{operation}")];
        assert!(cites(ty, operation), "{name} must check the actual shift");
        eprintln!("{name}: accepted");
    }
}

fn assert_refusal(env: &mut ElabEnv, source: &str, subject: &str, proof: &str) {
    let ast = parse_decls(source).expect("isolated refusal parses");
    let [SourceDecl::TheoremDecl {
        name, span, body, ..
    }] = ast.as_slice()
    else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], proof);
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason }) if proof == "Refl" && &at == token => {
            eprintln!("{subject}: elaboration TypeMismatch at {at:?}: {reason}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof != "Refl"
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

/// Durable invariant. MEASURED: the CV clients apply both public laws to open
/// arguments, observe both Boolean outcomes for a shared shift, and reject a
/// one-sided cancellation. CLAIMED: the imported laws cancel a shared right
/// summand. THE GAP: the closed pairs and one refusal are finite controls.
#[test]
fn order_imports_cancel_a_shared_summand_not_a_one_sided_shift() {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, ORDER);
    let keys = [LT_CANCEL, LEQ_CANCEL].map(|law| module_id(&env, &owned, ORDER, law));
    load(&mut env, TRACE);
    let clients = accepted_prefix(&mut env);
    for (name, law) in ["lt_add_cancel_right_open", "leq_add_right_equiv_open"]
        .into_iter()
        .zip(keys)
    {
        assert_application(
            body(&env, owned_id(&env, &clients, name)),
            law,
            name,
            &["a", "b", "c"],
        );
    }
    env.elaborate_file(ORDER_OUTCOMES)
        .expect("strict and non-strict comparisons yield True and False with shared shift two");
    eprintln!("CV order clients: open a,b,c and both True/False pairs at shift two accepted");
    assert_refusal(
        &mut env,
        ORDER_TWIN,
        "lt_one_sided",
        "(proof add_cancel_r for lt_nat) a b c",
    );
}

/// Durable invariant. MEASURED: the same law application refuses with the
/// unshifted bounds after a fresh accepted prefix. CLAIMED: it cannot prove
/// that different statement. THE GAP: the k=0 control makes the distinction
/// non-universal, and the two closed k=2 outcomes ground the counterexample.
#[test]
fn unshifted_bounds_refuse_after_the_accepted_prefix() {
    let (mut env, _, _) = trace_client();
    assert_refusal(
        &mut env,
        TWIN,
        "window_shift_unshifted_bounds",
        "trace_window_shift p k lo hi tr",
    );
}

/// Durable invariant. MEASURED: bare Refl and Proved refuse on the open
/// conclusion. CLAIMED: the accepted open client is not either computation
/// terminal. THE GAP: these probes do not require a unique proof strategy.
#[test]
fn open_shift_goal_refuses_refl_and_proved() {
    let ast = parse_decls(PREFIX).expect("accepted prefix parses");
    let mut heads = ast.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, span, body, ..
        } if name == OPEN => Some(&PREFIX[span.start..body.span().start]),
        _ => None,
    });
    let head = heads.next().expect("open window client exists");
    assert!(heads.next().is_none(), "open window client is unique");
    for (subject, proof) in [("open_refl", "Refl"), ("open_proved", "Proved")] {
        let source = format!("{}{proof}\n", head.replacen(OPEN, subject, 1));
        let (mut env, _, _) = trace_client();
        assert_refusal(&mut env, &source, subject, proof);
    }
}
