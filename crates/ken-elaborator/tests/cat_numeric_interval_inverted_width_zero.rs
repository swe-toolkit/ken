//! Spec 68 §28 and Architect AC-0/AC-2: inversion forces zero width by value.
//! Promise class: durable invariant. These standalone programs exercise the
//! ruled seed rows without depending on the CV child or running conformance.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{ElabEnv, ElabError};
use ken_kernel::{GlobalId, KernelError, Term};

const RATIONAL: &str = "Data.Numeric.Rational";
const INTERVAL: &str = "Algorithm.Numeric.RationalInterval";
const LAW: &str = "Algorithm.Numeric.RationalInterval.interval_width_inverted";
const HELPER: &str = "Algorithm.Numeric.RationalInterval.rational_leq_sub_zero";
const TOTAL: &str = "Data.Numeric.Rational.rational_leq::total";

const ACCEPTED: &str = r#"import Data.Numeric.Rational (Rational, MkRational, rational_leq, rational_equiv, rational_zero)
import Algorithm.Numeric.RationalInterval (Interval, MkInterval, interval_width, interval_width_inverted)

const one : Rational = MkRational (Suc Zero) Zero
const two : Rational = MkRational (Suc (Suc Zero)) Zero
const three : Rational = MkRational (Suc (Suc (Suc Zero))) Zero

theorem inverted_open (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  interval_width_inverted lo hi

theorem inverted_width_zero : rational_equiv (interval_width (MkInterval three one)) rational_zero = Proved

theorem ordered_width_two : rational_equiv (interval_width (MkInterval one three)) two = Proved
"#;

const R1: &str = r#"theorem inverted_open_refl (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  λinverted. Refl"#;

const R1P: &str = r#"theorem inverted_open_proved (lo : Rational) (hi : Rational)
    : Equal Bool (rational_leq lo hi) False
      → rational_equiv (interval_width (MkInterval lo hi)) rational_zero =
  λinverted. Proved"#;

const R2: &str = r#"theorem ordered_width_zero_claim
    : rational_equiv (interval_width (MkInterval one three)) rational_zero = Proved"#;

const R3: &str = r#"theorem ordered_width_zero_by_law
    : rational_equiv (interval_width (MkInterval one three)) rational_zero =
  interval_width_inverted one three Proved"#;

fn load(env: &mut ElabEnv, module: &str) -> Vec<GlobalId> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    env.elaborate_module_from_roots(&[root], module)
        .unwrap_or_else(|error| panic!("{module} must root-load: {error:?}"))
}

fn provider_env() -> ElabEnv {
    let mut env = ElabEnv::new().expect("fresh compiler base");
    for provider in [
        "Core.Logic.Transport",
        "Core.Logic.Conjunction",
        "Core.Classes.LawfulClasses",
        "Data.Numeric.Nat.Arithmetic",
        "Data.Numeric.Nat.Order",
    ] {
        load(&mut env, provider);
    }
    env
}

fn trusted(env: &ElabEnv) -> BTreeSet<GlobalId> {
    env.env.trusted_base().into_iter().collect()
}

fn interval_env() -> ElabEnv {
    let mut env = provider_env();
    load(&mut env, RATIONAL);
    load(&mut env, INTERVAL);
    env
}

fn check_prefix(env: &mut ElabEnv) {
    env.elaborate_file(ACCEPTED)
        .expect("selective imports, the open client and both closed widths must check");
}

fn fresh_prefix() -> ElabEnv {
    let mut env = interval_env();
    check_prefix(&mut env);
    env
}

fn cites(env: &ElabEnv, checked: GlobalId, dependency: GlobalId) -> bool {
    let (_, body) = env
        .env
        .transparent_body(checked)
        .expect("checked theorem must have a Transparent body");
    let mut pending = vec![&body];
    while let Some(term) = pending.pop() {
        if matches!(term, Term::Const { id, .. } if *id == dependency) {
            return true;
        }
        pending.extend(term.children());
    }
    false
}

