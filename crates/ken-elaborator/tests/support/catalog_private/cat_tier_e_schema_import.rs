// Shared test helpers for the in-crate and integration rows.

static SCHEMA_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Application/Input/Schema.ken.md"))
        .expect("catalog test fixture must be present")
});

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}
