//! Spec 67 §25: a horizontal cut preserves the sum of the two row areas.
//! Promise class: durable invariant. The seed is checked as a package client,
//! not executed by the official conformance runner.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{
    extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole, Span,
};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.Geometry.NatBox";
const LAW: &str = "Algorithm.Geometry.NatBox.area_split_y";
const OPEN: &str = "split_open_in_hy";
const TWIN: &str = "refused_split_without_low_premise";
const GENERIC: &str = r#"import Core.Classes.LawfulClasses (IsTrue as CatalogIsTrue, leq_nat)
import Data.Numeric.Nat.Arithmetic (add)
import Algorithm.Geometry.NatBox (MkPoint, MkBox, area, area_split_y)

theorem generic_area_split_y (lx : Nat) (ly : Nat) (m : Nat) (hx : Nat) (hy : Nat)
    : CatalogIsTrue (leq_nat ly (Suc m))
      → CatalogIsTrue (leq_nat m hy)
      → Equal Nat
          (add (area (MkBox (MkPoint lx ly) (MkPoint hx m)))
               (area (MkBox (MkPoint lx (Suc m)) (MkPoint hx hy))))
          (area (MkBox (MkPoint lx ly) (MkPoint hx hy))) =
  area_split_y lx ly m hx hy
"#;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_package(env: &mut ElabEnv) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[repo().join("catalog/packages")], PACKAGE)
        .expect("NatBox root-loads with its checked row split")
}

fn package_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load_package(&mut env);
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn cites_law(env: &ElabEnv, theorem: &str) -> bool {
    let law = env.globals[LAW];
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(env.globals[theorem]) else {
        panic!("{theorem} must have a checked transparent body");
    };
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == law) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// MEASURED: exactly the same trusted IDs occur after loading NatBox and
/// checking the generic client; the selective import cites an owned,
/// transparent theorem. CLAIMED: the row split is publicly reusable without
/// new trust. THE GAP: the providers can still carry inherited assumptions.
#[test]
fn generic_row_split_is_owned_public_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    let roots = [repo().join("catalog/packages")];
    for provider in [
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("provider {provider} root-loads: {error:?}"));
    }
    let before = trusted(&env);
    let owned = load_package(&mut env);
    let after = trusted(&env);
    eprintln!(
        "NatBox trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "NatBox adds no trusted GlobalId identity");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "{LAW} is owned by NatBox");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    env.elaborate_file(GENERIC)
        .expect("generic selective-import client with both premises checks");
    assert!(cites_law(&env, "generic_area_split_y"));
    assert_eq!(after, trusted(&env), "generic client adds no trust");
}

fn seed() -> String {
    let path = repo().join("conformance/stdlib/geometry/seed-area-split-y.md");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

fn seed_clients(seed: &str) -> impl Iterator<Item = (&str, Vec<SourceDecl>)> {
    extract_ken_md(seed)
        .expect("§25 seed Ken fences extract")
        .fences
        .into_iter()
        .filter(|fence| {
            matches!(
                fence.role,
                KenMdFenceRole::Source | KenMdFenceRole::Example | KenMdFenceRole::Reject
            )
        })
        .map(move |fence| {
            let source = &seed[fence.body_range];
            (source, parse_decls(source).expect("§25 seed client parses"))
        })
}

fn accepted_client(seed: &str) -> &str {
    let mut accepted = seed_clients(seed).filter(|(_, decls)| {
        let has = |row| decls.iter().any(|decl| decl.name() == row);
        has(OPEN) && has("lower_row_area") && !has(TWIN)
    });
    let (source, _) = accepted.next().expect("accepted CV client");
    assert!(accepted.next().is_none(), "unambiguous accepted CV client");
    source
}

fn refused_twin(seed: &str) -> &str {
    let mut twins = seed_clients(seed).flat_map(|(source, decls)| {
        decls.into_iter().filter_map(move |decl| match &decl {
            SourceDecl::TheoremDecl { name, span, .. } if name == TWIN => {
                Some(&source[span.start..span.end])
            }
            _ => None,
        })
    });
    let twin = twins.next().expect("actual CV twin");
    assert!(twins.next().is_none(), "unambiguous CV twin");
    twin
}

fn accepted_env(accepted: &str) -> ElabEnv {
    let mut env = package_env();
    let before = trusted(&env);
    env.elaborate_file(accepted)
        .expect("complete authored accepted seed checks");
    assert_eq!(trusted(&env), before, "accepted seed adds no trusted IDs");
    assert!(cites_law(&env, OPEN), "open client cites the checked law");
    env
}

fn inside(span: &Span, outer: &Span) -> bool {
    outer.start <= span.start && span.start < span.end && span.end <= outer.end
}

fn assert_kernel_refusal(env: &mut ElabEnv, source: &str, claim: &Span, name: &str) {
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if inside(&span, claim) => {
            eprintln!("{name}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{name} must kernel-refuse in its own declaration: {other:?}"),
    }
}

/// MEASURED: the complete CV client checks and the isolated twin refuses
/// at its declaration. CLAIMED: the open use is valid and the weaker claim
/// is false at hy = 3. THE GAP: falsity comes from the independent closed
/// controls, not from the twin's diagnostic, which does not locate an argument.
#[test]
fn authored_row_split_checks_and_dropped_low_premise_refuses() {
    let seed = seed();
    let mut env = accepted_env(accepted_client(&seed));
    for row in [
        "lower_row_area",
        "upper_row_area",
        "whole_area",
        "empty_lower_row",
        "dropped_low_premise_false_at_three",
        "dropped_low_whole_is_zero",
        "dropped_low_premise_is_false",
    ] {
        assert!(!cites_law(&env, row), "{row} checks independently");
    }
    let twin = refused_twin(&seed);
    assert_kernel_refusal(&mut env, twin, &Span::new(0, twin.len()), TWIN);
}

/// MEASURED: replacing only the authored open proof body by a computation-only
/// closing fails in the target declaration for Proved and at the proof body
/// for Refl. CLAIMED: computation alone does not supply the open proof.
/// THE GAP: other non-computational proofs are not excluded.
#[test]
fn authored_open_row_split_does_not_close_by_computation() {
    let seed = seed();
    let accepted = accepted_client(&seed);
    let decls = parse_decls(accepted).expect("accepted seed parses");
    let (claim, body) = decls
        .iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN => Some((span, body.span())),
            _ => None,
        })
        .expect("open theorem declaration and proof spans");
    for closing in ["Proved", "Refl"] {
        let binders = "λhl. λhh. ";
        let prefix = &accepted[..body.start];
        let source = format!(
            "{prefix}{binders}{closing}{}",
            &accepted[body.end..claim.end]
        );
        let mut env = package_env();
        if closing == "Proved" {
            assert_kernel_refusal(
                &mut env,
                &source,
                &Span::new(claim.start, source.len()),
                "open split by Proved",
            );
        } else {
            let start = prefix.len() + binders.len();
            let terminal = Span::new(start, start + closing.len());
            match env.elaborate_file(&source) {
                Err(ElabError::TypeMismatch { span, reason })
                    if inside(&span, &terminal) && reason.contains("not convertible") =>
                {
                    eprintln!("open split by Refl: TypeMismatch at {span:?}");
                }
                other => panic!("{OPEN} must refuse Refl at its body: {other:?}"),
            }
        }
    }
}
