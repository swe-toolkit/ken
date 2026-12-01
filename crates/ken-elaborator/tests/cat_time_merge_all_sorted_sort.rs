//! Checked clients for `spec/50-stdlib/69-time-and-events.md` §27.
//! The fixtures are the Architect AC-0 shared prefix and claims.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError, Span};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "Data.Time.EventTrace.trace_merge_all_sorted_sort";

const PREFIX: &str = r#"
import Data.Collections.Derived (sort, map, list_concat)

import Data.Time.EventTrace
  (Event, MkEvent, event_before, trace_merge_all, trace_merge_all_sorted_sort)

data Source : Type where {
  SourceA : Source;
  SourceB : Source;
  SourceX : Source
}

const late : Event Source = MkEvent Source (Suc (Suc Zero)) SourceA

const early : Event Source = MkEvent Source (Suc Zero) SourceB

const early_then_late : List (Event Source) =
  Cons (Event Source) early (Cons (Event Source) late (Nil (Event Source)))

const late_then_early : List (Event Source) =
  Cons (Event Source) late (Cons (Event Source) early (Nil (Event Source)))

const one_batch : List (List (Event Source)) =
  Cons (List (Event Source)) late_then_early (Nil (List (Event Source)))

theorem merge_unsorted_batch_keeps_order
    : Equal (List (Event Source)) (trace_merge_all Source one_batch) late_then_early =
  Refl

theorem sort_concat_puts_early_first
    : Equal
        (List (Event Source))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) one_batch))
        early_then_late =
  Refl

const tie_a : Event Source = MkEvent Source (Suc Zero) SourceA

const tie_b : Event Source = MkEvent Source (Suc Zero) SourceB

const third : Event Source = MkEvent Source (Suc (Suc (Suc Zero))) SourceX

const first_batch : List (Event Source) =
  Cons (Event Source) third (Cons (Event Source) tie_a (Nil (Event Source)))

const second_batch : List (Event Source) = Cons (Event Source) tie_b (Nil (Event Source))

const two_batches : List (List (Event Source)) =
  Cons
    (List (Event Source))
    first_batch
    (Cons (List (Event Source)) second_batch (Nil (List (Event Source))))

const a_b_third : List (Event Source) =
  Cons
    (Event Source)
    tie_a
    (Cons (Event Source) tie_b (Cons (Event Source) third (Nil (Event Source))))

theorem merge_sorted_tie_keeps_first_batch_first
    : Equal
        (List (Event Source))
        (trace_merge_all
          Source
          (map
            (List (Event Source))
            (List (Event Source))
            (sort (Event Source) (event_before Source))
            two_batches))
        a_b_third =
  Refl

theorem sort_concat_tie_keeps_first_batch_first
    : Equal
        (List (Event Source))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) two_batches))
        a_b_third =
  Refl
"#;

const ACCEPTED: &str = r#"
theorem open_sorted_batches
      (traces : List (List (Event Source)))
    : Equal
        (List (Event Source))
        (trace_merge_all
          Source
          (map
            (List (Event Source))
            (List (Event Source))
            (sort (Event Source) (event_before Source))
            traces))
        (sort (Event Source) (event_before Source) (list_concat (Event Source) traces)) =
  trace_merge_all_sorted_sort Source traces
"#;

const REFUSED: &str = r#"
theorem twin_unsorted_batch
    : Equal
        (List (Event Source))
        (trace_merge_all Source one_batch)
        (sort (Event Source) (event_before Source) (list_concat (Event Source) one_batch)) =
  trace_merge_all_sorted_sort Source one_batch
"#;

const CONTROLS: [&str; 4] = [
    "merge_unsorted_batch_keeps_order",
    "sort_concat_puts_early_first",
    "merge_sorted_tie_keeps_first_batch_first",
    "sort_concat_tie_keeps_first_batch_first",
];

fn loaded_trace() -> (ElabEnv, GlobalId) {
    let roots = &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Logic.Or",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(roots, provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(roots, TRACE)
        .expect("EventTrace roots-loads");
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!(
        "EventTrace trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "EventTrace adds no trusted GlobalIds");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "EventTrace owns {LAW}");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    (env, law)
}

fn cites(term: &Term, law: GlobalId) -> bool {
    matches!(term, Term::Const { id, .. } if *id == law)
        || term.children().into_iter().any(|child| cites(child, law))
}

fn checked_body<'a>(env: &'a ElabEnv, declared: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(declared.contains(&id), "the client declares {name}");
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a checked body");
    };
    body
}

