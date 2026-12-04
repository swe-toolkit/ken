// Shared test helpers for the in-crate and integration rows.

static ENVIRONMENT_SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Capability/Process/Environment.ken.md"))
        .expect("catalog test fixture must be present")
});
