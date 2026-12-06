//! Spec 69 §32: shifting every trace of a batch preserves the batch merge.
//! The Ken clients follow the Architect AC-0 seed contract for
//! SPEC-TIME-TRACE-SHIFT-MERGE-ALL; no seed file is read at runtime.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "trace_shift_merge_all";

const PREFIX: &str = r#"
import Data.Time.EventTrace (Event, MkEvent, trace_merge_all, trace_shift, trace_shift_merge_all)

import Data.Collections.Derived (map)

const zero : Nat = Zero
const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

theorem open_shift_merge_all
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  trace_shift_merge_all p k traces

const first : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool zero True) (Nil (Event Bool))
const second : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False) (Nil (Event Bool))
const batch : List (List (Event Bool)) =
  Cons (List (Event Bool)) first
    (Cons (List (Event Bool)) second (Nil (List (Event Bool))))
const empty_batch : List (List (Event Bool)) = Nil (List (Event Bool))

const shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))

const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_batch_merge_closed
    : Equal (List (Event Bool)) (trace_shift Bool two (trace_merge_all Bool batch)) shifted_expected =
  Refl

theorem merge_of_shifted_batch_closed
    : Equal
        (List (Event Bool))
        (trace_merge_all
          Bool
          (map (List (Event Bool)) (List (Event Bool)) (trace_shift Bool two) batch))
        shifted_expected =
  Refl

theorem first_only_shift_closed
    : Equal
        (List (Event Bool))
        (trace_merge_all
          Bool
          (Cons (List (Event Bool)) (trace_shift Bool two first)
            (Cons (List (Event Bool)) second (Nil (List (Event Bool))))))
        one_sided_expected =
  Refl

theorem zero_shift_first_only_agrees
    : Equal
        (List (Event Bool))
        (trace_shift Bool zero (trace_merge_all Bool batch))
        (trace_merge_all
          Bool
          (Cons (List (Event Bool)) (trace_shift Bool zero first)
            (Cons (List (Event Bool)) second (Nil (List (Event Bool)))))) =
  Refl

theorem empty_batch_by_law
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all
          Bool
          (map (List (Event Bool)) (List (Event Bool)) (trace_shift Bool two) empty_batch)) =
  trace_shift_merge_all Bool two empty_batch

theorem empty_batch_by_proved
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool empty_batch))
        (trace_merge_all
          Bool
          (map (List (Event Bool)) (List (Event Bool)) (trace_shift Bool two) empty_batch)) =
  Proved
"#;

const OPEN_REFL: &str = r#"
theorem open_shift_merge_all_refl
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  Refl
"#;

const OPEN_PROVED: &str = r#"
theorem open_shift_merge_all_proved
      (p : Type) (k : Nat) (traces : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p traces))
        (trace_merge_all p (map (List (Event p)) (List (Event p)) (trace_shift p k) traces)) =
  Proved
"#;

const CLOSED_FIRST_ONLY_REFL: &str = r#"
theorem first_only_shift_twin
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge_all Bool batch))
        (trace_merge_all
          Bool
          (Cons (List (Event Bool)) (trace_shift Bool two first)
            (Cons (List (Event Bool)) second (Nil (List (Event Bool)))))) =
  Refl
"#;

const OPEN_FIRST_ONLY_LAW: &str = r#"
theorem first_only_shift_twin_by_law
      (p : Type) (k : Nat) (t : List (Event p)) (rest : List (List (Event p)))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge_all p (Cons (List (Event p)) t rest)))
        (trace_merge_all p (Cons (List (Event p)) (trace_shift p k t) rest)) =
  trace_shift_merge_all p k (Cons (List (Event p)) t rest)
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn checked_body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> (GlobalId, &'a Term) {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a checked transparent body");
    };
    (id, body)
}

fn mentions(term: &Term, dependency: GlobalId) -> usize {
    let mut pending = vec![term];
    let mut count = 0;
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            count += 1;
        }
        pending.extend(term.children());
    }
    count
}

/// SOURCE: spec 69 §32; Architect AC-0 (trust and proof route).
/// PROMISE CLASS: durable invariant.
/// MEASURED: the preloaded providers' trusted identity set is equal before
/// and after the EventTrace load; the batch law is owned, Transparent,
/// importable, and its body cites `trace_shift_merge`, `trans`, `cong` and
/// public `map`.
/// CLAIMED: EventTrace exposes the batch law without trust growth, by the
/// ruled route through the two-trace law.
/// THE GAP: provider trust is inherited, and citation is not the whole
/// proof (the kernel check is).
#[test]
fn shift_merge_all_is_owned_checked_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Core.Logic.OrdResult",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Data.Collections.Derived",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    let owned = load(&mut env, TRACE);
    let after = trusted(&env);
    assert_eq!(before, after, "EventTrace adds no trusted identity");
    eprintln!(
        "EventTrace trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );

    let (law, body) = checked_body(&env, &owned, &format!("{TRACE}.{LAW}"));
    assert!(!after.contains(&law), "the law is not a trusted identity");
    let (pair_law, _) = checked_body(&env, &owned, &format!("{TRACE}.trace_shift_merge"));
    assert_ne!(law, pair_law, "the batch law is its own declaration");
    for dependency in [
        format!("{TRACE}.trace_shift_merge"),
        "Core.Logic.Transport.trans".to_owned(),
        "Core.Logic.Transport.cong".to_owned(),
        "Data.Collections.Derived.map".to_owned(),
    ] {
        let id = env.globals[dependency.as_str()];
        assert!(
            mentions(body, id) > 0,
            "the batch law must cite {dependency}"
        );
    }
    env.elaborate_file(&format!("import {TRACE} ({LAW})"))
        .expect("the checked batch law is public");
}

