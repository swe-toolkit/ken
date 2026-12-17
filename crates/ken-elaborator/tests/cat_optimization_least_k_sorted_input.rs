//! Spec 72 §4.11: least-k on cost-sorted input is the input prefix.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::literate::{extract_ken_md, KenMdFenceRole};
use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError, Expr, Span};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const ARGMIN: &str = "Algorithm.Optimization.Argmin";
const LAW: &str = "Algorithm.Optimization.Argmin.least_k_sorted_input";
const SEED: &str =
    include_str!("../../../conformance/stdlib/optimization/seed-least-k-sorted-input.md");
const OPEN: &str = "open_least_k_sorted_input";
const CLOSED: &str = "c_law_tied";

fn loaded_argmin() -> (ElabEnv, GlobalId) {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Function.Combinators",
        "Core.Logic.Or",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.List",
        "Data.Numeric.Nat.Order",
        "Data.Collections.Derived",
        "Data.Collections.NonEmpty",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "providers inherit a nonempty trust set");
    let owned = env
        .elaborate_module_from_roots(&roots, ARGMIN)
        .expect("Argmin roots-loads");
    let after: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!(
        "Argmin trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(after, before, "Argmin adds no trusted GlobalIds");
    let law = *env
        .globals
        .get(LAW)
        .expect("Argmin exposes the sorted-input law");
    assert!(owned.contains(&law), "Argmin owns {LAW}");
    assert!(
        matches!(env.env.lookup(law), Some(Decl::Transparent { .. })),
        "{LAW} has a checked Transparent body"
    );
    (env, law)
}

fn cites(term: &Term, law: GlobalId) -> bool {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == law) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

fn assert_citation(
    env: &ElabEnv,
    declared: &[GlobalId],
    name: &str,
    law: GlobalId,
    expected: bool,
) {
    let id = env.globals[name];
    assert!(declared.contains(&id), "seed declared {name}");
    let (_, body) = env.env.transparent_body(id).expect("checked seed theorem");
    assert_eq!(cites(&body, law), expected, "{name}: citation of {LAW}");
}

// Refused fences may repeat the accepted prefix. Select by the final parsed
// declaration, not by fence number or an occurrence of a name in the prose.
fn seed_case(name: &str) -> (&'static str, Span, Expr) {
    let mut cases = extract_ken_md(SEED)
        .expect("seed fences extract")
        .fences
        .into_iter()
        .filter(|fence| matches!(fence.role, KenMdFenceRole::Source | KenMdFenceRole::Reject))
        .filter_map(|fence| {
            let source = &SEED[fence.body_range];
            match &parse_decls(source).expect("seed declarations parse").pop() {
                Some(SourceDecl::TheoremDecl {
                    name: actual,
                    span,
                    body,
                    ..
                }) if actual == name => Some((source, span.clone(), body.clone())),
                _ => None,
            }
        });
    let found = cases
        .next()
        .unwrap_or_else(|| panic!("missing seed case {name}"));
    assert!(cases.next().is_none(), "duplicate seed case {name}");
    found
}

fn covers(outer: &Span, inner: &Span) -> bool {
    outer.start <= inner.start && inner.start < inner.end && inner.end <= outer.end
}

fn expect_kernel_mismatch(
    env: &mut ElabEnv,
    row: &str,
    label: &str,
    claim: &Span,
    blame: Option<&Span>,
) {
    match env.elaborate_file(row) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if covers(claim, &span) && blame.is_none_or(|token| covers(&span, token)) => {
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label}: expected a local KernelRejected(TypeMismatch), got {other:?}"),
    }
}

fn expect_refl_mismatch(env: &mut ElabEnv, row: &str, label: &str, proof: &Span) {
    match env.elaborate_file(row) {
        Err(ElabError::TypeMismatch { span, .. }) if &span == proof => {
            eprintln!("{label}: TypeMismatch at {span:?}");
        }
        other => panic!("{label}: expected TypeMismatch at its Refl, got {other:?}"),
    }
}

