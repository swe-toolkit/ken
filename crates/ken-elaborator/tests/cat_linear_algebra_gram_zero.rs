//! Spec 65 §27: a zero Gram product forces the input matrix to be zero.
//! Promise class: durable invariant. The CV seed is input to these package
//! tests, not an official conformance-runner execution.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{extract_ken_md, Decl as SourceDecl, ElabEnv, ElabError, KenMdFenceRole};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const MATRIX: &str = "Algorithm.LinearAlgebra.NatMatrix";
const LAW: &str = "Algorithm.LinearAlgebra.NatMatrix.matrix_zero_of_gram_zero";
const OPEN_ROW: &str = "gram_zero_open_in_a";
const PRODUCT_ROW: &str = "pick_first_second_column_value";
const TWIN: &str = "refused_product_zero_forces_left_zero";

const GENERIC: &str = r#"import Data.Vector.Vector (Vec)
import Algorithm.LinearAlgebra.NatMatrix
  (matrix_product, transpose, matrix_zero, matrix_zero_of_gram_zero)

theorem generic_gram_zero (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m)
    : Equal (Vec (Vec Nat m) m) (matrix_product m n m a (transpose m n a)) (matrix_zero m m)
      → Equal (Vec (Vec Nat n) m) a (matrix_zero m n) =
  matrix_zero_of_gram_zero m n a
"#;

// Check the seed's witnesses against independent literals and use its controls
// at the claimed types, so e.g. a zero input cannot back the false twin.
const COUNTEREXAMPLE: &str = r#"const first_row : Vec Nat (Suc (Suc Zero)) =
  VCons Nat (Suc Zero) (Suc Zero) (VCons Nat Zero Zero (VNil Nat))

const a_literal : Vec (Vec Nat (Suc (Suc Zero))) (Suc Zero) =
  VCons (Vec Nat (Suc (Suc Zero))) Zero first_row (VNil (Vec Nat (Suc (Suc Zero))))

const low : Vec Nat (Suc Zero) = VCons Nat Zero Zero (VNil Nat)
const high : Vec Nat (Suc Zero) = VCons Nat Zero (Suc Zero) (VNil Nat)
const b_literal : Vec (Vec Nat (Suc Zero)) (Suc (Suc Zero)) =
  VCons (Vec Nat (Suc Zero)) (Suc Zero) low
    (VCons (Vec Nat (Suc Zero)) Zero high (VNil (Vec Nat (Suc Zero))))

theorem witness_a : Equal (Vec (Vec Nat (Suc (Suc Zero))) (Suc Zero)) a_literal pick_first =
  Refl

theorem witness_b : Equal (Vec (Vec Nat (Suc Zero)) (Suc (Suc Zero))) b_literal second_column =
  Refl

theorem arbitrary_product_is_zero
    : Equal (Vec (Vec Nat one) one) (matrix_product one two one a_literal b_literal) (matrix_zero one one) =
  pick_first_second_column_value

theorem gram_trace_is_one
    : Equal Nat (trace one (matrix_product one two one a_literal (transpose one two a_literal))) (Suc Zero) =
  pick_first_gram_trace

theorem false_conclusion_implies_one_equals_zero
    : Equal (Vec (Vec Nat two) one) a_literal (matrix_zero one two) → Equal Nat (Suc Zero) Zero =
  pick_first_not_zero
"#;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn load_matrix(env: &mut ElabEnv) -> Vec<GlobalId> {
    env.elaborate_module_from_roots(&[repo().join("catalog/packages")], MATRIX)
        .expect("NatMatrix root-loads with its checked Gram-zero law")
}

fn matrix_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("compiler base");
    load_matrix(&mut env);
    env
}

fn cites(env: &ElabEnv, theorem: GlobalId, needle: GlobalId) -> bool {
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(theorem) else {
        panic!("{theorem:?} must have a checked transparent body");
    };
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == needle) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

fn read_seed() -> String {
    let path = repo().join("conformance/stdlib/linear-algebra/seed-gram-zero.md");
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}

// The compute-only rows can name OPEN_ROW as well. Identify the full accepted
// block by its closed product control, then elaborate and inspect the claims.
fn seed_case<'a>(seed: &'a str, theorem: &str) -> &'a str {
    let mut selected = None;
    for fence in extract_ken_md(seed)
        .expect("§27 seed Ken fences extract")
        .fences
        .into_iter()
        .filter(|fence| fence.role == KenMdFenceRole::Source)
    {
        let source = &seed[fence.body_range];
        for decl in parse_decls(source).expect("§27 seed source parses") {
            if matches!(&decl, SourceDecl::TheoremDecl { name, .. } if name == theorem) {
                assert!(selected.replace(source).is_none(), "duplicate {theorem}");
            }
        }
    }
    selected.unwrap_or_else(|| panic!("missing seed theorem {theorem}"))
}

