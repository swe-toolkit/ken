//! Right factoring under syntactic absence (Symbolic Algebra §26).
//! Promise class: durable invariant. The authored CV seed is a package-test
//! input, not an official conformance-runner result.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{
    extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole, Span,
};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.SymbolicAlgebra.NatPolynomial";
const LAW: &str = "deriv_absent_factor_right";
const OPEN: &str = "factor_right_absent_open";
const CLOSED: &str = "factor_right_present_decides_false";
const TWIN: &str = "factor_right_present_refused";
const SEED_PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../conformance/stdlib/symbolic-algebra/seed-derivative-absent-factor-right.md"
);

const GENERIC_CLIENT: &str = r#"
import Core.Classes.LawfulClasses (IsTrue)
import Algorithm.SymbolicAlgebra.NatPolynomial
  (Expr, EMul, deriv, occurs, poly_eq, deriv_absent_factor_right)

theorem client_right_factor
      (v : Nat) (c : Expr) (e : Expr) (absent : Equal Bool (occurs v c) False)
    : IsTrue (poly_eq (deriv v (EMul e c)) (EMul (deriv v e) c)) =
  deriv_absent_factor_right v c e absent
"#;

fn roots() -> [PathBuf; 1] {
    [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")]
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_package(env: &mut ElabEnv) -> GlobalId {
    let owned = env
        .elaborate_module_from_roots(&roots(), PACKAGE)
        .expect("NatPolynomial roots-loads");
    let law = env.globals[&format!("{PACKAGE}.{LAW}")];
    assert!(owned.contains(&law), "NatPolynomial owns the §26 law");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    law
}

fn cites(term: &Term, owner: GlobalId) -> bool {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == owner) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

fn checked_citation(env: &ElabEnv, name: &str, owner: GlobalId) -> bool {
    let (_, body) = env
        .env
        .transparent_body(env.globals[name])
        .unwrap_or_else(|| panic!("{name} has a checked Transparent body"));
    cites(&body, owner)
}

/// MEASURED: exact trusted identities survive loading on the existing
/// providers and applying the owned Transparent theorem under a selective
/// import. CLAIMED: the package adds no trust and exports the open law with
/// only syntactic absence. THE GAP: inherited trust is not audited here.
#[test]
fn generic_right_factor_is_owned_public_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Collections.Derived",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots(), provider)
            .unwrap_or_else(|error| panic!("{provider} roots-loads: {error:?}"));
    }
    let before = trusted(&env);
    let law = load_package(&mut env);
    let after = trusted(&env);
    eprintln!(
        "NatPolynomial §26 trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "NatPolynomial adds no trusted GlobalId");
    env.elaborate_file(GENERIC_CLIENT)
        .expect("generic right factoring checks under only syntactic absence");
    let client = trusted(&env);
    assert_eq!(after, client, "generic client adds no trust");
    assert!(checked_citation(&env, "client_right_factor", law));
}

fn read_seed() -> String {
    std::fs::read_to_string(SEED_PATH)
        .unwrap_or_else(|error| panic!("read the authored §26 seed at {SEED_PATH}: {error}"))
}

fn seed_case<'a>(seed: &'a str, name: &str) -> &'a str {
    let mut selected = None;
    for fence in extract_ken_md(seed)
        .expect("§26 seed Ken fences extract")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
    {
        let source = &seed[fence.body_range];
        for decl in parse_decls(source).expect("§26 seed client parses") {
            if matches!(&decl, SourceDecl::TheoremDecl { name: actual, .. } if actual == name) {
                assert!(selected.replace(source).is_none(), "unique seed row {name}");
            }
        }
    }
    selected.unwrap_or_else(|| panic!("§26 seed is missing {name}"))
}

fn loaded() -> (ElabEnv, GlobalId) {
    let mut env = ElabEnv::new().expect("compiler base");
    let law = load_package(&mut env);
    (env, law)
}

fn accepted_prefix(seed: &str) -> &str {
    let prefix = seed_case(seed, OPEN);
    let (mut env, law) = loaded();
    let before = trusted(&env);
    env.elaborate_file(prefix)
        .expect("complete actual §26 accepted prefix checks");
    assert!(checked_citation(&env, OPEN, law), "open seed cites §26");
    assert!(
        !checked_citation(&env, CLOSED, law),
        "the closed counterexample checks without the factoring law"
    );
    assert_eq!(before, trusted(&env), "accepted §26 seed adds no trust");
    prefix
}

fn inside(span: &Span, claim: &Span) -> bool {
    claim.start <= span.start && span.start < span.end && span.end <= claim.end
}

/// MEASURED: the accepted open client cites the law, the closed counterexample
/// does not, and the actual twin appended alone fails at its own occurrence
/// premise. CLAIMED: the absent-factor law cannot supply this present-factor
/// application. THE GAP: only the separate closed row exhibits falsity.
#[test]
fn actual_seed_accepts_and_the_isolated_twin_refuses_at_absence() {
    let seed = read_seed();
    let prefix = accepted_prefix(&seed);
    let twin = seed_case(&seed, TWIN);
    let decls = parse_decls(twin).expect("isolated §26 twin parses");
    let [SourceDecl::TheoremDecl { name, span, .. }] = decls.as_slice() else {
        panic!("the §26 refusal fence must isolate its single theorem");
    };
    assert_eq!(name, TWIN);
    let twin_start = prefix.len() + 1;
    let claim = Span::new(twin_start + span.start, twin_start + span.end);
    let source = format!("{prefix}\n{twin}");

    let (mut env, _) = loaded();
    let occurs = env.globals[&format!("{PACKAGE}.occurs")];
    match env.elaborate_file(&source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { expected, .. },
            span,
        }) if inside(&span, &claim) && cites(&expected, occurs) => {
            eprintln!("{TWIN}: occurrence premise KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{TWIN} must kernel-refuse at its own occurrence premise: {other:?}"),
    }
}

/// MEASURED: substituting only the actual open row's proof with `Proved` or
/// the selectively imported left law yields a declaration-local kernel type
/// mismatch. CLAIMED: this client needs more than computation and cannot
/// reuse §25 in place of §26. THE GAP: an independent proof of §26 can exist.
#[test]
fn open_seed_does_not_close_by_computation_or_with_the_left_law() {
    let seed = read_seed();
    let prefix = accepted_prefix(&seed);
    let decls = parse_decls(prefix).expect("accepted source parses");
    let (claim, body) = decls
        .iter()
        .find_map(|decl| match decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN => Some((span, body.span())),
            _ => None,
        })
        .expect("the actual open theorem");

    for (extra_import, replacement) in [
        ("", "Proved"),
        (
            "import Algorithm.SymbolicAlgebra.NatPolynomial (deriv_absent_factor)\n",
            "deriv_absent_factor Zero (EVar (Suc Zero)) e Proved",
        ),
    ] {
        let (mut env, _) = loaded();
        // Retain the seed's imports and unchanged open statement. Omit the
        // succeeding closed control so the substituted proof is the only probe.
        let source = format!(
            "{extra_import}{}{replacement}{}",
            &prefix[..body.start],
            &prefix[body.end..claim.end],
        );
        let claim = Span::new(extra_import.len() + claim.start, source.len());
        match env.elaborate_file(&source) {
            Err(ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                span,
            }) if inside(&span, &claim) => {
                eprintln!("{OPEN} by {replacement}: KernelRejected(TypeMismatch) at {span:?}");
            }
            other => {
                panic!("{OPEN} must kernel-refuse {replacement} in its own theorem: {other:?}")
            }
        }
    }
}