fn checked_closed_prefix(prefix: &str) -> ElabEnv {
    let (mut env, law) = loaded_argmin();
    let declared = env
        .elaborate_file(prefix)
        .expect("accepted closed prefix checks");
    assert_citation(&env, &declared, CLOSED, law, true);
    for control in [
        "v_least_one_unsorted",
        "v_take_one_unsorted",
        "v_least_two_tied",
        "v_take_two_tied",
        "tied_is_sorted",
    ] {
        assert_citation(&env, &declared, control, law, false);
    }
    env
}

/// Durable invariant (§4.11): the roots-loaded package adds no trusted
/// identities, and the generic selective import cites Argmin's owned checked
/// law. The providers' own trust is not audited here.
#[test]
fn open_sorted_input_cites_the_owned_law_without_added_trust() {
    let (source, _, _) = seed_case(OPEN);
    let (mut env, law) = loaded_argmin();
    let declared = env
        .elaborate_file(source)
        .expect("open law application checks");
    assert_citation(&env, &declared, OPEN, law, true);
}

/// Durable invariant (AC-0): neither computation nor the bare premise closes
/// the open seed goal. Other routes, such as congruence under `take`, are not
/// ruled out by these replacements.
#[test]
fn open_sorted_input_refuses_computation_and_the_bare_premise() {
    let (source, claim, body) = seed_case(OPEN);
    let proof = body.span();
    let prefix = &source[..claim.start];
    for replacement in ["Refl", "Proved", "sorted_xs"] {
        let mut row = source[claim.start..claim.end].to_owned();
        let start = proof.start - claim.start;
        row.replace_range(start..proof.end - claim.start, replacement);
        let (mut env, _) = loaded_argmin();
        env.elaborate_file(prefix)
            .expect("fresh accepted open imports");
        let label = format!("{OPEN} by {replacement}");
        if replacement == "Refl" {
            expect_refl_mismatch(
                &mut env,
                &row,
                &label,
                &Span::new(start, start + replacement.len()),
            );
        } else {
            expect_kernel_mismatch(&mut env, &row, &label, &Span::new(0, row.len()), None);
        }
    }
}

/// Durable invariant (§4.11 seed): on costs 2 then 1 at k=1, `least_k`
/// gives [Q] and `take` gives [P]. On the sorted tie both give [R,Q]. These
/// fixed controls do not derive their values from the law or prove it in general.
#[test]
fn closed_controls_distinguish_unsorted_input_and_preserve_sorted_ties() {
    let (source, _, _) = seed_case(CLOSED);
    checked_closed_prefix(source);
}

/// Durable invariant (AC-0): each false unsorted claim refuses after a fresh
/// accepted closed prefix. The controls' distinct outputs, not an incidental
/// error, distinguish this input from the sorted case.
#[test]
fn unsorted_twins_refuse_at_their_own_claims() {
    for name in ["twin_unsorted_prefix", "twin_law_unsorted"] {
        let (source, claim, _) = seed_case(name);
        let (prefix, row) = source.split_at(claim.start);
        let mut env = if prefix.trim().is_empty() {
            checked_closed_prefix(seed_case(CLOSED).0)
        } else {
            checked_closed_prefix(prefix)
        };
        let parsed = parse_decls(row).expect("isolated twin parses");
        let [SourceDecl::TheoremDecl {
            name: actual,
            span: claim,
            body,
            ..
        }] = parsed.as_slice()
        else {
            panic!("{name} must be one isolated theorem");
        };
        assert_eq!(actual, name);
        if name == "twin_unsorted_prefix" {
            assert!(matches!(body, Expr::ECon(token, _) if token == "Refl"));
            expect_refl_mismatch(&mut env, row, name, body.span());
        } else {
            let Expr::EApp(_, last, _) = body else {
                panic!("{name} must apply the law to its premise");
            };
            assert!(matches!(&**last, Expr::ECon(token, _) if token == "Proved"));
            expect_kernel_mismatch(&mut env, row, name, claim, Some(last.span()));
        }
    }
}
