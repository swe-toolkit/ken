//! Spec 69 §25 and the sort-idempotence seed. Promise class: durable invariant.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{
    extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole, Type,
};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const TRACE: &str = "Data.Time.EventTrace";
const IDEMPOTENT: &str = "trace_sort_idempotent";
const ORDERED_FIXED: &str = "trace_ordered_sort_fixed";
const OPEN_ROWS: [(&str, &str); 2] = [
    ("sorted_twice_open", IDEMPOTENT),
    ("ordered_fixed_open", ORDERED_FIXED),
];
const CLOSED: &str = "closed_by_law";
const REORDERS: &str = "closed_sort_reorders";
const REFUSED: &str = "sort_is_identity";
const SEED: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../conformance/stdlib/time-and-events/seed-trace-sort-idempotent.md"
));

fn loaded() -> (ElabEnv, Vec<GlobalId>) {
    let roots = &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    env.elaborate_module_from_roots(roots, "Data.Collections.Derived")
        .expect("checked collections provider roots-loads");
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    let owned = env
        .elaborate_module_from_roots(roots, TRACE)
        .expect("EventTrace proof bodies check");
    let after = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    eprintln!(
        "EventTrace trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    assert_eq!(before, after, "EventTrace adds no trusted identities");
    (env, owned)
}

fn seed_case(theorem_name: &str) -> &'static str {
    let mut selected = None;
    for fence in extract_ken_md(SEED)
        .expect("§25 seed extracts")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
    {
        let source = &SEED[fence.body_range];
        if parse_decls(source)
            .expect("§25 seed source parses")
            .into_iter()
            .any(
                |decl| matches!(&decl, SourceDecl::TheoremDecl { name, .. } if name == theorem_name),
            )
        {
            assert!(
                selected.replace(source).is_none(),
                "duplicate §25 case {theorem_name}"
            );
        }
    }
    selected.unwrap_or_else(|| panic!("missing §25 case {theorem_name}"))
}

fn prefix_source() -> &'static str {
    // The reorder theorem's name also appears in a display of the false
    // claim. Select the complete accepted prefix by its open theorem.
    seed_case(OPEN_ROWS[0].0)
}

fn accepted_prefix(env: &mut ElabEnv, source: &str) -> Vec<GlobalId> {
    // The seed supplies all imports; rooting the package is not a client import.
    env.elaborate_file(source)
        .expect("complete accepted §25 seed prefix checks")
}

fn cites(body: &Term, law: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == law)
        || body.children().into_iter().any(|child| cites(child, law))
}

fn assert_citation(env: &ElabEnv, declared: &[GlobalId], row: &str, law: &str, expected: bool) {
    let id = env.globals[row];
    assert!(declared.contains(&id), "seed client declares {row}");
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{row} must have a checked body");
    };
    let law_id = env.globals[&format!("{TRACE}.{law}")];
    assert_eq!(cites(body, law_id), expected, "{row}: citation of {law}");
}

fn theorem(source: &str, name: &str) -> SourceDecl {
    parse_decls(source)
        .expect("seed control parses")
        .into_iter()
        .find(|decl| matches!(decl, SourceDecl::TheoremDecl { name: actual, .. } if actual == name))
        .unwrap_or_else(|| panic!("missing {name} in accepted seed"))
}

// Rewrite only the parsed closing expression and reparse for the new spans.
fn with_closing_term(source: &str, name: &str, replacement: &str) -> (String, SourceDecl) {
    let SourceDecl::TheoremDecl { body, .. } = &theorem(source, name) else {
        unreachable!("theorem selector")
    };
    let span = body.span();
    let mut control = source.to_owned();
    control.replace_range(span.start..span.end, replacement);
    let claim = theorem(&control, name);
    (control, claim)
}

// In `Equal carrier lhs rhs`, replace the final argument of the parsed type.
fn with_reorder_rhs(source: &str, replacement: &str) -> (String, SourceDecl) {
    let SourceDecl::TheoremDecl {
        params,
        theorem: statement,
        ..
    } = &theorem(source, REORDERS)
    else {
        unreachable!("theorem selector")
    };
    assert!(params.is_empty(), "reorder control must be closed");
    let Type::TApp(_, rhs, _) = statement else {
        panic!("expected an applied result type in {REORDERS}");
    };
    let span = rhs.span();
    let mut control = source.to_owned();
    control.replace_range(span.start..span.end, replacement);
    let claim = theorem(&control, REORDERS);
    (control, claim)
}

/// MEASURED: exact trust sets match; each positive row cites its owned
/// Transparent law. CLAIMED: both public laws are reusable without new trust.
/// THE GAP: inherited trust remains, and the closed usage also checks by Refl.
#[test]
fn seed_checks_against_owned_laws_without_new_trust() {
    let accepted = prefix_source();
    let (mut env, owned) = loaded();
    for law in [IDEMPOTENT, ORDERED_FIXED] {
        let id = env.globals[&format!("{TRACE}.{law}")];
        assert!(owned.contains(&id), "EventTrace owns {law}");
        assert!(matches!(env.env.lookup(id), Some(Decl::Transparent { .. })));
    }
    let declared = accepted_prefix(&mut env, accepted);
    for (row, law) in OPEN_ROWS {
        assert_citation(&env, &declared, row, law, true);
    }
    assert_citation(&env, &declared, CLOSED, IDEMPOTENT, true);

    let (by_refl, _) = with_closing_term(accepted, CLOSED, "Refl");
    let (mut env, _) = loaded();
    let declared = env
        .elaborate_file(&by_refl)
        .expect("closed usage computes without the law");
    for law in [IDEMPOTENT, ORDERED_FIXED] {
        assert_citation(&env, &declared, CLOSED, law, false);
    }
}

