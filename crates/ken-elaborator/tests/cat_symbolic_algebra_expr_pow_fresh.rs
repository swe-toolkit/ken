//! Expression powers preserve absence (Symbolic Algebra §28).

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::literate::{extract_ken_md, KenMdFenceRole};
use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError, Span};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "Algorithm.SymbolicAlgebra.NatPolynomial.expr_pow_fresh";
const OPEN: &str = "open_expr_pow_fresh";
const SEED: &str =
    include_str!("../../../conformance/stdlib/symbolic-algebra/seed-expr-pow-fresh.md");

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
    assert!(owned.contains(&law), "NatPolynomial owns {LAW}");
    assert!(
        matches!(env.env.lookup(law), Some(Decl::Transparent { .. })),
        "{LAW} has a checked Transparent body"
    );
    (env, law)
}

fn cites(term: &Term, id: GlobalId) -> bool {
    matches!(term, Term::Const { id: actual, .. } if *actual == id)
        || term.children().into_iter().any(|child| cites(child, id))
}

fn checked_body<'a>(env: &'a ElabEnv, declared: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(
        declared.contains(&id),
        "the seed elaboration declared {name}"
    );
    match env.env.lookup(id) {
        Some(Decl::Transparent { body, .. }) => body,
        _ => panic!("{name} must have a checked body"),
    }
}

fn fresh_prefix(prefix: &str) -> (ElabEnv, GlobalId) {
    let (mut env, law) = loaded_package();
    let declared = env
        .elaborate_file(prefix)
        .expect("selective imports and all four closed controls check");
    for control in [
        "x0_mentions_zero",
        "zeroth_power_is_unit",
        "zeroth_power_is_fresh",
        "square_keeps_zero",
    ] {
        assert!(
            !cites(checked_body(&env, &declared, control), law),
            "{control} checks independently of {LAW}"
        );
    }
    (env, law)
}

fn theorem_spans(source: &str, expected: &str) -> (Span, Span) {
    let parsed = parse_decls(source).expect("seed source parses");
    let mut theorems = parsed.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, body, span, ..
        } if name == expected => Some((span.clone(), body.span().clone())),
        _ => None,
    });
    let spans = theorems
        .next()
        .unwrap_or_else(|| panic!("missing seed theorem {expected}"));
    assert!(
        theorems.next().is_none(),
        "duplicate seed theorem {expected}"
    );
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

/// Durable invariant (§28): the roots-loaded package adds no trust, and the
/// open selective client cites the exact owned Transparent law. This does not
/// audit provider trust. The closed refutation checks without the new law.
#[test]
fn open_expr_pow_fresh_cites_owned_law_without_added_trust() {
    let [prefix, accepted, _] = seed_sources();
    let (mut env, law) = fresh_prefix(prefix);
    let declared = env
        .elaborate_file(accepted)
        .expect("both accepted seed rows check");
    assert!(
        cites(checked_body(&env, &declared, OPEN), law),
        "{OPEN} cites the exact owned {LAW}"
    );
    assert!(
        !cites(checked_body(&env, &declared, "converse_refuted"), law),
        "the checked refutation is independent of the forward law"
    );
}

/// Durable invariant (AC-0): neither compute-only proof nor the bare premise
/// closes the open row. Other proofs of the open claim are not ruled out.
#[test]
fn open_power_goal_refuses_refl_proved_and_bare_premise() {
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
                Err(ElabError::TypeMismatch { span, .. }) if inside(&span, &proof) => {
                    eprintln!("{OPEN} by Refl: TypeMismatch at {span:?}");
                }
                other => panic!("{OPEN} must refuse with TypeMismatch at Refl: {other:?}"),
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

/// Compatibility vector (§28): the converse at the zeroth power of `EVar
/// Zero` refuses after the controls check. Refusal of the swapped arrow alone
/// does not prove falsity; the independently checked refutation does.
#[test]
fn closed_converse_refuses_after_power_controls() {
    let [prefix, _, refused] = seed_sources();
    let (mut env, _) = fresh_prefix(prefix);
    let (claim, _) = theorem_spans(refused, "twin_converse");
    assert_local_kernel_mismatch(&mut env, refused, &claim, "twin_converse");
}

/// Durable invariant (AC-0): the existing Boolean lemma is not importable
/// from NatPolynomial. This is not an exhaustive export inventory.
#[test]
fn bool_or_false_both_stays_private() {
    let (mut env, _) = loaded_package();
    let helper = "bool_or_false_both";
    let source = format!("import {PACKAGE} ({helper})");
    let qualified = format!("{PACKAGE}.{helper}");
    match env.elaborate_file(&source) {
        Err(ElabError::UnboundName { name, .. }) if name == qualified => {}
        other => panic!("{qualified} must refuse selective import with UnboundName: {other:?}"),
    }
}
