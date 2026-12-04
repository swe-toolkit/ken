use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ken_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_ken"))
}

#[test]
fn strict_frozen_corpus_gate_is_green() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut catalog = Vec::new();
    collect(&repository.join("catalog"), ".ken.md", &mut catalog);
    let mut rosetta = Vec::new();
    collect(&repository.join("examples/rosetta"), ".ken", &mut rosetta);
    catalog.sort();
    rosetta.sort();
    assert!(!catalog.is_empty(), "catalog corpus must not be empty");
    assert!(!rosetta.is_empty(), "Rosetta corpus must not be empty");

    let boundary =
        repository.join("catalog/packages/Tooling/Verification/ProofErasureBoundaryChecker.ken");
    assert!(boundary.is_file());
    let output = Command::new(ken_bin())
        .arg("fmt")
        .arg("--check")
        .args(&catalog)
        .arg(boundary)
        .args(&rosetta)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "frozen corpus is not canonical: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn collect(directory: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, suffix, out);
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
}
