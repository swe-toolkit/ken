//! Numerical intervals §27: scaling by a point scales truncated width.
//! These are package fixtures, not an official conformance run.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const INTERVAL: &str = "Algorithm.Numeric.RationalInterval";
const LAW: &str = "Algorithm.Numeric.RationalInterval.interval_width_mul_point";

const PREFIX: &str = r#"import Data.Numeric.Rational (Rational, MkRational, rational_equiv, rational_mul, rational_zero)

import Algorithm.Numeric.RationalInterval
  (Interval, MkInterval, interval_add, interval_mul, interval_point,
   interval_width, interval_width_mul_point)

const one : Rational = MkRational (Suc Zero) Zero

const two : Rational = MkRational (Suc (Suc Zero)) Zero

const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero

const four : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero
"#;

const OPEN_WIDTH: &str = r#"theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_mul (MkInterval lo hi) (interval_point t)))
        (rational_mul (interval_width (MkInterval lo hi)) t) =
  "#;
const OPEN_PROOF: &str = "interval_width_mul_point (MkInterval lo hi) t";

const CLOSED_WIDTH: &str = r#"theorem closed_width
    : rational_equiv
        (interval_width (interval_mul (MkInterval one three) (interval_point two)))
        (rational_mul (interval_width (MkInterval one three)) two) =
  interval_width_mul_point (MkInterval one three) two"#;

const CLOSED_VALUES: &str = r#"theorem mul_width_is_four
    : rational_equiv
        (interval_width (interval_mul (MkInterval one three) (interval_point two)))
        four = Proved

theorem add_width_is_two
    : rational_equiv
        (interval_width (interval_add (MkInterval one three) (interval_point two)))
        two = Proved

theorem scaled_width_is_four
    : rational_equiv (rational_mul (interval_width (MkInterval one three)) two) four = Proved

theorem inverted_scaled_width_zero
    : rational_equiv
        (interval_width (interval_mul (MkInterval three one) (interval_point two)))
        rational_zero = Proved

theorem inverted_width_scaled_zero
    : rational_equiv
        (rational_mul (interval_width (MkInterval three one)) two) rational_zero = Proved
"#;

const INVERTED_LAW: &str = r#"theorem inverted_law
    : rational_equiv
        (interval_width (interval_mul (MkInterval three one) (interval_point two)))
        (rational_mul (interval_width (MkInterval three one)) two) =
  interval_width_mul_point (MkInterval three one) two"#;

const WRONG_CLOSED_WIDTH: &str = r#"theorem add_width_is_four
    : rational_equiv
        (interval_width (interval_add (MkInterval one three) (interval_point two)))
        four = Proved"#;

fn load_interval() -> (ElabEnv, GlobalId) {
    let roots = &[PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages")];
    let mut env = ElabEnv::new().expect("fresh compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
        "Core.Logic.Or",
    ] {
        env.elaborate_module_from_roots(roots, provider)
            .unwrap_or_else(|error| panic!("provider {provider} roots-loads: {error:?}"));
    }
    let before: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    assert!(!before.is_empty(), "provider baseline must be nonempty");
    env.elaborate_module_from_roots(roots, "Data.Numeric.Rational")
        .expect("Rational roots-loads");
    let after_rational: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    let owned = env
        .elaborate_module_from_roots(roots, INTERVAL)
        .expect("RationalInterval roots-loads");
    let after_interval: BTreeSet<GlobalId> = env.env.trusted_base().into_iter().collect();
    eprintln!(
        "point-width trusted GlobalIds: {} → {} → {}",
        before.len(),
        after_rational.len(),
        after_interval.len(),
    );
    assert_eq!(after_rational, before, "Rational adds no trust identities");
    assert_eq!(
        after_interval, after_rational,
        "RationalInterval adds no trust identities"
    );
    let law = env.globals[LAW];
    assert!(owned.contains(&law), "RationalInterval owns {LAW}");
    assert!(matches!(
        env.env.lookup(law),
        Some(Decl::Transparent { .. })
    ));
    (env, law)
}

fn fresh_client() -> (ElabEnv, GlobalId) {
    let (mut env, law) = load_interval();
    env.elaborate_file(PREFIX)
        .expect("selective client imports and constants check");
    (env, law)
}

fn cites(body: &Term, id: GlobalId) -> bool {
    matches!(body, Term::Const { id: found, .. } if *found == id)
        || body.children().into_iter().any(|child| cites(child, id))
}

fn expect_refusal(env: &mut ElabEnv, source: &str, label: &str) {
    let error = env
        .elaborate_file(source)
        .expect_err(&format!("{label} must refuse"));
    eprintln!("{label} refused: {error:?}");
}

// The seed promises a kernel type mismatch in each isolated addition claim.
fn expect_addition_mismatch(env: &mut ElabEnv, source: &str, claim_name: &str) {
    let decls = parse_decls(source).expect("the isolated addition claim parses");
    let [SourceDecl::TheoremDecl {
        name, span: claim, ..
    }] = decls.as_slice()
    else {
        panic!("{claim_name}: expected one isolated theorem");
    };
    assert_eq!(name, claim_name);
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if claim.start <= span.start && span.start < span.end && span.end <= claim.end => {
            eprintln!("{claim_name}: kernel type mismatch at {span:?}");
        }
        other => {
            panic!("{claim_name}: expected a kernel type mismatch within {claim:?}, got {other:?}")
        }
    }
}