fn accepted_prefix() -> (ElabEnv, GlobalId, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    let owned = load(&mut env, TRACE);
    let (law, _) = checked_body(&env, &owned, &format!("{TRACE}.{LAW}"));
    let before = trusted(&env);
    let clients = env
        .elaborate_file(PREFIX)
        .expect("complete accepted prefix");
    assert_eq!(before, trusted(&env), "the clients add no trusted identity");
    (env, law, clients)
}

/// SOURCE: spec 69 §32; Architect AC-0 seed contract.
/// PROMISE CLASS: durable invariant.
/// MEASURED: an import client applies the owned law to its three open
/// binders in order; the closed two-trace rows (shifted batch merge and
/// merge of the shifted batch both `[2, 3]`, first-only shift `[1, 2]`),
/// the `k = 0` agreement and both empty-batch rows check.
/// CLAIMED: the law needs no premise, and the closed values separate the
/// law from the first-only claim.
/// THE GAP: the closed vectors ground the counterexample, not the generic
/// law.
#[test]
fn open_client_cites_the_law_and_closed_controls_check() {
    let (env, law, clients) = accepted_prefix();
    let (_, mut proof) = checked_body(&env, &clients, "open_shift_merge_all");
    let binders = ["p", "k", "traces"];
    for binder in binders {
        let Term::Lam(_, inner) = proof else {
            panic!("the client must abstract {binder}");
        };
        proof = inner;
    }
    for (index, binder) in binders.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = proof else {
            panic!("the client must apply the law to {binder}");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "the law must receive the open binder {binder} in order"
        );
        proof = fun;
    }
    assert!(matches!(proof, Term::Const { id, .. } if *id == law));

    for control in [
        "shifted_batch_merge_closed",
        "merge_of_shifted_batch_closed",
        "first_only_shift_closed",
        "zero_shift_first_only_agrees",
        "empty_batch_by_law",
        "empty_batch_by_proved",
    ] {
        checked_body(&env, &clients, control);
    }
}

#[derive(Clone, Copy, Debug)]
enum Refusal {
    TypeMismatch,
    KernelRejected,
}

fn assert_refusal(label: &str, suffix: &str, class: Refusal) {
    let (mut env, _, _) = accepted_prefix();
    let result = env.elaborate_file(suffix);
    assert!(
        matches!(
            (class, &result),
            (Refusal::TypeMismatch, Err(ElabError::TypeMismatch { .. }))
                | (
                    Refusal::KernelRejected,
                    Err(ElabError::KernelRejected { .. })
                )
        ),
        "{label} must refuse as {class:?}: {result:?}"
    );
    eprintln!("{label}: {class:?}");
}

/// SOURCE: Architect AC-0 seed contract (open row is not computation).
/// PROMISE CLASS: durable invariant.
/// MEASURED: on a fresh accepted prefix the true open goal refuses `Refl`
/// and `Proved`.
/// CLAIMED: the open client needs the law, not computation.
/// THE GAP: these are proof-form refusals, not counterexamples to the law.
#[test]
fn open_goal_refuses_computation_only() {
    assert_refusal("open Refl", OPEN_REFL, Refusal::TypeMismatch);
    assert_refusal("open Proved", OPEN_PROVED, Refusal::KernelRejected);
}

/// SOURCE: frame AC-2; Architect AC-0 refused twin.
/// PROMISE CLASS: durable invariant.
/// MEASURED: on fresh accepted prefixes, shifting only the first trace at
/// `[[0], [1]]` with `k = 2` refuses its closed `Refl`, the same terminal
/// that accepts both `[2, 3]` and `[1, 2]` rows; the open first-only claim
/// refuses the batch law.
/// CLAIMED: shifting only the first trace is not the batch law.
/// THE GAP: the closed value split, not a missing proof, refutes it.
#[test]
fn first_only_shift_twins_refuse() {
    assert_refusal(
        "closed first-only Refl",
        CLOSED_FIRST_ONLY_REFL,
        Refusal::TypeMismatch,
    );
    assert_refusal(
        "open first-only by law",
        OPEN_FIRST_ONLY_LAW,
        Refusal::KernelRejected,
    );
}