/// MEASURED: the nonempty trusted identity set stays equal across NatMatrix
/// loading; a generic selective import cites the owned, transparent law.
/// CLAIMED: the generic implication is public without new trust. THE GAP:
/// inherited provider assumptions remain, and citation is not uniqueness.
#[test]
fn generic_gram_zero_is_owned_public_and_adds_no_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    let roots = [repo().join("catalog/packages")];
    for provider in [
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Vector.Vector",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("provider {provider} root-loads: {error:?}"));
    }
    let before = trusted(&env);
    assert!(
        !before.is_empty(),
        "the provider trust baseline is nonempty"
    );
    let owned = load_matrix(&mut env);
    let after = trusted(&env);
    eprintln!(
        "NatMatrix trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    assert_eq!(before, after, "NatMatrix adds no trusted GlobalId identity");

    let law = env.globals[LAW];
    assert!(owned.contains(&law), "{LAW} is owned by NatMatrix");
    for dependency in [
        "Algorithm.LinearAlgebra.NatMatrix.matrix_zero_of_trace_gram_zero",
        "Algorithm.LinearAlgebra.NatMatrix.trace_zero",
    ] {
        let id = env.globals[dependency];
        assert!(
            owned.contains(&id) && cites(&env, law, id),
            "{LAW} cites {dependency}"
        );
    }
    let client = env
        .elaborate_file(GENERIC)
        .expect("generic open selective-import client checks");
    let generic = env.globals["generic_gram_zero"];
    assert!(client.contains(&generic) && cites(&env, generic, law));
    assert_eq!(
        trusted(&env),
        after,
        "the generic client adds no trusted identity"
    );
}

/// MEASURED: the authored open row cites the law, the closed controls do not,
/// and the stronger twin fails after a fresh accepted prefix. CLAIMED: a zero
/// arbitrary product does not force a zero left factor. THE GAP: the refusal
/// identifies the declaration; the separate closed witnesses show falsity.
#[test]
fn authored_gram_zero_checks_and_the_arbitrary_product_twin_refuses() {
    let seed = read_seed();
    let accepted = seed_case(&seed, PRODUCT_ROW);
    let mut env = matrix_env();
    let law = env.globals[LAW];
    let before = trusted(&env);
    let rows = env
        .elaborate_file(accepted)
        .expect("full authored accepted block checks");
    let open = env.globals[OPEN_ROW];
    assert!(
        rows.contains(&open) && cites(&env, open, law),
        "{OPEN_ROW} must cite {LAW}"
    );
    for control in [PRODUCT_ROW, "pick_first_gram_trace", "pick_first_not_zero"] {
        let row = env.globals[control];
        assert!(
            rows.contains(&row) && !cites(&env, row, law),
            "{control} must not cite {LAW}"
        );
    }
    env.elaborate_file(COUNTEREXAMPLE)
        .expect("closed controls identify [[1, 0]] and [[0], [1]] and refute a zero left factor");
    assert_eq!(
        trusted(&env),
        before,
        "accepted clients add no trusted identity"
    );

    let refused = seed_case(&seed, TWIN);
    let claim = parse_decls(refused)
        .expect("refused seed parses")
        .into_iter()
        .find_map(|decl| match &decl {
            SourceDecl::TheoremDecl { name, span, .. } if name == TWIN => Some(span.clone()),
            _ => None,
        })
        .expect("refused twin declaration span");
    let mut fresh = matrix_env();
    fresh
        .elaborate_file(accepted)
        .expect("fresh accepted prefix");
    let source = &refused[claim.start..claim.end];
    match fresh.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if span.start < span.end && span.end <= source.len() => {
            eprintln!("{TWIN}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{TWIN} must kernel-refuse in its own theorem: {other:?}"),
    }
}

/// MEASURED: after a fresh accepted prefix, each changed body fails in the
/// open declaration. CLAIMED: the open row is not a computation-only check.
/// THE GAP: this does not exclude other non-computational proofs.
#[test]
fn authored_open_gram_zero_does_not_close_by_computation() {
    let seed = read_seed();
    let accepted = seed_case(&seed, PRODUCT_ROW);
    matrix_env()
        .elaborate_file(accepted)
        .expect("unmodified open row and prefix check");
    let (claim, body) = parse_decls(accepted)
        .expect("accepted seed parses")
        .into_iter()
        .find_map(|decl| match &decl {
            SourceDecl::TheoremDecl {
                name, span, body, ..
            } if name == OPEN_ROW => Some((span.clone(), body.span().clone())),
            _ => None,
        })
        .expect("open theorem declaration and body spans");
    for (closing, kernel) in [("Proved", true), ("Refl", false)] {
        let mut fresh = matrix_env();
        fresh
            .elaborate_file(&accepted[..claim.start])
            .expect("fresh accepted prefix");
        let head = &accepted[claim.start..body.start];
        let binder = "λgram_zero. ";
        let source = format!("{head}{binder}{closing}{}", &accepted[body.end..claim.end]);
        let token = head.len() + binder.len();
        match fresh.elaborate_file(&source) {
            Err(ElabError::KernelRejected {
                error: KernelError::TypeMismatch { .. },
                span,
            }) if kernel && span.start < span.end && span.end <= source.len() => {
                eprintln!("{OPEN_ROW} by {closing}: KernelRejected(TypeMismatch) at {span:?}");
            }
            Err(ElabError::TypeMismatch { reason, span })
                if !kernel
                    && reason.contains("not convertible")
                    && span.start <= token
                    && token + closing.len() <= span.end
                    && span.end <= source.len() =>
            {
                eprintln!("{OPEN_ROW} by {closing}: {reason} at {span:?}");
            }
            other => panic!("{OPEN_ROW} must refuse {closing} in its own theorem: {other:?}"),
        }
    }
}
