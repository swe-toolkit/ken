// Shared test helpers for the in-crate and integration rows.

const ORDER: &str = "Data.Numeric.Nat.Order";

const LAWFUL: &str = "Core.Classes.LawfulClasses";

fn catalog_root() -> PathBuf {
    std::env::var_os("CAT_ORD_CATALOG_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("catalog/packages")
        })
}

fn load_order() -> ElabEnv {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[catalog_root()], ORDER)
        .unwrap_or_else(|error| {
            panic!(
                "ordinary compatibility roots must build the Order facade; this is not Strict evidence: {error}"
            )
        });
    env
}
