//! LANG-ELAB-NESTED-PATTERN-ARITY-PANIC: a malformed nested constructor
//! pattern, or a written type naming an under-applied family, is a
//! diagnostic from `ken check`, never a panic.
//!
//! The four `arity_*` inputs without a suffix are the settled repros copied
//! from the frame's scratch directory unchanged. `arity_ascription` and
//! `arity_let_annotation` are the Architect's review probes, verbatim, and
//! the `performed_let_annotation` pair is QA's probe pair, verbatim. The
//! others are the frame's AC-3 siblings.
//!
//! MEASURED: each malformed input exits 1, its stderr names the mismatch, and
//! it carries no panic; the well-formed nested matches exit 0 with no output.
//! CLAIMED: the elaborator rejects a constructor sub-pattern count that
//! differs from the constructor's field count wherever the match compiler
//! specializes a nested column, and kind-checks every written signature,
//! `let` annotation and ascription before match compilation reads it. THE
//! GAP: these are rows for one data family (`Triple`) nested under `Result`;
//! other families and nesting depths reach the same checks but are not
//! separately witnessed here. The performed-`let` row pins that site's
//! diagnostic, not a panic: without its check that input still exits 1.
//!
//! Promise class: durable invariant. Exit status, the absence of a panic and
//! the named mismatch hold for every intended extension that keeps the
//! programs ill-formed; no message is pinned beyond the words that name it.

use std::path::Path;
use std::process::{Command, Output};

fn check(name: &str) -> Output {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/lang_elab_nested_pattern_arity_panic")
        .join(name);
    Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("check")
        .arg(&source)
        .output()
        .expect("run ken check")
}

/// Exit 1, no panic, and every `needles` substring in stderr.
fn assert_rejected(name: &str, needles: &[&str]) {
    let output = check(name);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("panicked"),
        "{name}: ken check panicked:\n{stderr}"
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "{name}: expected exit 1:\n{stderr}"
    );
    for needle in needles {
        assert!(
            stderr.contains(needle),
            "{name}: diagnostic lacks {needle:?}:\n{stderr}"
        );
    }
}

const NESTED_ARITY: &str = "sub-pattern(s), but `MkTriple` takes 3 field(s)";
const KIND_MISMATCH: &[&str] = &["error[K0004]", "TypeMismatch"];

// AC-1: both repros panicked at base (exit 101).

#[test]
fn nested_constructor_pattern_with_too_few_subpatterns_is_a_diagnostic() {
    assert_rejected(
        "arity_nested.ken",
        &["constructor pattern `MkTriple` has 1 ", NESTED_ARITY],
    );
}

#[test]
fn under_applied_family_in_a_matched_signature_is_a_diagnostic() {
    assert_rejected("arity_nested_type.ken", KIND_MISMATCH);
}

// AC-2 and the top-level control: the non-nested twins keep today's rejection.

#[test]
fn under_applied_family_without_a_match_keeps_its_kernel_rejection() {
    assert_rejected("arity_type.ken", KIND_MISMATCH);
}

#[test]
fn top_level_constructor_arity_error_keeps_its_rejection() {
    assert_rejected(
        "arity_pattern.ken",
        &["error[E0060]", "constructor arity mismatch"],
    );
}

// AC-3: siblings.

#[test]
fn nested_constructor_pattern_with_too_many_subpatterns_is_a_diagnostic() {
    assert_rejected(
        "arity_nested_too_many.ken",
        &["constructor pattern `MkTriple` has 4 ", NESTED_ARITY],
    );
}

#[test]
fn nested_arity_error_under_ok_is_a_diagnostic() {
    assert_rejected(
        "arity_nested_under_ok.ken",
        &["constructor pattern `MkTriple` has 1 ", NESTED_ARITY],
    );
}

#[test]
fn under_applied_family_in_a_nested_match_return_type_is_a_diagnostic() {
    assert_rejected("arity_nested_return_type.ken", KIND_MISMATCH);
}

// Architect evt_4ev67kgbgy1jm probes A and B: body-level written types reach
// match compilation through their own admissions, not the signature.

#[test]
fn under_applied_family_in_a_scrutinee_ascription_is_a_diagnostic() {
    assert_rejected("arity_ascription.ken", KIND_MISMATCH);
}

#[test]
fn under_applied_family_in_a_let_annotation_is_a_diagnostic() {
    assert_rejected("arity_let_annotation.ken", KIND_MISMATCH);
}

// QA probe pair (evt_46je0ca4tgt74): an effectful `let` takes the performed
// route, whose annotation has its own admission. Without that check the
// action's result type is compared first, giving E0038 instead of K0004.

#[test]
fn under_applied_family_in_a_performed_let_annotation_is_a_kind_diagnostic() {
    assert_rejected("arity_performed_let_annotation.ken", KIND_MISMATCH);
}

#[test]
fn well_formed_performed_let_annotation_checks() {
    assert_checks("performed_let_annotation_well_formed.ken");
}

#[test]
fn well_formed_nested_matches_over_the_same_types_check() {
    assert_checks("nested_well_formed.ken");
}

/// Exit 0 with no output.
fn assert_checks(name: &str) {
    let output = check(name);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{name}: expected exit 0:\n{stderr}"
    );
    assert!(
        output.stdout.is_empty(),
        "{name}: unexpected stdout: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(stderr.is_empty(), "{name}: unexpected stderr:\n{stderr}");
}
