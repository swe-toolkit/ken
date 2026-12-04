//! Resolution reports for real package-owned axioms on the full catalog.

use std::path::PathBuf;

#[path = "support/resolution_report.rs"]
mod report_support;
use report_support::{base, has, invoke, refs};

/// Promise class: durable invariant. Real catalog Axiom roots report through
/// ken check without treating checked package-owned holes as unattributed.
#[test]
fn three_catalog_axiom_roots_check_and_emit_complete_reports() {
    let dir = base("resolution-report-catalog-axioms");
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages");
    for (module, file, axiom) in [
        (
            "Core.Classes.LawfulClasses",
            "Core/Classes/LawfulClasses.ken.md",
            "ord_int_refl",
        ),
        (
            "Data.Binary.BytesPrimitiveContracts",
            "Data/Binary/BytesPrimitiveContracts.ken.md",
            "bytes_concat_list_view",
        ),
        (
            "Data.Text.StringBijection",
            "Data/Text/StringBijection.ken.md",
            "string_to_list_char_retraction",
        ),
    ] {
        let report = dir.join(format!("{module}.json"));
        let output = invoke("check", &root.join(file), &dir, Some(&report));
        assert!(
            output.status.success(),
            "{module}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
        assert_eq!(doc["module"], module);
        assert!(
            has(refs(&doc, axiom), "source-declared", "declaration", axiom),
            "{module}: {axiom}"
        );
    }
}
