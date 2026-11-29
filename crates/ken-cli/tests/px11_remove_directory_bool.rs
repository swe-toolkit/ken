//! Interpreter-only coverage of both Bool representations at remove_directory.

use std::path::Path;
use std::process::{Command, Output};

fn remove_directory(selector: &str, recursive: bool) -> Output {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("d");
    let file = directory.join("child");
    std::fs::create_dir(&directory).unwrap();
    std::fs::write(&file, b"child").unwrap();
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/px11_remove_directory_bool.ken");
    let output = Command::new(env!("CARGO_BIN_EXE_ken"))
        .current_dir(root.path())
        .arg("run")
        .arg(program)
        .args(["--", selector])
        .output()
        .expect("run checked Ken source");
    // The fixture reserves 21 for IOError.NotEmpty, not just any error.
    assert_eq!(
        output.status.code(),
        Some(if recursive { 0 } else { 21 }),
        "{selector}: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if recursive {
        assert!(!directory.exists());
    } else {
        assert_eq!(std::fs::read(file).unwrap(), b"child");
    }
    output
}

#[test]
fn literal_true_removes_nonempty_directory() {
    remove_directory("T", true);
}

#[test]
fn literal_false_refuses_nonempty_directory() {
    remove_directory("F", false);
}

fn assert_computed_matches_literal(literal: &str, computed: &str, recursive: bool) {
    let literal = remove_directory(literal, recursive);
    let computed = remove_directory(computed, recursive);
    assert_eq!(computed.status.code(), literal.status.code());
    assert_eq!(computed.stdout, literal.stdout);
    assert_eq!(computed.stderr, literal.stderr);
}

/// Promise class: durable invariant. MEASURED: a computed True removes the
/// non-empty directory and matches the literal's status and output. CLAIMED:
/// remove_directory accepts a primitive Bool result. THE GAP: one POSIX path.
#[test]
fn computed_true_removes_nonempty_directory() {
    assert_computed_matches_literal("T", "t", true);
}

/// MEASURED: a computed False preserves the child and matches the literal's
/// NotEmpty status and output. This distinguishes decoding the flag's value
/// from merely accepting immediates and treating them all as True.
#[test]
fn computed_false_refuses_nonempty_directory() {
    assert_computed_matches_literal("F", "f", false);
}