fn fresh_prefix() -> (ElabEnv, GlobalId) {
    let (mut env, law) = loaded_trace();
    let declared = env
        .elaborate_file(PREFIX)
        .expect("selective imports and all four closed controls check");
    for name in CONTROLS {
        assert!(
            !cites(checked_body(&env, &declared, name), law),
            "the closed control {name} checks independently of the new law"
        );
    }
    (env, law)
}

fn theorem_spans(source: &str, expected_name: &str) -> (Span, Span) {
    let decls = parse_decls(source).expect("isolated claim parses");
    let [SourceDecl::TheoremDecl {
        name, body, span, ..
    }] = decls.as_slice()
    else {
        panic!("expected one isolated theorem: {expected_name}");
    };
    assert_eq!(name, expected_name);
    (span.clone(), body.span().clone())
}

fn contains(outer: &Span, inner: &Span) -> bool {
    outer.start <= inner.start && inner.start < inner.end && inner.end <= outer.end
}

fn assert_kernel_refusal(env: &mut ElabEnv, source: &str, name: &str, label: &str) {
    let (claim, _) = theorem_spans(source, name);
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if contains(&claim, &span) => {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label} must kernel-refuse in its own declaration: {other:?}"),
    }
}

fn with_proof(source: &str, name: &str, proof: &str) -> String {
    let (_, body) = theorem_spans(source, name);
    let mut variant = source.to_owned();
    variant.replace_range(body.start..body.end, proof);
    variant
}

fn assert_refl_refusal(source: &str, name: &str) {
    let refl = with_proof(source, name, "Refl");
    let (_, closing_refl) = theorem_spans(&refl, name);
    match fresh_prefix().0.elaborate_file(&refl) {
        Err(ElabError::TypeMismatch { span, .. }) if contains(&closing_refl, &span) => {
            eprintln!("{name} by Refl: TypeMismatch at {span:?}");
        }
        other => panic!("{name} must refuse with a type mismatch at Refl: {other:?}"),
    }
}

/// Durable invariant (§27): loading EventTrace preserves the nonempty exact
/// provider trust set, and an open client uses its owned Transparent law.
/// This does not vouch for the trust inherited from the providers.
#[test]
fn open_sorted_batches_uses_owned_law_without_added_trust() {
    let (mut env, law) = fresh_prefix();
    let declared = env
        .elaborate_file(ACCEPTED)
        .expect("open sorted batches check");
    assert!(
        cites(checked_body(&env, &declared, "open_sorted_batches"), law),
        "open_sorted_batches cites the exact owned law"
    );
}

/// Durable invariant (§27): neither compute-only proof closes the unchanged
/// open claim. This does not rule out other proofs of that claim.
#[test]
fn open_sorted_batches_refuses_refl_and_proved() {
    let name = "open_sorted_batches";
    assert_refl_refusal(ACCEPTED, name);
    assert_kernel_refusal(
        &mut fresh_prefix().0,
        &with_proof(ACCEPTED, name, "Proved"),
        name,
        "open sorted batches by Proved",
    );
}

/// Durable invariant (§27): without the per-batch sort the closed sides have
/// opposite order. Exercise the law application and both compute-only terms
/// on separate prefixes. The two-batch controls also pin the earlier-batch
/// tie order for this fixture, not a general stability proof.
#[test]
fn closed_unsorted_batch_refuses_after_independent_order_controls() {
    let name = "twin_unsorted_batch";
    assert_kernel_refusal(
        &mut fresh_prefix().0,
        REFUSED,
        name,
        "closed unsorted batch twin",
    );
    assert_refl_refusal(REFUSED, name);
    assert_kernel_refusal(
        &mut fresh_prefix().0,
        &with_proof(REFUSED, name, "Proved"),
        name,
        "closed unsorted batch twin by Proved",
    );
}

/// Existing proof helpers remain unimportable; the new law adds no helper.
#[test]
fn sorted_merge_proof_helpers_stay_private() {
    for helper in [
        "trace_merge_single_insert_cons",
        "trace_sort_append_sorted_suffix",
    ] {
        let (mut env, _) = fresh_prefix();
        let result = env.elaborate_file(&format!("import {TRACE} ({helper})"));
        assert!(
            result.is_err(),
            "{helper} must refuse selective import: {result:?}"
        );
    }
}
