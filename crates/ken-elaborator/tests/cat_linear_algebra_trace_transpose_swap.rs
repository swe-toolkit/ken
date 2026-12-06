//! Moving the transpose across a trace pairing, spec 65 §33 and Architect AC-0.
//! These inline clients do not execute the separate conformance seed.

use std::{collections::BTreeSet, path::PathBuf};

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, Term};

const MATRIX: &str = "Algorithm.LinearAlgebra.NatMatrix";
const LAW: &str = "Algorithm.LinearAlgebra.NatMatrix.trace_transpose_swap";

const ACCEPTED: &str = r#"import Data.Vector.Vector (Vec, VNil, VCons)

import Algorithm.LinearAlgebra.NatMatrix (matrix_product, transpose, trace, trace_transpose_swap)

theorem trace_swap_open
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) b)) =
  trace_transpose_swap m n a b

theorem trace_swap_zero_rows
      (n : Nat) (a : Vec (Vec Nat n) Zero) (b : Vec (Vec Nat n) Zero)
    : Equal Nat
        (trace Zero (matrix_product Zero n Zero a (transpose Zero n b)))
        (trace n (matrix_product n Zero n (transpose Zero n a) b)) =
  trace_transpose_swap Zero n a b

theorem trace_swap_zero_columns
      (m : Nat) (a : Vec (Vec Nat Zero) m) (b : Vec (Vec Nat Zero) m)
    : Equal Nat
        (trace m (matrix_product m Zero m a (transpose m Zero b)))
        (trace Zero (matrix_product Zero m Zero (transpose m Zero a) b)) =
  trace_transpose_swap m Zero a b

const one : Nat = Suc Zero
const two : Nat = Suc one
const three : Nat = Suc two
const four : Nat = Suc three
const five : Nat = Suc four
const eleven : Nat = Suc (Suc (Suc (Suc (Suc (Suc five)))))

fn vec2 (p : Nat) (q : Nat) : Vec Nat two = VCons Nat one p (VCons Nat Zero q (VNil Nat))

const a : Vec (Vec Nat two) one = VCons (Vec Nat two) Zero (vec2 one two) (VNil (Vec Nat two))
const b : Vec (Vec Nat two) one = VCons (Vec Nat two) Zero (vec2 three four) (VNil (Vec Nat two))

const bt : Vec (Vec Nat one) two = transpose one two b
const at : Vec (Vec Nat one) two = transpose one two a

theorem trace_left_eleven : Equal Nat (trace one (matrix_product one two one a bt)) eleven = Proved

theorem trace_right_eleven : Equal Nat (trace two (matrix_product two one two at b)) eleven = Proved

theorem trace_self_five : Equal Nat (trace two (matrix_product two one two at a)) five = Proved

theorem trace_pairing_closed_compute
    : Equal Nat (trace one (matrix_product one two one a bt)) (trace two (matrix_product two one two at b)) =
  Proved

theorem trace_pairing_closed_law
    : Equal Nat (trace one (matrix_product one two one a bt)) (trace two (matrix_product two one two at b)) =
  trace_transpose_swap one two a b
"#;

const SELF_PAIRING_OPEN: &str = r#"theorem reject_open_self_pairing
      (m : Nat) (n : Nat) (a : Vec (Vec Nat n) m) (b : Vec (Vec Nat n) m)
    : Equal Nat
        (trace m (matrix_product m n m a (transpose m n b)))
        (trace n (matrix_product n m n (transpose m n a) a)) =
  trace_transpose_swap m n a b
"#;

const SELF_PAIRING_CLOSED: &str = r#"theorem reject_closed_self_pairing
    : Equal Nat (trace one (matrix_product one two one a bt)) (trace two (matrix_product two one two at a)) =
  Proved
"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must roots-load: {error:?}"))
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn cites(body: &Term, law: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == law)
        || body.children().into_iter().any(|child| cites(child, law))
}

