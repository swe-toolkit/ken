//! Tier-D Process.Environment publication and strict-import controls.


use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::{Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind, literate, parser};
use ken_kernel::{Decl, GlobalId, Term};

include!("support/catalog_private/cat_tier_d_process_environment_import.rs");

/// Promise class: normative compatibility vector.
///
/// MEASURED: the real parser finds exactly these selective imports. CLAIMED:
/// Process.Environment depends on byte equality with its laws and on congruence,
/// and on nothing else. THE GAP: an undeclared dependency would not appear in
/// syntax, so checked identity closure is measured separately.
#[test]
fn process_environment_import_ledger_is_exact() {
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
            } => Some((
                module.clone(),
                items
                    .iter()
                    .map(|item| item.name.clone())
                    .collect::<BTreeSet<_>>(),
            )),
            SurfaceDecl::ImportDecl { .. } => {
                panic!("Process.Environment dependency imports must be selective")
            }
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let names = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();
    let expected = BTreeMap::from([
        (
            "Core.Classes.LawfulClasses".to_owned(),
            names(&["IsTrue", "bytes_deceq_eq"]),
        ),
        ("Core.Logic.Transport".to_owned(), names(&["cong"])),
    ]);
    assert_eq!(imports, expected);
}
