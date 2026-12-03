//! Spec 69 §29: adjacent windows partition the count even on an unordered trace.
//! These package fixtures use the AC-0 program, independently of the CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "Data.Time.EventTrace.trace_window_split_length";
const OPEN: &str = "split_length_open";
const INSTANCE: &str = "split_length_unordered_instance";

const ACCEPTED: &str = r#"
import Core.Classes.LawfulClasses (leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Data.Collections.Derived (length, list_append)
import Data.Time.EventTrace
  (Event, MkEvent, trace_window, trace_window_split_length)

theorem split_length_open
      (p : Type) (lo : Nat) (mid : Nat) (hi : Nat) (tr : List (Event p))
    : Equal Bool (leq_nat lo mid) True
      → Equal Bool (leq_nat mid hi) True
      → Equal
        Nat
        (length (Event p) (trace_window p lo hi tr))
        (add (length (Event p) (trace_window p lo mid tr)) (length (Event p) (trace_window p mid hi tr))) =
  trace_window_split_length p lo mid hi tr

const t0 : Nat = Zero
const t1 : Nat = Suc t0
const t2 : Nat = Suc t1
const t3 : Nat = Suc t2
const t4 : Nat = Suc t3
const t5 : Nat = Suc t4
const t6 : Nat = Suc t5

const e4 : Event Bool = MkEvent Bool t4 True
const e1 : Event Bool = MkEvent Bool t1 False
const unordered : List (Event Bool) = Cons (Event Bool) e4 (Cons (Event Bool) e1 (Nil (Event Bool)))
const ascending : List (Event Bool) = Cons (Event Bool) e1 (Cons (Event Bool) e4 (Nil (Event Bool)))
const only4 : List (Event Bool) = Cons (Event Bool) e4 (Nil (Event Bool))

theorem split_length_unordered_instance :
  Equal
    Nat
    (length (Event Bool) (trace_window Bool t0 t6 unordered))
    (add
      (length (Event Bool) (trace_window Bool t0 t2 unordered))
      (length (Event Bool) (trace_window Bool t2 t6 unordered))) =
  trace_window_split_length Bool t0 t2 t6 unordered Proved Proved

theorem unordered_whole_count :
  Equal Nat (length (Event Bool) (trace_window Bool t0 t6 unordered)) t2 = Proved

theorem unordered_parts_count :
  Equal
    Nat
    (add
      (length (Event Bool) (trace_window Bool t0 t2 unordered))
      (length (Event Bool) (trace_window Bool t2 t6 unordered)))
    t2 = Proved

theorem unordered_window_value :
  Equal (List (Event Bool)) (trace_window Bool t0 t6 unordered) unordered = Refl

theorem unordered_append_value :
  Equal
    (List (Event Bool))
    (list_append (Event Bool) (trace_window Bool t0 t2 unordered) (trace_window Bool t2 t6 unordered))
    ascending = Refl
"#;

const TWIN_VALUES: &str = r#"
theorem twin_whole_zero :
  Equal Nat (length (Event Bool) (trace_window Bool t0 t3 only4)) t0 = Proved

theorem twin_parts_one :
  Equal
    Nat
    (add
      (length (Event Bool) (trace_window Bool t0 t5 only4))
      (length (Event Bool) (trace_window Bool t5 t3 only4)))
    t1 = Proved
"#;

const FALSE_COUNT: &str = r#"
theorem refuse_split_length_mid_above :
  Equal
    Nat
    (length (Event Bool) (trace_window Bool t0 t3 only4))
    (add
      (length (Event Bool) (trace_window Bool t0 t5 only4))
      (length (Event Bool) (trace_window Bool t5 t3 only4))) =
  Proved
"#;

const FALSE_LIST_SPLIT: &str = r#"
theorem refuse_unordered_list_split :
  Equal
    (List (Event Bool))
    (trace_window Bool t0 t6 unordered)
    (list_append (Event Bool) (trace_window Bool t0 t2 unordered) (trace_window Bool t2 t6 unordered)) =
  Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let catalog = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[catalog], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("fresh compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
    ] {
        load(&mut env, provider);
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn fresh_prefix() -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, TRACE);
    env.elaborate_file(ACCEPTED).expect("accepted AC-0 prefix");
    env
}

fn cites(env: &ElabEnv, id: GlobalId, dependency: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{id:?} must have a checked Transparent body");
    };
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Durable invariant. Observes exact trusted identities and checked law
/// citations; provider trust is inherited, and closed values alone don't
/// establish the generic count law.
#[test]
fn split_length_is_owned_checked_and_adds_no_trust() {
    let mut env = provider_env();
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust is nonempty");
    let owned = load(&mut env, TRACE);
    let after = trusted(&env);
    eprintln!(
        "EventTrace trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "§29 adds no trusted identity");
    assert!(owned.iter().all(|id| !after.contains(id)));

    let clients = env.elaborate_file(ACCEPTED).expect("accepted AC-0 program");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "EventTrace owns the law");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    for name in [OPEN, INSTANCE] {
        let id = env.globals[name];
        assert!(
            clients.contains(&id) && cites(&env, id, law),
            "{name} must cite the law"
        );
    }
    assert_eq!(trusted(&env), after, "the accepted program adds no trust");
}

fn expect_proved_mismatch(env: &mut ElabEnv, source: &str, label: &str) {
    let source = source.trim();
    let proof = source.rfind("Proved").expect("local Proved token");
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start <= proof
            && proof + "Proved".len() <= span.end
            && span.end <= source.len() =>
        {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label} must refuse within its own theorem: {other:?}"),
    }
}

/// Durable invariant. Observes the independent 0/1 values and two false
/// conclusions on isolated prefixes, rather than refusal of a law premise.
#[test]
fn unordered_counts_check_but_list_split_and_mid_above_count_refuse() {
    expect_proved_mismatch(
        &mut fresh_prefix(),
        FALSE_LIST_SPLIT,
        "unordered list split",
    );
    fresh_prefix()
        .elaborate_file(TWIN_VALUES)
        .expect("whole is zero and parts sum to one");
    expect_proved_mismatch(&mut fresh_prefix(), FALSE_COUNT, "mid-above count");
}

/// Transition sentinel for the §29 open witness. If proof automation grows,
/// revisit the witness rather than treating `Proved` refusal as a language law.
/// The comparison is against the very same open goal, not a closed proxy.
#[test]
fn open_split_length_goal_does_not_close_by_computation() {
    let decls = parse_decls(ACCEPTED).expect("AC-0 program parses");
    let header = decls
        .iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN => Some(ACCEPTED[span.start..body.span().start].replacen(
                OPEN,
                "open_computation_probe",
                1,
            )),
            _ => None,
        })
        .expect("open client exists");
    let refl = format!("{header}λlo_mid. λmid_hi. Refl");
    let token = refl.rfind("Refl").unwrap();
    match fresh_prefix().elaborate_file(&refl) {
        Err(ElabError::TypeMismatch { span, reason })
            if span.start == token
                && span.end == refl.len()
                && reason == "Refl: the two sides of the goal are not convertible" =>
        {
            eprintln!("open Refl: non-convertible at the local token {span:?}");
        }
        other => panic!("open Refl must refuse on non-convertibility: {other:?}"),
    }
    let proved = format!("{header}λlo_mid. λmid_hi. Proved");
    expect_proved_mismatch(&mut fresh_prefix(), &proved, "open Proved");
}