/// MEASURED: exact trust sets agree through the two roots-loads, and checked
/// terms cite the named identities. CLAIMED: the public open client can use
/// the owned, checked law without new package trust; both closed widths are
/// independently checkable. THE GAP: provider trust is inherited, and a
/// citation shows the route taken, not that it is the only possible proof.
#[test]
fn inverted_width_owner_and_clients_check_without_new_trust() {
    let mut env = provider_env();
    let before = trusted(&env);
    assert!(!before.is_empty(), "inherited provider trust is nonempty");
    load(&mut env, RATIONAL);
    let after_rational = trusted(&env);
    let owned = load(&mut env, INTERVAL);
    let after_interval = trusted(&env);
    eprintln!(
        "trusted GlobalIds: {} → {} → {}",
        before.len(),
        after_rational.len(),
        after_interval.len()
    );
    assert_eq!(after_rational, before, "Rational adds no trust identities");
    assert_eq!(
        after_interval, before,
        "RationalInterval adds no trust identities"
    );

    let law = env.globals[LAW];
    assert!(owned.contains(&law), "RationalInterval owns the law");
    for dependency in [HELPER, TOTAL] {
        assert!(
            cites(&env, law, env.globals[dependency]),
            "the checked law cites {dependency}"
        );
    }
    check_prefix(&mut env);
    assert!(
        cites(&env, env.globals["inverted_open"], law),
        "the open client cites the exact owner"
    );
    for control in ["inverted_width_zero", "ordered_width_two"] {
        assert!(
            !cites(&env, env.globals[control], law),
            "{control} checks independently of the law"
        );
    }
    assert_eq!(
        trusted(&env),
        after_interval,
        "the client adds no trust identities"
    );
}

/// MEASURED: selective import fails with UnboundName for the helper that the
/// law body cites. CLAIMED: the proof step does not extend the public API.
/// THE GAP: this checks one boundary; the separate roster checks the full API.
#[test]
fn inverted_width_helper_remains_private() {
    let mut env = interval_env();
    match env.elaborate_file("import Algorithm.Numeric.RationalInterval (rational_leq_sub_zero)") {
        Err(ElabError::UnboundName { name, .. }) if name == HELPER => {}
        other => panic!("the private truncation helper must refuse selective import: {other:?}"),
    }
}

fn assert_kernel_mismatch(label: &str, theorem: &str, covers_proof: bool) {
    match fresh_prefix().elaborate_file(theorem) {
        Err(ElabError::KernelRejected {
            error: KernelError::TypeMismatch { .. },
            span,
        }) => {
            assert!(
                span.start < span.end && span.end <= theorem.len(),
                "{label}: mismatch must be within its own theorem: {span:?}"
            );
            if covers_proof {
                let proof = theorem.rfind("Proved").expect("r3 has a premise proof");
                assert!(
                    span.start <= proof && proof + "Proved".len() <= span.end,
                    "{label}: mismatch must enclose the premise proof: {span:?}"
                );
            }
            eprintln!("{label}: KernelRejected(TypeMismatch) at {span:?}");
        }
        other => panic!("{label} must kernel-refuse in its own theorem: {other:?}"),
    }
}

/// MEASURED: four separate accepted prefixes, followed by local refusals.
/// CLAIMED: the open goal is stuck under kernel conversion; [1, 3] is not
/// an instance of the inverted-width law and has width two, not zero.
/// THE GAP: the Refl refusal alone does not show stuckness; r1p and the
/// accepted Proved controls of the same goal shape distinguish conversion.
#[test]
fn inverted_width_refusals_stay_local_to_each_appended_theorem() {
    let refl = R1.rfind("Refl").expect("r1 has a Refl token");
    match fresh_prefix().elaborate_file(R1) {
        Err(ElabError::TypeMismatch { span, .. })
            if span.start == refl && span.end == refl + "Refl".len() =>
        {
            eprintln!("r1: TypeMismatch at the Refl token {span:?}");
        }
        other => panic!("r1 must refuse at its Refl token: {other:?}"),
    }
    assert_kernel_mismatch("r1p", R1P, false);
    assert_kernel_mismatch("r2", R2, false);
    assert_kernel_mismatch("r3", R3, true);
}
