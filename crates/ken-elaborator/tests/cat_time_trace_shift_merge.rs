//! Spec 69 §31: shifting both traces preserves their merge.
//! The Ken clients are the fences from CV seed revision
//! f5df1a299af3176211298e24148d718782c074e3; no seed file is needed at runtime.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "trace_shift_merge";

const PREFIX: &str = r#"
import Data.Time.EventTrace (Event, MkEvent, trace_merge, trace_shift, trace_shift_merge)

const zero : Nat = Zero
const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two

theorem open_shift_merge
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  trace_shift_merge p k xs ys

const x0 : Event Bool = MkEvent Bool zero True
const y1 : Event Bool = MkEvent Bool one False
const closed_xs : List (Event Bool) = Cons (Event Bool) x0 (Nil (Event Bool))
const closed_ys : List (Event Bool) = Cons (Event Bool) y1 (Nil (Event Bool))

const shifted_merge_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool two True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))

const one_sided_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False)
    (Cons (Event Bool) (MkEvent Bool two True) (Nil (Event Bool)))

theorem shifted_merge_closed
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        shifted_merge_expected =
  Refl

theorem one_sided_shift_closed
    : Equal
        (List (Event Bool))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys)
        one_sided_expected =
  Refl

theorem zero_shift_same
    : Equal
        (List (Event Bool))
        (trace_shift Bool Zero (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool Zero closed_xs) closed_ys) =
  Refl

const tie_left : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one True) (Nil (Event Bool))
const tie_right : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool one False) (Nil (Event Bool))
const tie_shifted_expected : List (Event Bool) =
  Cons (Event Bool) (MkEvent Bool three True)
    (Cons (Event Bool) (MkEvent Bool three False) (Nil (Event Bool)))

theorem shift_merge_tie_keeps_left_first
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool tie_left tie_right))
        tie_shifted_expected =
  Refl
"#;

const OPEN_REFL: &str = r#"
theorem open_shift_merge_refl
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  Refl
"#;

const OPEN_PROVED: &str = r#"
theorem open_shift_merge_proved
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) (trace_shift p k ys)) =
  Proved
"#;

const OPEN_ONE_SIDED_LAW: &str = r#"
theorem open_one_sided_shift_twin_by_law
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  trace_shift_merge p k xs ys
"#;

const OPEN_ONE_SIDED_REFL: &str = r#"
theorem open_one_sided_shift_twin_refl
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  Refl
"#;

const OPEN_ONE_SIDED_PROVED: &str = r#"
theorem open_one_sided_shift_twin_proved
      (p : Type) (k : Nat) (xs : List (Event p)) (ys : List (Event p))
    : Equal
        (List (Event p))
        (trace_shift p k (trace_merge p xs ys))
        (trace_merge p (trace_shift p k xs) ys) =
  Proved
"#;

const CLOSED_ONE_SIDED_REFL: &str = r#"
theorem closed_one_sided_shift_twin_refl
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys) =
  Refl
"#;

const CLOSED_ONE_SIDED_PROVED: &str = r#"
theorem closed_one_sided_shift_twin_proved
    : Equal
        (List (Event Bool))
        (trace_shift Bool two (trace_merge Bool closed_xs closed_ys))
        (trace_merge Bool (trace_shift Bool two closed_xs) closed_ys) =
  Proved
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

/// Durable invariant. MEASURED: the provider-first and post-load trust sets
/// agree, the law and helpers have owned transparent bodies, and only the
/// law is importable among those declarations. CLAIMED: EventTrace exposes
/// the checked law without trust growth. THE GAP: provider trust is inherited.
#[test]
fn shift_merge_is_owned_checked_and_adds_no_trust() {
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

    checked_body(&env, &owned, &format!("{TRACE}.{LAW}"));
    env.elaborate_file(&format!("import {TRACE} ({LAW})"))
        .expect("the checked law is public");
    for helper in [
        "shift_merge_into",
        "event_before_shift",
        "merge_step",
        "shift_merge_step",
    ] {
        checked_body(&env, &owned, &format!("{TRACE}.{helper}"));
        assert!(
            matches!(
                env.elaborate_file(&format!("import {TRACE} ({helper})")),
                Err(ElabError::UnboundName { .. })
            ),
            "{helper} must not be importable"
        );
    }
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

/// Durable invariant. MEASURED: an import client applies the owned law
/// directly to four open binders, and the four computation controls check.
/// CLAIMED: the law needs no premise and preserves the observed order.
/// THE GAP: the closed vectors ground the counterexample, not the generic law.
#[test]
fn open_shift_merge_cites_the_law_and_closed_controls_compute() {
    let (env, law, clients) = accepted_prefix();
    let (_, mut proof) = checked_body(&env, &clients, "open_shift_merge");
    let binders = ["p", "k", "xs", "ys"];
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
        "shifted_merge_closed",
        "one_sided_shift_closed",
        "zero_shift_same",
        "shift_merge_tie_keeps_left_first",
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

/// Durable invariant. MEASURED: after the same accepted prefix, the true
/// open goal refuses both terminal proofs. CLAIMED: the open client needs
/// evidence beyond computation. THE GAP: these are proof-form refusals, not
/// counterexamples to the true law or limits on other valid proofs.
#[test]
fn open_shift_merge_refuses_computation_only() {
    assert_refusal("open Refl", OPEN_REFL, Refusal::TypeMismatch);
    assert_refusal("open Proved", OPEN_PROVED, Refusal::KernelRejected);
}

/// Durable invariant. MEASURED: the one-sided goal refuses the law and both
/// terminals on open inputs, and both terminals at the closed counterexample.
/// CLAIMED: shifting only the left trace is not a general substitute. THE GAP:
/// the closed value split, not the inability to find a proof, refutes it.
#[test]
fn one_sided_shift_refuses_open_and_closed_twins() {
    for (label, suffix, class) in [
        (
            "open one-sided law",
            OPEN_ONE_SIDED_LAW,
            Refusal::KernelRejected,
        ),
        (
            "open one-sided Refl",
            OPEN_ONE_SIDED_REFL,
            Refusal::TypeMismatch,
        ),
        (
            "open one-sided Proved",
            OPEN_ONE_SIDED_PROVED,
            Refusal::KernelRejected,
        ),
        (
            "closed one-sided Refl",
            CLOSED_ONE_SIDED_REFL,
            Refusal::TypeMismatch,
        ),
        (
            "closed one-sided Proved",
            CLOSED_ONE_SIDED_PROVED,
            Refusal::KernelRejected,
        ),
    ] {
        assert_refusal(label, suffix, class);
    }
}
