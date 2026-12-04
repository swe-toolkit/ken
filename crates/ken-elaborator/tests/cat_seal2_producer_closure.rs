//! SEAL-2: the full catalog glob uses the confinement certificate's discovery.

#[path = "../src/seal2_tests/catalog.rs"]
mod catalog;

use catalog::{catalog_package_files, ALLOWED_SECTIONS};

/// The glob ranges over EVERY catalog package and classifies each Section (an
/// unclassifiable root panics — pinned separately). Not a hardcoded list. (AC-4.)
#[test]
fn catalog_glob_ranges_over_every_package() {
    let packages = catalog_package_files(); // panics on an unclassifiable root
    assert!(
        packages.len() >= 30,
        "the glob must range over the whole catalog, found only {}",
        packages.len()
    );
    for (section, path) in &packages {
        assert!(
            ALLOWED_SECTIONS.contains(&section.as_str()),
            "package {} classified to a non-allowed Section `{section}`",
            path.display()
        );
    }
}
