// Shared test helpers for the in-crate and integration rows.

static ARGPARSE_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Application/CommandLine/ArgParse.ken.md"))
        .expect("catalog test fixture must be present")
});

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn schema_imports() -> BTreeSet<String> {
    names(&[
        "SchemaField",
        "MkSchemaField",
        "SchemaOptional",
        "SchemaFlag",
        "SchemaBytes",
        "SchemaRequired",
        "Schema",
        "MkSchema",
        "SchemaFieldCheck",
        "schema_field_presence",
        "schema_fields",
        "SchemaFieldRejected",
        "MkSchemaIssue",
        "SchemaFieldAccepted",
        "SchemaIssue",
        "schema_issue_origin",
        "schema_issue_code",
        "schema_expected_issue_list",
        "schema_observed_issue_list",
        "schema_validate_fields",
        "schema_help",
    ])
}
