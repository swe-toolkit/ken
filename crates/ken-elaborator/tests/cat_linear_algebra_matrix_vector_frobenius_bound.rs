//! Spec 65 §31: the Frobenius bound and its reviewed client controls.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv};
use ken_kernel::{Decl, GlobalId, Term};

const MATRIX: &str = "Algorithm.LinearAlgebra.NatMatrix";
const LAW: &str = "Algorithm.LinearAlgebra.NatMatrix.matrix_vector_frobenius_bound";
const HELPERS: [&str; 2] = ["trace_gram_row_dot_sum", "matrix_vector_row_bound"];

const PREFIX: &str = r#"
import Data.Vector.Vector (Vec, VNil, VCons)
import Data.Numeric.Nat.Arithmetic (add, mul)
import Core.Classes.LawfulClasses (leq_nat)
import Algorithm.LinearAlgebra.NatMatrix (dot, matrix_vector, matrix_product, transpose, trace, matrix_vector_frobenius_bound)

theorem frobenius_open (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Bool
        (leq_nat
          (dot m (matrix_vector m n a x) (matrix_vector m n a x))
          (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)))
        True =
  matrix_vector_frobenius_bound m n a x

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const ten : Nat = mul five two

fn vec2 (p : Nat) (q : Nat) : Vec Nat two = VCons Nat one p (VCons Nat Zero q (VNil Nat))
fn mat2 (r : Vec Nat two) (s : Vec Nat two) : Vec (Vec Nat two) two =
  VCons (Vec Nat two) one r (VCons (Vec Nat two) Zero s (VNil (Vec Nat two)))

const ones : Vec Nat two = vec2 one one
const skew : Vec (Vec Nat two) two = mat2 (vec2 one two) (vec2 three four)
const flat : Vec (Vec Nat two) two = mat2 (vec2 one one) (vec2 two two)

theorem skew_image : Equal (Vec Nat two) (matrix_vector two two skew ones) (vec2 three (add three four)) = Refl
theorem skew_left : Equal Nat (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones)) (add (mul five ten) (add five three)) = Proved
theorem skew_gram : Equal Nat (trace two (matrix_product two two two skew (transpose two two skew))) (mul three ten) = Proved
theorem skew_right : Equal Nat (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)) (mul (add five one) ten) = Proved

theorem skew_bound
    : Equal Bool
        (leq_nat
          (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones))
          (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)))
        True =
  matrix_vector_frobenius_bound two two skew ones

theorem flat_left : Equal Nat (dot two (matrix_vector two two flat ones) (matrix_vector two two flat ones)) (mul two ten) = Proved
theorem flat_right : Equal Nat (mul (trace two (matrix_product two two two flat (transpose two two flat))) (dot two ones ones)) (mul two ten) = Proved

theorem flat_equal
    : Equal Nat
        (dot two (matrix_vector two two flat ones) (matrix_vector two two flat ones))
        (mul (trace two (matrix_product two two two flat (transpose two two flat))) (dot two ones ones)) =
  Proved
"#;

const OPEN_TWIN: &str = r#"
theorem frobenius_twin (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (x : Vec Nat n)
    : Equal Nat
        (dot m (matrix_vector m n a x) (matrix_vector m n a x))
        (mul (trace m (matrix_product m n m a (transpose m n a))) (dot n x x)) =
  matrix_vector_frobenius_bound m n a x
"#;

const SKEW_EQUAL: &str = r#"
theorem skew_equal
    : Equal Nat
        (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones))
        (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones)) =
  Proved
"#;

const SKEW_REVERSED: &str = r#"
theorem skew_reversed
    : Equal Bool
        (leq_nat
          (mul (trace two (matrix_product two two two skew (transpose two two skew))) (dot two ones ones))
          (dot two (matrix_vector two two skew ones) (matrix_vector two two skew ones)))
        True =
  Proved
"#;

const FIXTURE: &str = r#"
const first_skew_row : Vec Nat two = VCons Nat one one (VCons Nat Zero two (VNil Nat))
const last_skew_row : Vec Nat two = VCons Nat one three (VCons Nat Zero four (VNil Nat))
const last_flat_row : Vec Nat two = VCons Nat one two (VCons Nat Zero two (VNil Nat))

const first_input : Vec Nat two = VCons Nat one one (VCons Nat Zero one (VNil Nat))

theorem input_entries : Equal (Vec Nat two) ones first_input = Refl

theorem skew_entries : Equal (Vec (Vec Nat two) two) skew
  (VCons (Vec Nat two) one first_skew_row (VCons (Vec Nat two) Zero last_skew_row (VNil (Vec Nat two)))) = Refl

theorem flat_entries : Equal (Vec (Vec Nat two) two) flat
  (VCons (Vec Nat two) one first_input (VCons (Vec Nat two) Zero last_flat_row (VNil (Vec Nat two)))) = Refl

