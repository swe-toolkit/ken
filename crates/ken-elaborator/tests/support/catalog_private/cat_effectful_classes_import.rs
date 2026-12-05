// Shared test helpers for the in-crate and integration rows.

const EFFECTFUL_CLASSES: &str = "Core.Classes.EffectfulClasses";

const DERIVED: &str = "Data.Collections.Derived";

static EFFECTFUL_CLASSES_KEN_MD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Core/Classes/EffectfulClasses.ken.md"))
        .expect("catalog test fixture must be present")
});

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn extracted_source() -> String {
    ken_elaborator::literate::extract_ken_md(&*EFFECTFUL_CLASSES_KEN_MD)
        .expect("EffectfulClasses literate source must extract")
        .source
}

fn parsed_import_inventory() -> BTreeMap<String, BTreeSet<String>> {
    let declarations = parser::parse_decls(&extracted_source())
        .expect("EffectfulClasses extracted source must parse");
    let mut inventory = BTreeMap::new();
    let mut derived_alias_seen = false;
    for declaration in declarations {
        match declaration.unwrap_pub() {
            Decl::ImportDecl {
                module,
                kind: ImportKind::Selective(items),
                ..
            } => {
                let mut names = BTreeSet::new();
                for item in items {
                    assert_eq!(
                        item.rename, None,
                        "EC's provider closure needs no renamed import"
                    );
                    assert!(
                        names.insert(item.name.clone()),
                        "EC dependency `{module}` repeats import `{}`",
                        item.name
                    );
                }
                assert!(
                    inventory.insert(module.clone(), names).is_none(),
                    "EC repeats dependency module `{module}`"
                );
            }
            Decl::ImportDecl {
                module,
                kind: ImportKind::Aliased(alias),
                ..
            } if module == DERIVED && alias == "DC" => {
                assert!(!derived_alias_seen, "EC repeats its Derived module alias");
                derived_alias_seen = true;
            }
            Decl::ImportDecl { module, .. } => {
                panic!("EC dependency {module} must remain selective or the Derived alias")
            }
            _ => {}
        }
    }
    assert!(
        derived_alias_seen,
        "EC must qualify its Derived.map dependency"
    );
    inventory
}

fn load_effectful_classes() -> (ElabEnv, BTreeSet<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    let ids = env
        .elaborate_module_from_roots(&[catalog_root()], EFFECTFUL_CLASSES)
        .expect("EffectfulClasses must elaborate through the real roots loader")
        .into_iter()
        .collect();
    (env, ids)
}

fn instance_id(env: &ElabEnv, class: &str, head: &str) -> GlobalId {
    let owner = match class {
        "Functor" | "Foldable" => "Core.Classes.LawfulFunctors",
        "Applicative" | "Monad" | "Traversable" => EFFECTFUL_CLASSES,
        other => panic!("unexpected class `{other}`"),
    };
    env.class_env
        .instance_search(&format!("{owner}.{class}"), head)
        .unwrap_or_else(|| panic!("missing instance `{owner}.{class}/{head}`"))
}
