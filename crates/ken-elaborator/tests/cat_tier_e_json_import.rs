//! Tier-E Json publication and strict-import controls.


use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::{literate, parser, Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind};
use ken_kernel::{Decl, GlobalId, Term};

include!("support/catalog_private/cat_tier_e_json_import.rs");

/// Promise class: normative compatibility vector.
///
/// MEASURED: the real Ken parser reads Json's module dependency interface and
/// returns exactly the five selective module/name sets, including the checked
/// conjunction and shared proof combinators. CLAIMED: Json adopts its checked providers without an
/// unused addition or ambient residue.
/// THE GAP: AST equality establishes the declared dependency interface but not
/// that each name reaches checked code, which the provider-identity test covers.
#[test]
fn json_selective_import_ledger_is_exact() {
    let extracted = literate::extract_ken_md(&*JSON_SOURCE).expect("Json literate extraction");
    let declarations = parser::parse_decls(&extracted.source).expect("Json source must parse");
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
                panic!("Json dependency imports must all be selective")
            }
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let expected = BTreeMap::from([
        (
            "Core.Logic.Conjunction".to_string(),
            names(&["And", "and_intro"]),
        ),
        ("Core.Logic.Transport".to_string(), names(&["cong", "sym"])),
        (
            "Capability.Parsing.Cursor".to_string(),
            names(&[
                "CursorOps",
                "MkCursorOps",
                "CursorPeekHasRemaining",
                "CursorAdvanceProgress",
                "CursorEndValid",
                "CursorLaws",
            ]),
        ),
        ("Data.Collections.Derived".to_string(), names(&["length"])),
        ("Data.Numeric.Nat.Order".to_string(), names(&["lt_nat"])),
    ]);
    assert_eq!(actual, expected);
}
