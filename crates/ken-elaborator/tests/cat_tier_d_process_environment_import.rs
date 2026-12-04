//! Tier-D Process.Environment publication and strict-import controls.


use std::collections::BTreeSet;

use ken_elaborator::{Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind, literate, parser};
use ken_kernel::{Decl, GlobalId, Term};

include!("support/catalog_private/cat_tier_d_process_environment_import.rs");

/// Promise class: normative compatibility vector.
///
/// MEASURED: the real parser finds no import declaration. CLAIMED: the D0
/// import ledger is exactly empty. THE GAP: an undeclared dependency would not
/// appear in syntax, so checked identity closure is measured separately.
#[test]
fn process_environment_import_ledger_is_empty() {
    let extracted =
        literate::extract_ken_md(&*ENVIRONMENT_SOURCE).expect("Process.Environment extraction");
    let declarations =
        parser::parse_decls(&extracted.source).expect("Process.Environment source must parse");
    let imports = declarations
        .iter()
        .filter_map(|declaration| match declaration.unwrap_pub() {
            SurfaceDecl::ImportDecl {
                module,
                kind: ImportKind::Selective(items),
                ..
            } => Some((module.clone(), items.len())),
            SurfaceDecl::ImportDecl { .. } => {
                panic!("Process.Environment dependency imports must be selective")
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(imports.is_empty(), "the D0 import ledger is empty");
}
