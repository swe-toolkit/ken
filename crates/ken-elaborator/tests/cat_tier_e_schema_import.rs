//! Tier-E Schema publication and strict-import controls.


use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::{literate, parser, Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind};
use ken_kernel::{Decl, GlobalId, Term};

include!("support/catalog_private/cat_tier_e_schema_import.rs");

/// Promise class: normative compatibility vector.
///
/// MEASURED: the real parser returns exactly five selective module/name
/// sets. CLAIMED: Schema declares every provider dependency and no unused edge.
/// THE GAP: AST equality establishes the module interface; the checked-core
/// identity test separately establishes that every imported name is consumed.
#[test]
fn schema_selective_import_ledger_is_exact() {
    let extracted = literate::extract_ken_md(&*SCHEMA_SOURCE).expect("Schema literate extraction");
    let declarations = parser::parse_decls(&extracted.source).expect("Schema source must parse");
    let actual = declarations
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
                panic!("Schema dependency imports must all be selective")
            }
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let expected = BTreeMap::from([
        (
            "Capability.Formatting.Doc".to_string(),
            names(&["Doc", "Text"]),
        ),
        (
            "Core.Logic.Transport".to_string(),
            names(&["cong", "sym", "trans"]),
        ),
        (
            "Data.Collections.Derived".to_string(),
            names(&["list_append", "nth"]),
        ),
        (
            "Data.Collections.NonEmpty".to_string(),
            names(&[
                "NonEmpty",
                "nonempty_append",
                "nonempty_cons",
                "nonempty_to_list",
            ]),
        ),
        (
            "Data.Sums.Validation".to_string(),
            names(&["Invalid", "Valid", "Validation"]),
        ),
    ]);
    assert_eq!(actual, expected);
}
