//! Trace Cauchy–Schwarz (Spec 65 §30), using the AC-0 client without
//! depending on the separate CV seed.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const PACKAGE: &str = "Algorithm.LinearAlgebra.NatMatrix";
const LAW: &str = "trace_cauchy_schwarz";
const OPEN: &str = "trace_cauchy_schwarz_open";
const PRIVATE_HELPERS: [&str; 5] = [
    "prepend_all",
    "flatten_rows",
    "dot_prepend_all",
    "flatten_row_dot_sum",
    "flatten_dot_trace",
];

const PREFIX: &str = r#"
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (mul)
import Core.Classes.LawfulClasses (leq_nat)
import Algorithm.LinearAlgebra.NatMatrix (dot, trace, transpose, matrix_product, trace_cauchy_schwarz)

theorem trace_cauchy_schwarz_open
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Bool
        (leq_nat
          (mul (trace m (matrix_product m n m a (transpose m n b))) (trace m (matrix_product m n m a (transpose m n b))))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (trace m (matrix_product m n m b (transpose m n b)))))
        True =
  trace_cauchy_schwarz m n a b

const zero : Nat = Zero
const one : Nat = Suc zero
const two : Nat = Suc one
const four : Nat = Suc (Suc two)
const ten : Nat = Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc (Suc Zero)))))))))
const hundred : Nat = mul ten ten

const orthogonal_a : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one one (VCons Nat zero zero (VNil Nat))) (VNil (Vec Nat two))
const orthogonal_b : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one zero (VCons Nat zero one (VNil Nat))) (VNil (Vec Nat two))
const parallel_a : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one one (VCons Nat zero two (VNil Nat))) (VNil (Vec Nat two))
const parallel_b : Vec (Vec Nat two) one = VCons (Vec Nat two) zero (VCons Nat one two (VCons Nat zero four (VNil Nat))) (VNil (Vec Nat two))
const split_a : Vec (Vec Nat one) two = VCons (Vec Nat one) one (VCons Nat zero one (VNil Nat)) (VCons (Vec Nat one) zero (VCons Nat zero zero (VNil Nat)) (VNil (Vec Nat one)))
const split_b : Vec (Vec Nat one) two = VCons (Vec Nat one) one (VCons Nat zero zero (VNil Nat)) (VCons (Vec Nat one) zero (VCons Nat zero one (VNil Nat)) (VNil (Vec Nat one)))

theorem orthogonal_cross_square_is_zero
    : Equal Nat (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b)))) zero =
  Proved

theorem orthogonal_self_product_is_one
    : Equal Nat (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))) one =
  Proved

theorem parallel_cross_square_is_hundred
    : Equal Nat (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))) (trace one (matrix_product one two one parallel_a (transpose one two parallel_b)))) hundred =
  Proved

theorem parallel_self_product_is_hundred
    : Equal Nat (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_a))) (trace one (matrix_product one two one parallel_b (transpose one two parallel_b)))) hundred =
  Proved

theorem split_cross_square_is_zero
    : Equal Nat (mul (trace two (matrix_product two one two split_a (transpose two one split_b))) (trace two (matrix_product two one two split_a (transpose two one split_b)))) zero =
  Proved

theorem split_self_product_is_one
    : Equal Nat (mul (trace two (matrix_product two one two split_a (transpose two one split_a))) (trace two (matrix_product two one two split_b (transpose two one split_b)))) one =
  Proved

theorem orthogonal_bound_by_law
    : Equal Bool
        (leq_nat
          (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))))
          (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))))
        True =
  trace_cauchy_schwarz one two orthogonal_a orthogonal_b

theorem control_parallel_equality
    : Equal Nat
        (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))) (trace one (matrix_product one two one parallel_a (transpose one two parallel_b))))
        (mul (trace one (matrix_product one two one parallel_a (transpose one two parallel_a))) (trace one (matrix_product one two one parallel_b (transpose one two parallel_b)))) =
  Proved

const split_a_first : Vec Nat one = VCons Nat zero one (VNil Nat)
const split_a_second : Vec Nat one = VCons Nat zero zero (VNil Nat)
const split_b_first : Vec Nat one = VCons Nat zero zero (VNil Nat)
const split_b_second : Vec Nat one = VCons Nat zero one (VNil Nat)

