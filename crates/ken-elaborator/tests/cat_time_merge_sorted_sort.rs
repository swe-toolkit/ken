//! Checked seed clients for `spec/50-stdlib/69-time-and-events.md` §26.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::literate::{extract_ken_md, KenMdFenceRole};
use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError, Span};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const LAW: &str = "Data.Time.EventTrace.trace_merge_sorted_sort";
const SEED: &str =
    include_str!("../../../conformance/stdlib/time-and-events/seed-trace-merge-sorted-sort.md");

fn seed_sources() -> [&'static str; 3] {
    let extracted = extract_ken_md(SEED).expect("seed fences extract");
    extracted
        .fences
        .into_iter()
        .map(|fence| {
            assert_eq!(fence.role, KenMdFenceRole::Source);
            &SEED[fence.body_range]
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("seed has shared, accepted and refused Ken blocks")
}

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
    assert!(declared.contains(&id), "the seed row declares {name}");
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a checked body");
    };
    body
}

fn fresh_prefix(prefix: &str) -> (ElabEnv, GlobalId) {
    let (mut env, law) = loaded_trace();
    let declared = env
        .elaborate_file(prefix)
        .expect("selective imports and the two closed tie-order controls check");
    for name in ["merge_keeps_a_first", "swapped_sort_puts_b_first"] {
        assert!(
            !cites(checked_body(&env, &declared, name), law),
            "the closed control {name} checks independently of the new law"
        );
    }
    (env, law)
}

fn theorem_spans(source: &str, expected_name: &str) -> (Span, Span) {
    let decls = parse_decls(source).expect("appended seed claim parses");
    let [SourceDecl::TheoremDecl {
        name, body, span, ..
    }] = decls.as_slice()
    else {
        panic!("expected one appended theorem: {expected_name}");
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

/// SOURCE: §26 open seed row. PROMISE CLASS: durable invariant.
/// MEASURED: exact nonempty provider trust sets agree before and after
/// EventTrace; the open client's checked body cites its owned Transparent law.
/// CLAIMED: the open equation is available to clients without added trust.
/// THE GAP: provider trust remains and this run is not the official runner.
#[test]
fn open_sorted_merge_uses_owned_law_without_added_trust() {
    let [prefix, accepted, _] = seed_sources();
    let (mut env, law) = fresh_prefix(prefix);
    let declared = env
        .elaborate_file(accepted)
        .expect("open sorted merge checks");
    let body = checked_body(&env, &declared, "open_sorted_merge");
    assert!(
        cites(body, law),
        "open_sorted_merge cites the exact owned law"
    );
}

/// SOURCE: §26 open row, with both compute-only proof terms from AC-0.
/// PROMISE CLASS: durable invariant.
/// MEASURED: on separate accepted prefixes, changing only the open proof to
/// Refl or Proved produces the corresponding local diagnostic.
/// CLAIMED: the open equation does not close by conversion alone.
/// THE GAP: neither refusal decides what other proof terms may check.
#[test]
fn open_sorted_merge_refuses_refl_and_proved() {
    let [prefix, accepted, _] = seed_sources();
    let name = "open_sorted_merge";
    let (_, body) = theorem_spans(accepted, name);
    let with_proof = |proof: &str| {
        let mut source = accepted.to_owned();
        source.replace_range(body.start..body.end, proof);
        source
    };

    let refl = with_proof("Refl");
    let (_, closing_refl) = theorem_spans(&refl, name);
    match fresh_prefix(prefix).0.elaborate_file(&refl) {
        Err(ElabError::TypeMismatch { span, reason })
            if contains(&closing_refl, &span) && reason.contains("not convertible") =>
        {
            eprintln!("{name} by Refl: {reason} at {span:?}");
        }
        other => panic!("{name} must refuse at its nonconvertible Refl: {other:?}"),
    }

    assert_kernel_refusal(
        &mut fresh_prefix(prefix).0,
        &with_proof("Proved"),
        name,
        "open_sorted_merge by Proved",
    );
}

/// SOURCE: §26 closed same-time, different-payload seed twin.
/// PROMISE CLASS: durable invariant.
/// MEASURED: merge gives A then B and sorting the swapped append gives B then A
/// before the swapped equation kernel-refuses in its own declaration.
/// CLAIMED: the twin distinguishes stable tie order, not membership.
/// THE GAP: this fixture is not a general stability proof, and the span
/// locates the rejected declaration, not an individual failing subterm.
#[test]
fn closed_swapped_append_refuses_after_tie_controls_check() {
    let [prefix, _, refused] = seed_sources();
    let (mut env, _) = fresh_prefix(prefix);
    assert_kernel_refusal(&mut env, refused, "twin_swapped", "twin_swapped");
}
