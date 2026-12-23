//! `Data.Filesystem.Metadata`: one reader for each field of `FileMetadata`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ken_elaborator::ElabEnv;
use ken_kernel::Term;

const MODULE: &str = "Data.Filesystem.Metadata";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../catalog/packages")
        .canonicalize()
        .expect("catalog packages")
}

/// Durable invariant (spec 38 §1.12): the package has one reader for each
/// field. Each reader's own law says which field it returns, so only the
/// number of readers is left to compare with the record.
///
/// MEASURED: the package's checked names that start with `metadata_`, against
/// the arity of the record's constructor. CLAIMED: a field that the record
/// gains cannot be left without a reader. THE GAP: two readers of one field
/// would hide a missing one; their laws would name the same variable.
#[test]
fn every_field_has_a_reader_and_the_package_adds_no_trust() {
    let mut env = ElabEnv::new().expect("prelude");
    let prelude: BTreeSet<_> = env.globals.keys().cloned().collect();
    let trusted: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_module_from_roots(&[root()], MODULE)
        .expect("the package loads from the catalog root");

    let id = env.prelude_env.runtime_roles.file_metadata;
    let (family, index) = env.env.constructor(id).expect("the record's constructor");
    let mut fields = 0;
    let mut shape = &family.constructors[index].type_;
    while let Term::Pi(_, rest) = shape {
        fields += 1;
        shape = rest;
    }
    let readers: Vec<_> = env
        .globals
        .keys()
        .filter(|name| !prelude.contains(*name))
        .filter(|name| {
            let leaf = name.rsplit('.').next().unwrap_or(name);
            leaf.starts_with("metadata_") && !leaf.contains("::")
        })
        .collect();
    assert_eq!(readers.len(), fields, "{readers:?}");

    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(after, trusted);
}