theorem split_first_row_equality
    : Equal Nat (mul (dot one split_a_first split_b_first) (dot one split_a_first split_b_first)) (mul (dot one split_a_first split_a_first) (dot one split_b_first split_b_first)) =
  Proved

theorem split_second_row_equality
    : Equal Nat (mul (dot one split_a_second split_b_second) (dot one split_a_second split_b_second)) (mul (dot one split_a_second split_a_second) (dot one split_b_second split_b_second)) =
  Proved
"#;

const TWIN: &str = r#"
theorem refuse_orthogonal_equality
    : Equal Nat
        (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))) (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_b))))
        (mul (trace one (matrix_product one two one orthogonal_a (transpose one two orthogonal_a))) (trace one (matrix_product one two one orthogonal_b (transpose one two orthogonal_b)))) =
  Proved
"#;

// Tie the row equalities to the matrices, not to detached row operands that
// could stay tight after the split input changes.
const SPLIT_ROW_LINKS: &str = r#"
theorem split_a_uses_checked_rows
    : Equal (Vec (Vec Nat one) two) split_a
        (VCons (Vec Nat one) one split_a_first (VCons (Vec Nat one) zero split_a_second (VNil (Vec Nat one)))) =
  Refl

theorem split_b_uses_checked_rows
    : Equal (Vec (Vec Nat one) two) split_b
        (VCons (Vec Nat one) one split_b_first (VCons (Vec Nat one) zero split_b_second (VNil (Vec Nat one)))) =
  Refl
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn checked_body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to its checked unit"
    );
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must have a checked Transparent body");
    };
    body
}

fn cites(body: &Term, dependency: GlobalId) -> bool {
    let mut pending = vec![body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// Durable invariant. MEASURED: the provider-first trusted identities persist;
/// the owned proof bodies cite the ruled checked derivation and all five
/// helpers refuse selective import. CLAIMED: reuse of vector Cauchy–Schwarz
/// adds no trust. THE GAP: inherited provider assumptions still apply.
#[test]
fn trace_bound_uses_owned_checked_flattening_without_new_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Core.Classes.LawfulClasses",
        "Core.Logic.Transport",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Vector.Vector",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    let owned = load(&mut env, PACKAGE);
    let after = trusted(&env);
    assert!(!before.is_empty(), "provider trust must be populated");
    assert_eq!(after, before, "NatMatrix adds no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatMatrix owns no trusted identity"
    );
    eprintln!(
        "NatMatrix trusted GlobalIds: {} → {}",
        before.len(),
        after.len()
    );
    let qualified = |name| format!("{PACKAGE}.{name}");
    let mut identities = BTreeSet::from([env.globals[&qualified(LAW)]]);
    for helper in PRIVATE_HELPERS {
        let name = qualified(helper);
        checked_body(&env, &owned, &name);
        assert!(
            identities.insert(env.globals[&name]),
            "distinct identity for {name}"
        );
        match env.elaborate_file(&format!("import {PACKAGE} ({helper})")) {
            Err(ElabError::UnboundName { name: unbound, .. }) => assert_eq!(unbound, name),
            other => panic!("{name} must stay unimportable: {other:?}"),
        }
    }
    for (from, to) in [
        (LAW, "dot_cauchy_schwarz"),
        (LAW, "flatten_dot_trace"),
        (LAW, "flatten_rows"),
        (LAW, "leq_transport"),
        ("flatten_dot_trace", "trace_row_dot_sum"),
        ("flatten_dot_trace", "flatten_row_dot_sum"),
        ("flatten_dot_trace", "transpose_invol"),
        ("flatten_row_dot_sum", "dot_prepend_all"),
    ] {
        let body = checked_body(&env, &owned, &qualified(from));
        let dep = qualified(to);
        checked_body(&env, &owned, &dep);
        assert!(
            cites(body, env.globals[&dep]),
            "{from} must cite owned {to}"
        );
    }
}

fn check_prefix() -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, PACKAGE);
    let before = trusted(&env);
    let ids = env
        .elaborate_file(PREFIX)
        .expect("AC-0 accepted client checks");
    assert_eq!(trusted(&env), before, "the accepted client adds no trust");
    (env, ids)
}

