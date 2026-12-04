//! Shared catalog-root discovery for the SEAL-2 certificate and glob test.

use std::fs;
use std::path::{Path, PathBuf};

/// The controlled top-level catalog Sections (mirrors `catalog_taxonomy.rs`).
/// Any package root outside this set is unclassifiable.
pub const ALLOWED_SECTIONS: [&str; 7] = [
    "Core",
    "Data",
    "Algorithm",
    "Capability",
    "Protocol",
    "Application",
    "Tooling",
];

/// Classify a catalog package's top-level Section, failing loudly (AC-5,
/// source-root axis) on a root outside the controlled allowlist rather than
/// silently covering fewer roots than claimed.
pub fn classify_section(section: &str) -> &'static str {
    ALLOWED_SECTIONS
        .into_iter()
        .find(|allowed| *allowed == section)
        .unwrap_or_else(|| {
            panic!("SEAL-2 catalog glob: package root `{section}` is not an allowed Section")
        })
}

/// The `catalog/packages` directory, relative to this crate.
pub fn catalog_packages_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

/// Every `*.ken.md` package file under `catalog/packages`, each paired with its
/// classified top-level Section (unclassifiable roots fail loudly). Sorted for
/// determinism.
pub fn catalog_package_files() -> Vec<(String, PathBuf)> {
    let root = catalog_packages_dir();
    let mut out = Vec::new();
    collect_ken_md(&root, &root, &mut out);
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

fn collect_ken_md(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).expect("read catalog dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let file_type = entry.file_type().expect("file type");
        if file_type.is_dir() {
            collect_ken_md(root, &path, out);
        } else if path.to_string_lossy().ends_with(".ken.md") {
            // The top-level Section is the first path component under `root`.
            let rel = path.strip_prefix(root).expect("under catalog root");
            let section = rel
                .components()
                .next()
                .expect("package has a Section root")
                .as_os_str()
                .to_string_lossy()
                .into_owned();
            let section = classify_section(&section);
            out.push((section.to_string(), path));
        }
    }
}