/// Promise class: durable invariant (§27).
/// The client cites the owned, checked law and the exact inherited trust sets
/// agree at each load point; this does not claim the providers add no trust.
#[test]
fn open_width_cites_the_owned_law_without_added_trust() {
    let (mut env, law) = fresh_client();
    let declared = env
        .elaborate_file(&format!("{OPEN_WIDTH}{OPEN_PROOF}"))
        .expect("open width in lo, hi and t checks through the law");
    let client = env.globals["open_width"];
    assert!(declared.contains(&client));
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(client) else {
        panic!("open_width must have a checked body");
    };
    assert!(cites(body, law), "open_width must cite its width law");
}

/// Promise class: durable invariant (§27).
/// Each substitution changes only the proof of the accepted open goal. The
/// refusals say nothing about other proof terms or any specific diagnostic.
#[test]
fn open_width_refuses_computation_only_proofs() {
    for proof in ["Refl", "Proved"] {
        let (mut env, _) = fresh_client();
        expect_refusal(
            &mut env,
            &format!("{OPEN_WIDTH}{proof}"),
            &format!("open_width by {proof}"),
        );
    }
}

/// Promise class: durable invariant (§27); the numerals are fixture values.
/// Independent computations separate scaled and shifted width before the
/// wrong value is submitted. Inverted width checks on both sides without
/// citing the law, and the law itself also applies to that inverted interval.
#[test]
fn closed_widths_distinguish_scaling_from_shifting() {
    let (mut env, law) = fresh_client();
    let controls = env
        .elaborate_file(CLOSED_VALUES)
        .expect("closed scaled, shifted, and inverted widths compute");
    assert_eq!(controls.len(), 5);
    for id in controls {
        let Some(Decl::Transparent { body, .. }) = env.env.lookup(id) else {
            panic!("each closed value must have a checked body");
        };
        assert!(!cites(body, law), "closed value must be independent");
    }
    env.elaborate_file(INVERTED_LAW)
        .expect("the inverted law instance requires no endpoint-order proof");
    expect_addition_mismatch(&mut env, WRONG_CLOSED_WIDTH, "add_width_is_four");
}

/// Promise class: durable invariant (§27).
/// For each twin only the operation in the goal changes. The accepted
/// product claim controls for fixture shape before a fresh client submits
/// the twin. The closed values explain why the addition claim is false.
#[test]
fn the_width_law_refuses_open_and_closed_addition_twins() {
    let open_width = format!("{OPEN_WIDTH}{OPEN_PROOF}");
    for (claim_name, product) in [
        ("open_width", open_width.as_str()),
        ("closed_width", CLOSED_WIDTH),
    ] {
        fresh_client()
            .0
            .elaborate_file(product)
            .unwrap_or_else(|error| panic!("product control for {claim_name}: {error:?}"));
        let product_call = "(interval_mul ";
        assert_eq!(product.matches(product_call).count(), 1);
        let twin = product.replacen(product_call, "(interval_add ", 1);
        expect_addition_mismatch(&mut fresh_client().0, &twin, claim_name);
    }
}

/// Promise class: durable API boundary (§27).
/// The loaded package checks, but the new helper and its existing private
/// enablers cannot be imported. The exact roster separately guards other names.
#[test]
fn scale_width_proof_helpers_remain_private() {
    let (mut env, _) = load_interval();
    for helper in [
        "rational_sub_mul_scale",
        "rational_leq_sub_zero",
        "rational_distrib_r",
    ] {
        let qualified = format!("{INTERVAL}.{helper}");
        let source = format!("import {INTERVAL} ({helper})");
        match env.elaborate_file(&source) {
            Err(ElabError::UnboundName { name, .. }) if name == qualified => {}
            other => panic!("{helper} must stay private: {other:?}"),
        }
    }
}