/// Durable invariant. MEASURED: NatMatrix owns a checked Transparent law;
/// selective imports use it with open arguments, including either zero
/// dimension. Exact trusted identity sets agree before and after the package
/// and clients. The closed value rows check without citing the law.
/// CLAIMED: the pairing law is reusable at all shapes without new trust.
/// THE GAP: provider trust is inherited, and closed values do not prove the
/// generic equality; the checked open law does.
#[test]
fn trace_swap_open_and_zero_dimensions_use_owned_law_without_new_trust() {
    let mut env = ElabEnv::new().expect("compiler base");
    for provider in [
        "Data.Vector.Vector",
        "Data.Numeric.Nat.Arithmetic",
        "Core.Logic.Transport",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    let before = trusted(&env);
    let owned = load(&mut env, MATRIX);
    let after = trusted(&env);
    assert_eq!(before, after, "NatMatrix adds no trusted GlobalId");
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "NatMatrix owns the law");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));

    env.elaborate_file(ACCEPTED)
        .expect("open applications and all closed controls check");
    for (client, uses_law) in [
        ("trace_swap_open", true),
        ("trace_swap_zero_rows", true),
        ("trace_swap_zero_columns", true),
        ("trace_pairing_closed_law", true),
        ("trace_left_eleven", false),
        ("trace_right_eleven", false),
        ("trace_self_five", false),
        ("trace_pairing_closed_compute", false),
    ] {
        let (_, body) = env
            .env
            .transparent_body(env.globals[client])
            .unwrap_or_else(|| panic!("{client} must have a checked body"));
        assert_eq!(cites(&body, law), uses_law, "law citation in {client}");
    }
    let final_trust = trusted(&env);
    assert_eq!(after, final_trust, "the clients add no trusted GlobalId");
    eprintln!(
        "trusted GlobalIds, providers → NatMatrix → clients: {} → {} → {}",
        before.len(),
        after.len(),
        final_trust.len()
    );
}

fn assert_self_pairing_refuses(twin: &str) {
    let mut env = ElabEnv::new().expect("compiler base");
    load(&mut env, MATRIX);
    env.elaborate_file(ACCEPTED)
        .expect("complete fresh accepted prefix checks");

    let parsed = parse_decls(twin).expect("isolated self-pairing twin parses");
    let [SourceDecl::TheoremDecl {
        name, span: claim, ..
    }] = parsed.as_slice()
    else {
        panic!("expected one refused theorem");
    };
    match env.elaborate_file(twin) {
        Err(ElabError::KernelRejected {
            error: ken_kernel::KernelError::TypeMismatch { .. },
            span,
        }) => {
            assert!(claim.start <= span.start && span.start < span.end && span.end <= claim.end);
            eprintln!("{name}: KernelRejected(TypeMismatch) within its own declaration");
        }
        other => panic!("{name} must kernel-refuse the right-hand self-pairing: {other:?}"),
    }
}

/// Durable invariant. MEASURED: the mixed pairing computes to 11 on both
/// sides, but the right-hand self-pairing computes to 5 and Proved refuses
/// the equality in its own declaration after a full accepted prefix.
/// CLAIMED: Proved discriminates these two closed claims.
/// THE GAP: this witness disproves a universal substitution, not every case.
#[test]
fn closed_self_pairing_refuses_by_proved_after_fresh_prefix() {
    assert_self_pairing_refuses(SELF_PAIRING_CLOSED);
}

/// Durable invariant. MEASURED: changing the open RHS from b to a while
/// keeping the law application causes a kernel mismatch in that declaration
/// on a separate fresh accepted prefix. CLAIMED: the checked open law
/// cannot justify that substitution. THE GAP: this pins the application at
/// that goal, not the exact span or diagnostic text.
#[test]
fn open_self_pairing_refuses_by_law_after_fresh_prefix() {
    assert_self_pairing_refuses(SELF_PAIRING_OPEN);
}
