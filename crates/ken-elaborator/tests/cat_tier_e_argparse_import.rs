//! Tier-E ArgParse publication and strict-import controls.


use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::{literate, parser, Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind};
use ken_kernel::{Decl, GlobalId, Term};

include!("support/catalog_private/cat_tier_e_argparse_import.rs");

/// Promise class: normative compatibility vector.
///
/// MEASURED: the real parser returns exactly the eight D0-ledger module/name
/// sets. CLAIMED: ArgParse declares every provider dependency and no unused
/// edge. THE GAP: AST equality establishes the interface; the checked identity
/// test separately establishes the provider closure used by compiled terms.
#[test]
fn argparse_selective_import_ledger_is_exact() {
    let extracted = literate::extract_ken_md(&*ARGPARSE_SOURCE).expect("ArgParse extraction");
    let declarations = parser::parse_decls(&extracted.source).expect("ArgParse source must parse");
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
                panic!("ArgParse dependency imports must all be selective")
            }
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let expected = BTreeMap::from([
        ("Application.Input.Schema".to_owned(), schema_imports()),
        (
            "Capability.Diagnostics.Core".to_owned(),
            names(&[
                "Diagnostic",
                "MkDiagnostic",
                "ArgumentOrigin",
                "MkByteRange",
                "MkDiagnosticCode",
            ]),
        ),
        (
            "Capability.Formatting.Doc".to_owned(),
            names(&["Doc", "Text"]),
        ),
        (
            "Capability.Parsing.Cursor".to_owned(),
            names(&[
                "ArgCursor",
                "ArgLocation",
                "arg_cursor_ops",
                "arg_cursor_start",
                "arg_length",
                "cursor_remaining",
            ]),
        ),
        (
            "Capability.Parsing.Decoder".to_owned(),
            names(&[
                "Decoder",
                "decoder_pure",
                "decoder_bind",
                "decoder_satisfy",
                "DecoderFailed",
                "Decoded",
            ]),
        ),
        (
            "Core.Classes.LawfulClasses".to_owned(),
            names(&["charToInt"]),
        ),
        (
            "Core.Logic.Transport".to_owned(),
            names(&["cong", "sym", "trans"]),
        ),
        (
            "Data.Collections.Derived".to_owned(),
            names(&["list_append", "map"]),
        ),
        (
            "Data.Collections.NonEmpty".to_owned(),
            names(&[
                "NonEmpty",
                "nonempty_append",
                "nonempty_cons",
                "nonempty_map",
                "nonempty_to_list",
                "Semigroup_instance_NonEmpty",
            ]),
        ),
        (
            "Data.Sums.Validation".to_owned(),
            names(&[
                "Invalid",
                "Valid",
                "Validation",
                "validation_ap",
                "validation_map",
            ]),
        ),
    ]);
    assert_eq!(actual, expected);
}
