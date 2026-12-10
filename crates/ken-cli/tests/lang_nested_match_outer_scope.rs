//! Spec 34, dependent match: the arm's motive may capture outer parameters.
//!
//! MEASURED: `ken check` accepts the JsonText theorem with `k` before `doc`,
//! with `k` after `doc`, and with `doc` alone. CLAIMED: the TextArray arm
//! checks with the real outer telescope. THE GAP: these are kernel admission
//! witnesses for one nested field (`List JsonText`), not execution or coverage
//! of other nested shapes.
//!
//! Each fixture declares the same Octet and JsonText constructor signatures
//! locally so the test can run after the language CI projection strips the
//! serialization catalog. The functions and theorem from the repro are unchanged.

use std::path::Path;
use std::process::Command;

fn check_fixture(name: &str) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/lang_nested_match_outer_scope")
        .join(name);
    let checked = Command::new(env!("CARGO_BIN_EXE_ken"))
        .arg("check")
        .arg(&source)
        .output()
        .expect("run ken check");
    assert_eq!(
        checked.status.code(),
        Some(0),
        "{}: {}",
        source.display(),
        String::from_utf8_lossy(&checked.stderr),
    );
}

#[test]
fn nested_dependent_match_captures_parameter_before_scrutinee() {
    check_fixture("k_before_doc.ken");
}

#[test]
fn nested_dependent_match_captures_parameter_after_scrutinee() {
    check_fixture("k_after_doc.ken");
}

#[test]
fn nested_dependent_match_checks_with_scrutinee_parameter_alone() {
    check_fixture("doc_only.ken");
}