theorem input_self_dot_two : Equal Nat (dot two ones ones) (Suc (Suc Zero)) = Proved
"#;

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn prefix() -> (ElabEnv, Vec<GlobalId>, Vec<GlobalId>) {
    let roots = [PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Data.Vector.Vector",
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
    ] {
        env.elaborate_module_from_roots(&roots, provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let before = trusted(&env);
    assert!(!before.is_empty(), "provider trust set must be populated");
    let owned = env
        .elaborate_module_from_roots(&roots, MATRIX)
        .expect("NatMatrix must roots-load");
    let after = trusted(&env);
    assert_eq!(before, after, "NatMatrix must add no trusted identity");
    assert!(
        owned.iter().all(|id| !after.contains(id)),
        "NatMatrix owns no trusted ID"
    );
    let clients = env
        .elaborate_file(PREFIX)
        .expect("the complete accepted Frobenius prefix must check");
    assert_eq!(
        after,
        trusted(&env),
        "the accepted prefix must add no trusted identity"
    );
    eprintln!(
        "NatMatrix trusted GlobalIds: {} → {}, zero owned; {} accepted declarations",
        before.len(),
        after.len(),
        clients.len()
    );
    (env, owned, clients)
}

fn body<'a>(env: &'a ElabEnv, owned: &[GlobalId], name: &str) -> &'a Term {
    let id = env.globals[name];
    assert!(
        owned.contains(&id),
        "{name} must belong to the checked unit"
    );
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
        panic!("{name} must be Transparent");
    };
    body
}

fn law_arguments<'a>(mut term: &'a Term, law: GlobalId, row: &str) -> Vec<&'a Term> {
    let mut args = Vec::new();
    while let Term::App(fun, arg) = term {
        args.push(arg.as_ref());
        term = fun;
    }
    assert!(
        matches!(term, Term::Const { id, .. } if *id == law),
        "{row} must apply the exact owned Frobenius law"
    );
    args.reverse();
    args
}

/// Durable invariant. MEASURED: exact trust identity equality across the
/// package and prefix, owned checked declarations, private helper imports
/// refused, and a client applying the owned law to four open variables.
/// CLAIMED: the public bound is usable generically without new trust.
/// THE GAP: assumptions inherited from the providers still apply.
#[test]
fn open_bound_is_owned_checked_and_trust_neutral() {
    let (mut env, owned, clients) = prefix();
    body(&env, &owned, LAW);
    let law = env.globals[LAW];
    let mut ids = BTreeSet::from([law]);
    for helper in HELPERS {
        let name = format!("{MATRIX}.{helper}");
        body(&env, &owned, &name);
        assert!(
            ids.insert(env.globals[&name]),
            "distinct checked identity for {helper}"
        );
        let import = format!("import {MATRIX} ({helper})");
        parse_decls(&import).expect("private import fixture parses");
        let refusal = env
            .elaborate_file(&import)
            .expect_err("private helper must not import");
        eprintln!("{helper} not selectively importable (observed diagnostic): {refusal:?}");
    }
    let mut proof = body(&env, &clients, "frobenius_open");
    for param in ["m", "n", "a", "x"] {
        let Term::Lam(_, next) = proof else {
            panic!("open client must abstract {param}")
        };
        proof = next;
    }
    let args = law_arguments(proof, law, "open bound");
    assert!(
        matches!(
            args.as_slice(),
            [Term::Var(3), Term::Var(2), Term::Var(1), Term::Var(0)]
        ),
        "the open bound must pass m, n, a and x in order"
    );
}

/// Durable invariant. MEASURED: checked fixture entries, skew image [3,7],
/// strict sides 58 and 60, and a tight same-form equality at 20. The skew
/// bound applies the owned law. CLAIMED: the bound can be strict or tight.
/// THE GAP: the finite fixtures do not replace the generic theorem.
#[test]
fn skew_is_strict_and_flat_attains_the_bound() {
    let (mut env, _, clients) = prefix();
    let before = trusted(&env);
    env.elaborate_file(FIXTURE)
        .expect("independent fixture entries and input self-dot must check");
    assert_eq!(before, trusted(&env), "fixture oracles add no trust");
    let args = law_arguments(
        body(&env, &clients, "skew_bound"),
        env.globals[LAW],
        "skew bound",
    );
    assert_eq!(args.len(), 4);
    for (term, name) in args.into_iter().zip(["two", "two", "skew", "ones"]) {
        let id = env.globals[name];
        assert!(clients.contains(&id));
        assert!(
            matches!(term, Term::Const { id: actual, .. } if *actual == id),
            "skew bound must pass {name}"
        );
    }
    eprintln!("skew image [3,7], sides 58 and 60, Gram trace 30; flat sides 20 and 20");
}

/// Durable invariant. MEASURED: three isolated, parsed claims refuse
/// after fresh copies of the same accepted prefix. CLAIMED: the law is not
/// a Nat equality, and neither 58=60 nor 60≤58 holds on the skew input.
/// THE GAP: the two closed controls are finite; no diagnostic or proof
/// form is required for refusal.
#[test]
fn open_equality_and_false_skew_claims_refuse_after_fresh_prefixes() {
    for (name, source) in [
        ("frobenius_twin", OPEN_TWIN),
        ("skew_equal", SKEW_EQUAL),
        ("skew_reversed", SKEW_REVERSED),
    ] {
        let (mut env, _, _) = prefix();
        let ast = parse_decls(source).expect("isolated refusal fixture parses");
        let [SourceDecl::TheoremDecl { name: row, .. }] = ast.as_slice() else {
            panic!("expected one isolated theorem for {name}");
        };
        assert_eq!(row, name);
        let refusal = env.elaborate_file(source).expect_err(name);
        eprintln!("{name} refused (observed diagnostic): {refusal:?}");
    }
}
