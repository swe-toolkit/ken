//! Normalization preserves absence (Symbolic Algebra §27).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::literate::{extract_ken_md, KenMdFenceRole};
use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError, Span};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "Algorithm.SymbolicAlgebra.NatPolynomial.normalize_fresh";
const OPEN: &str = "open_normalize_fresh";
const SEED: &str =
    include_str!("../../../conformance/stdlib/symbolic-algebra/seed-normalize-fresh.md");

fn seed_sources() -> [&'static str; 3] {
    extract_ken_md(SEED)
        .expect("seed fences extract")
        .fences
        .into_iter()
        .map(|fence| {
            assert_eq!(fence.role, KenMdFenceRole::Source);
            &SEED[fence.body_range]
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("seed supplies shared, accepted and refused source blocks")
}

fn loaded_package() -> (ElabEnv, GlobalId) {
    let roots = &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
    ] {
        env.elaborate_module_from_roots(roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(roots, PACKAGE)
        .expect("NatPolynomial roots-loads");
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!(
        "NatPolynomial trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "NatPolynomial adds no trusted GlobalIds");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "NatPolynomial owns normalize_fresh");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    (env, law)
}

fn cites(term: &Term, id: GlobalId) -> bool {
    matches!(term, Term::Const { id: actual, .. } if *actual == id)
        || term.children().into_iter().any(|child| cites(child, id))
}

fn checked_body<'a>(env: &'a ElabEnv, declared: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(declared.contains(&id), "the seed declares {name}");
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        _ => panic!("{name} must have a checked body"),
    }
}

fn fresh_prefix(prefix: &str) -> (ElabEnv, GlobalId) {
    let (mut env, law) = loaded_package();
    let declared = env
        .elaborate_file(prefix)
        .expect("selective imports and all three closed controls check");
    for control in [
        "zero_factor_mentions_zero",
        "zero_factor_normalizes_to_constant",
        "normalized_zero_factor_is_fresh",
    ] {
        assert!(
            !cites(checked_body(&env, &declared, control), law),
            "{control} checks independently of normalize_fresh"
        );
    }
    (env, law)
}

fn theorem_spans(source: &str, expected: &str) -> (Span, Span) {
    let parsed = parse_decls(source).expect("seed claim parses");
    let candidates: Vec<_> = parsed
        .iter()
        .filter_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, body, span, ..
            } if name == expected => Some((span.clone(), body.span().clone())),
            _ => None,
        })
        .collect();
    let [spans] = candidates
        .try_into()
        .unwrap_or_else(|_| panic!("expected one {expected}"));
    spans
}

fn inside(inner: &Span, outer: &Span) -> bool {
    outer.start <= inner.start && inner.start < inner.end && inner.end <= outer.end
}

fn assert_local_kernel_mismatch(env: &mut ElabEnv, source: &str, claim: &Span, label: &str) {
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if inside(&span, claim) => {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label} must kernel-refuse in its own declaration: {other:?}"),
    }
}

/// SOURCE: §27, AC-0 and the open seed row. PROMISE CLASS: durable invariant.
/// MEASURED: provider trust identities do not change, and the checked open
/// client cites the owned, Transparent law. CLAIMED: the open law is usable
/// without adding trust. THE GAP: this does not audit inherited provider trust.
#[test]
fn open_normalize_fresh_cites_owned_law_without_added_trust() {
    let [prefix, accepted, _] = seed_sources();
    let (mut env, law) = fresh_prefix(prefix);
    let declared = env
        .elaborate_file(accepted)
        .expect("both accepted seed rows check");
    assert!(cites(checked_body(&env, &declared, OPEN), law));
    assert!(
        !cites(checked_body(&env, &declared, "converse_refuted"), law),
        "the checked refutation is independent of the forward law"
    );
}

/// SOURCE: AC-0 open-goal controls. PROMISE CLASS: durable invariant.
/// MEASURED: changing just the open proof to Refl, Proved or the absence
/// premise refuses locally on a fresh checked prefix. CLAIMED: neither
/// computation nor the bare premise suffices. THE GAP: these diagnostics
/// do not rule out other derivations.
#[test]
fn open_goal_refuses_refl_proved_and_bare_premise() {
    let [prefix, accepted, _] = seed_sources();
    let (claim, proof) = theorem_spans(accepted, OPEN);
    for replacement in ["Refl", "Proved", "absent"] {
        let mut source = accepted[claim.start..claim.end].to_owned();
        source.replace_range(
            proof.start - claim.start..proof.end - claim.start,
            replacement,
        );
        let (claim, proof) = theorem_spans(&source, OPEN);
        let (mut env, _) = fresh_prefix(prefix);
        if replacement == "Refl" {
            match env.elaborate_file(&source) {
                Err(ElabError::TypeMismatch { span, reason })
                    if inside(&span, &proof) && reason.contains("not convertible") =>
                {
                    eprintln!("{OPEN} by Refl: {reason} at {span:?}");
                }
                other => panic!("{OPEN} must refuse at its nonconvertible Refl: {other:?}"),
            }
        } else {
            assert_local_kernel_mismatch(
                &mut env,
                &source,
                &claim,
                &format!("{OPEN} by {replacement}"),
            );
        }
    }
}

/// SOURCE: §27 closed converse twin. PROMISE CLASS: normative compatibility vector.
/// MEASURED: the three closed controls check before the swapped arrow fails.
/// CLAIMED: the false converse is refused at the same zero-factor input.
/// THE GAP: mismatched arrows alone do not show falsity; the controls and the
/// accepted checked refutation distinguish the two directions at this input.
#[test]
fn closed_converse_refuses_after_zero_factor_controls() {
    let [prefix, _, refused] = seed_sources();
    let (mut env, _) = fresh_prefix(prefix);
    let (claim, _) = theorem_spans(refused, "twin_converse");
    assert_local_kernel_mismatch(&mut env, refused, &claim, "twin_converse");
}

/// SOURCE: AC-0's six private helpers. PROMISE CLASS: durable invariant.
/// MEASURED: every named helper refuses selective import from NatPolynomial.
/// CLAIMED: the new proof steps are not part of its public API. THE GAP: this
/// checks the six ruled names, not an exhaustive export inventory.
#[test]
fn normalization_freshness_helpers_are_private() {
    let (mut env, _) = loaded_package();
    for helper in [
        "monomials_fresh",
        "reify_append_fresh",
        "monomials_product_fresh",
        "scale_monomials_fresh",
        "monomial_expr_append_fresh",
        "monomial_expr_coefficient_fresh",
    ] {
        let source = format!("import {PACKAGE} ({helper})");
        let parsed = parse_decls(&source).expect("helper import parses");
        let [SourceDecl::ImportDecl { span: import, .. }] = parsed.as_slice() else {
            panic!("expected one selective import for {helper}");
        };
        let qualified = format!("{PACKAGE}.{helper}");
        match env.elaborate_file(&source) {
            Err(ElabError::UnboundName { name, span })
                if name == qualified && inside(&span, import) =>
            {
                eprintln!("{qualified}: UnboundName at {span:?}");
            }
            other => panic!("{qualified} must refuse selective import: {other:?}"),
        }
    }
}
