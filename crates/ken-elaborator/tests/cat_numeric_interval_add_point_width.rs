//! Numerical intervals §26: adding a point preserves width without an
//! endpoint-order premise. Multiplying by a point can change width.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::parser::parse_decls;
use ken_elaborator::{Decl as SourceDecl, ElabEnv, ElabError};
use ken_kernel::{Decl, GlobalId, KernelError, Term};

const INTERVAL: &str = "Algorithm.Numeric.RationalInterval";
const LAW: &str = "Algorithm.Numeric.RationalInterval.interval_width_add_point";

const PREFIX: &str = r#"import Data.Numeric.Rational (Rational, MkRational, rational_equiv)

import Algorithm.Numeric.RationalInterval
  (Interval, MkInterval, interval_add, interval_mul, interval_point,
   interval_width, interval_width_add_point)

const one : Rational = MkRational (Suc Zero) Zero

const two : Rational = MkRational (Suc (Suc Zero)) Zero

const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero

const four : Rational = MkRational (Suc (Suc (Suc (Suc Zero)))) Zero
"#;

const OPEN_WIDTH: &str = r#"theorem open_width (lo : Rational) (hi : Rational) (t : Rational)
    : rational_equiv
        (interval_width (interval_add (MkInterval lo hi) (interval_point t)))
        (interval_width (MkInterval lo hi)) =
  "#;
const OPEN_PROOF: &str = "interval_width_add_point (MkInterval lo hi) t";

const MUL_WIDTH_IS_FOUR: &str = r#"theorem mul_width_is_four
  : rational_equiv (interval_width (interval_mul (MkInterval one three) (interval_point two))) four = Proved"#;
const BASE_WIDTH_IS_TWO: &str = r#"theorem base_width_is_two
  : rational_equiv (interval_width (MkInterval one three)) two = Proved"#;
const TWIN_MUL: &str = r#"theorem twin_mul
    : rational_equiv
        (interval_width (interval_mul (MkInterval one three) (interval_point two)))
        (interval_width (MkInterval one three)) =
  interval_width_add_point (MkInterval one three) two"#;

fn loaded_interval() -> (ElabEnv, GlobalId) {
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
    assert!(!before.is_empty(), "the provider baseline is nonempty");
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

fn fresh_prefix() -> (ElabEnv, GlobalId) {
    let (mut env, law) = loaded_interval();
    env.elaborate_file(PREFIX)
        .expect("selective client prefix checks");
    (env, law)
}

fn cites(body: &Term, law: GlobalId) -> bool {
    matches!(body, Term::Const { id, .. } if *id == law)
        || body.children().into_iter().any(|child| cites(child, law))
}

fn assert_kernel_refusal(env: &mut ElabEnv, source: &str, name: &str) {
    let decls = parse_decls(source).expect("isolated claim parses");
    let [SourceDecl::TheoremDecl {
        name: actual,
        span: claim,
        ..
    }] = decls.as_slice()
    else {
        panic!("expected one appended theorem");
    };
    assert_eq!(actual, name);
    match env.elaborate_file(source) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) if claim.start <= span.start && span.start < span.end && span.end <= claim.end => {
            eprintln!("{name}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{name} must kernel-refuse in its own declaration: {other:?}"),
    }
}

/// SOURCE: numerical intervals §26, open endpoints and shift.
/// PROMISE CLASS: durable invariant.
/// MEASURED: exact trusted sets agree through Rational and RationalInterval;
/// the open client cites an owned Transparent law by its checked identity.
/// CLAIMED: the law works without an order premise or added assumptions.
/// THE GAP: provider trust remains; this is not an official seed run.
#[test]
fn open_width_uses_owned_law_without_added_trust() {
    let (mut env, law) = fresh_prefix();
    let declared = env
        .elaborate_file(&format!("{OPEN_WIDTH}{OPEN_PROOF}"))
        .expect("point addition preserves width with lo, hi and t open");
    let client = env.globals["open_width"];
    assert!(declared.contains(&client), "the client declares open_width");
    let Some(Decl::Transparent { body, .. }) = env.env.lookup(client) else {
        panic!("open_width must have a checked body");
    };
    assert!(cites(body, law), "open_width cites the owned law");
}

/// SOURCE: §26 open claim, with the two compute-only terms from AC-0.
/// PROMISE CLASS: durable invariant.
/// MEASURED: Refl and Proved separately refuse at the unchanged open goal.
/// CLAIMED: the open width equality does not hold by conversion alone.
/// THE GAP: these failures do not classify any other proof term.
#[test]
fn open_width_refuses_refl_and_proved() {
    let refl = format!("{OPEN_WIDTH}Refl");
    match fresh_prefix().0.elaborate_file(&refl) {
        Err(ElabError::TypeMismatch { reason, span })
            if reason.contains("not convertible")
                && span.start == OPEN_WIDTH.len()
                && span.end == refl.len() =>
        {
            eprintln!("open_width by Refl: TypeMismatch at {span:?}");
        }
        other => panic!("open_width must refuse at its nonconvertible Refl: {other:?}"),
    }
    assert_kernel_refusal(
        &mut fresh_prefix().0,
        &format!("{OPEN_WIDTH}Proved"),
        "open_width",
    );
}

/// SOURCE: §26 point-multiplication twin; [1, 3] and 2 are fixture values.
/// PROMISE CLASS: durable invariant.
/// MEASURED: both widths check by computation before the twin's own refusal.
/// CLAIMED: the point-addition law cannot prove the false multiplication form.
/// THE GAP: the local diagnostic identifies the declaration, not a subterm.
#[test]
fn point_multiplication_changes_width_and_refuses_the_twin() {
    let (mut env, _) = fresh_prefix();
    env.elaborate_file(MUL_WIDTH_IS_FOUR)
        .expect("multiplying [1, 3] by point 2 gives width 4");
    env.elaborate_file(BASE_WIDTH_IS_TWO)
        .expect("[1, 3] has width 2");
    assert_kernel_refusal(&mut env, TWIN_MUL, "twin_mul");
}

/// SOURCE: §26 subtraction proof helpers.
/// PROMISE CLASS: durable invariant.
/// MEASURED: the owning package checks, but each selective import refuses
/// with the requested name unbound.
/// CLAIMED: these helpers are not public API.
/// THE GAP: the separate exact roster guards unrelated public additions.
#[test]
fn point_width_proof_helpers_are_private() {
    let (mut env, _) = loaded_interval();
    for helper in ["rational_leq_sub_zero", "rational_sub_add_shift"] {
        let source = format!("import {INTERVAL} ({helper})");
        match env.elaborate_file(&source) {
            Err(ElabError::UnboundName { name, span })
                if name == format!("{INTERVAL}.{helper}")
                    && span.start <= "import ".len()
                    && span.end >= source.len() - 1 =>
            {
                eprintln!("{helper}: UnboundName at {span:?}");
            }
            other => panic!("private helper {helper} must refuse its import: {other:?}"),
        }
    }
}