fn assert_open_application(mut term: &Term, law: GlobalId) {
    let params = ["m", "n", "a", "b"];
    for param in params {
        let Term::Lam(_, inner) = term else {
            panic!("{OPEN} must abstract {param}");
        };
        term = inner;
    }
    for (index, param) in params.into_iter().rev().enumerate() {
        let Term::App(fun, arg) = term else {
            panic!("{OPEN} must pass {param} to the owned law");
        };
        assert!(
            matches!(arg.as_ref(), Term::Var(actual) if *actual == index),
            "{OPEN} must pass the open argument {param} in order"
        );
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "{OPEN} must apply the exact owned law"
    );
}

/// Durable invariant. MEASURED: the two applications cite the checked law;
/// independent value and row checks separate the strict and tight examples.
/// CLAIMED: tight row bounds need not make the matrix bound tight.
/// THE GAP: finite examples do not prove the generic trace bound.
#[test]
fn open_and_closed_clients_use_the_law_with_independent_values() {
    let (mut env, ids) = check_prefix();
    let law = env.globals[&format!("{PACKAGE}.{LAW}")];
    assert_open_application(checked_body(&env, &ids, OPEN), law);
    assert!(
        cites(checked_body(&env, &ids, "orthogonal_bound_by_law"), law),
        "orthogonal_bound_by_law must cite the exact owned law"
    );
    for name in [
        "orthogonal_cross_square_is_zero",
        "orthogonal_self_product_is_one",
        "parallel_cross_square_is_hundred",
        "parallel_self_product_is_hundred",
        "split_cross_square_is_zero",
        "split_self_product_is_one",
        "control_parallel_equality",
        "split_first_row_equality",
        "split_second_row_equality",
    ] {
        assert!(
            !cites(checked_body(&env, &ids, name), law),
            "{name} checks independently of the law"
        );
    }
    env.elaborate_file(SPLIT_ROW_LINKS)
        .expect("split matrices must contain the rows used in both tight row controls");
    eprintln!("AC-0 client: {} declarations; trace products 0 vs 1, 100 vs 100, 0 vs 1; both split rows tight", ids.len());
}

fn assert_refusal(source: &str, subject: &str, proof: &str) {
    let decls = parse_decls(source).expect("isolated refusal parses");
    let [SourceDecl::TheoremDecl {
        name, body, span, ..
    }] = decls.as_slice()
    else {
        panic!("{subject} must be one theorem");
    };
    assert_eq!(name, subject);
    let token = body.span();
    assert_eq!(&source[token.start..token.end], proof);
    let (mut env, _) = check_prefix();
    match env.elaborate_file(source) {
        Err(ElabError::TypeMismatch { span: at, reason })
            if proof == "Refl"
                && &at == token
                && reason == "Refl: the two sides of the goal are not convertible" =>
        {
            eprintln!("{subject}: {reason} at {at:?}");
        }
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span: at,
        }) if proof == "Proved"
            && span.start <= at.start
            && at.start <= token.start
            && token.end <= at.end
            && at.end <= span.end =>
        {
            eprintln!("{subject}: KernelRejected(TypeMismatch) at {at:?}");
        }
        other => panic!("{subject} must refuse within its own theorem at {proof}: {other:?}"),
    }
}

/// Durable invariant. MEASURED: closed `Proved` accepts the parallel control
/// but not the orthogonal equality on a fresh prefix. CLAIMED: the latter
/// refusal distinguishes a false equality from an unsupported proof form.
/// THE GAP: the example does not classify all equality cases.
#[test]
fn orthogonal_equality_refuses_after_the_parallel_control() {
    assert_refusal(TWIN, "refuse_orthogonal_equality", "Proved");
}

/// Durable invariant. MEASURED: both computation-only terminals refuse on
/// the open signature. CLAIMED: neither substitutes for the open application.
/// THE GAP: this does not prescribe a unique proof of the law.
#[test]
fn open_trace_bound_refuses_refl_and_proved() {
    let decls = parse_decls(PREFIX).expect("accepted client parses");
    let mut found = decls.iter().filter_map(|decl| match decl {
        SourceDecl::TheoremDecl {
            name, span, body, ..
        } if name == OPEN => Some(&PREFIX[span.start..body.span().start]),
        _ => None,
    });
    let signature = found.next().expect("open client is present");
    assert!(found.next().is_none(), "the open client is unique");
    for (name, proof) in [("open_refl", "Refl"), ("open_proved", "Proved")] {
        let source = format!("{}{proof}\n", signature.replacen(OPEN, name, 1));
        assert_refusal(&source, name, proof);
    }
}
