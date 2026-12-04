//! The language package root is closed under checked imports.

use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::{modules::catalog_module_from_path, ElabEnv};

const LAYER: &str = include_str!("../../../scripts/ci-language-layer.txt");

fn package_sources(path: &Path, out: &mut Vec<PathBuf>) {
    assert!(!path.is_symlink(), "symlink in layer: {}", path.display());
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            package_sources(&entry.unwrap().path(), out);
        }
    } else if path.to_string_lossy().ends_with(".ken.md")
        || path.extension().is_some_and(|ext| ext == "ken")
    {
        out.push(path.to_path_buf());
    }
}

/// Durable invariant. MEASURED: each listed source checks with only listed
/// sources available to the root loader. CLAIMED: the language layer does
/// not import outside itself. GAP: the checkout projection independently
/// checks other observation channels such as compile-time embeddings.
#[test]
fn language_layer_elaborates_every_package_without_catalog_dependencies() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let isolated = tempfile::tempdir().unwrap();
    let isolated_root = isolated.path().join("catalog/packages");
    let mut sources = Vec::new();
    for entry in LAYER.lines() {
        let path = repository.join(entry);
        assert!(path.exists(), "missing language layer entry {entry}");
        package_sources(&path, &mut sources);
    }
    sources.sort_unstable();
    sources.dedup();
    assert!(!sources.is_empty(), "empty language-layer test population");
    for path in &sources {
        let projected = isolated
            .path()
            .join(path.strip_prefix(&repository).unwrap());
        fs::create_dir_all(projected.parent().unwrap()).unwrap();
        fs::copy(path, &projected).unwrap();
    }
    for path in &sources {
        let module = catalog_module_from_path(path)
            .unwrap_or_else(|| panic!("not a catalog module: {}", path.display()));
        ElabEnv::new()
            .unwrap()
            .elaborate_module_from_roots(std::slice::from_ref(&isolated_root), &module.entry)
            .unwrap_or_else(|error| panic!("language layer module {}: {error:?}", module.entry));
    }
    eprintln!("language layer: {} checked sources", sources.len());
}