/// MEASURED: changing only either open proof's closing term to Refl or
/// Proved refuses locally. CLAIMED: neither open witness is computation-only.
/// THE GAP: the test rules out those two closings, not every other proof.
#[test]
fn open_seed_claims_do_not_close_by_computation() {
    let accepted = prefix_source();
    let (mut env, _) = loaded();
    accepted_prefix(&mut env, accepted);
    for (row, _) in OPEN_ROWS {
        for replacement in ["Refl", "Proved"] {
            let (control, claim) = with_closing_term(accepted, row, replacement);
            let SourceDecl::TheoremDecl {
                params,
                span: claim,
                body,
                ..
            } = &claim
            else {
                unreachable!("theorem selector")
            };
            assert!(!params.is_empty(), "{row} must be open");
            let (mut env, _) = loaded();
            match (replacement, env.elaborate_file(&control)) {
                ("Refl", Err(ElabError::TypeMismatch { span, .. })) if &span == body.span() => {
                    eprintln!("{row} by Refl: TypeMismatch at {span:?}");
                }
                (
                    "Proved",
                    Err(ElabError::KernelRejected {
                        error: KernelError::TypeMismatch { .. },
                        span,
                    }),
                ) if claim.start <= span.start
                    && span.start < span.end
                    && span.end <= claim.end =>
                {
                    eprintln!("{row} by Proved: KernelRejected(TypeMismatch) at {span:?}");
                }
                (_, other) => panic!("{row} by {replacement} must refuse locally: {other:?}"),
            }
        }
    }
}

/// MEASURED: the isolated open twin kernel-refuses after a fresh accepted
/// prefix. CLAIMED: the idempotence law cannot remove the remaining sort.
/// THE GAP: the closed reorder control supplies falsity separately.
#[test]
fn premise_free_identity_twin_refuses() {
    let (mut env, _) = loaded();
    accepted_prefix(&mut env, prefix_source());
    let refused = seed_case(REFUSED);
    let decls = parse_decls(refused).expect("isolated seed refusal parses");
    let [SourceDecl::TheoremDecl {
        name,
        params,
        span: claim,
        ..
    }] = decls.as_slice()
    else {
        panic!("expected one isolated refused theorem");
    };
    assert_eq!(name, REFUSED);
    assert!(!params.is_empty(), "refused twin must be open");
    match env.elaborate_file(refused) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if claim.start <= span.start && span.start < span.end && span.end <= claim.end => {
            eprintln!("{REFUSED}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{REFUSED} must kernel-refuse at its own theorem: {other:?}"),
    }
}

/// MEASURED: [3, 1] sorts to [1, 3], but the same proof cannot equate the
/// result with [3, 1]. CLAIMED: the premise-free fixed point is false.
/// THE GAP: this concrete refutation does not prove the ordered law.
#[test]
fn descending_trace_sorts_to_ascending_not_itself() {
    let accepted = prefix_source();
    let (mut env, _) = loaded();
    let declared = accepted_prefix(&mut env, accepted);
    for law in [IDEMPOTENT, ORDERED_FIXED] {
        assert_citation(&env, &declared, REORDERS, law, false);
    }

    let (control, claim) = with_reorder_rhs(accepted, "unsorted");
    let SourceDecl::TheoremDecl { body, .. } = &claim else {
        unreachable!("theorem selector")
    };
    let (mut env, _) = loaded();
    match env.elaborate_file(&control) {
        Err(ElabError::TypeMismatch { span, .. }) if &span == body.span() => {
            eprintln!("{REORDERS} with unsorted RHS: TypeMismatch at {span:?}");
        }
        other => panic!("unsorted RHS must refuse at {REORDERS}'s body: {other:?}"),
    }
}

/// MEASURED: selective imports admit both laws but refuse the qualified
/// suffix helper. CLAIMED: these two laws, not that staging lemma, are API.
/// THE GAP: this tests named imports, not the full export population.
#[test]
fn public_sort_laws_import_but_suffix_helper_stays_private() {
    let (mut env, _) = loaded();
    for law in [IDEMPOTENT, ORDERED_FIXED] {
        env.elaborate_file(&format!("import {TRACE} ({law})"))
            .unwrap_or_else(|err| panic!("public law {law} must import: {err:?}"));
    }
    let helper = "trace_sort_append_sorted_suffix";
    let qualified = format!("{TRACE}.{helper}");
    match env.elaborate_file(&format!("import {TRACE} ({helper})")) {
        Err(ElabError::UnboundName { name, .. }) if name == qualified => {}
        other => panic!("{helper} must stay unimportable: {other:?}"),
    }
}
