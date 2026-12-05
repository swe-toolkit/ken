// Shared test helpers for the in-crate and integration rows.

const BYTES_KEYS: &str = "Data.Binary.BytesKeys";

static BYTES_KEYS_KEN_MD: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../catalog/packages/Data/Binary/BytesKeys.ken.md"))
        .expect("catalog test fixture must be present")
});

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn load(module: &str) -> (ElabEnv, Vec<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    let owned = env
        .elaborate_module_from_roots(&[catalog_root()], module)
        .unwrap_or_else(|error| panic!("{module} must isolated-roots-load: {error:?}"));
    (env, owned)
}

#[derive(Debug)]
struct PackageShape {
    providers: BTreeSet<(String, String)>,
    exports: BTreeSet<String>,
    non_import_declarations: usize,
}

fn package_shape() -> PackageShape {
    let extracted = ken_elaborator::literate::extract_ken_md(&*BYTES_KEYS_KEN_MD)
        .expect("BytesKeys literate source must extract");
    let declarations =
        parser::parse_decls(&extracted.source).expect("BytesKeys extracted source must parse");
    let mut providers = BTreeSet::new();
    let mut exports = BTreeSet::new();
    let mut non_import_declarations = 0;

    for declaration in &declarations {
        match declaration.unwrap_pub() {
            Decl::ImportDecl { module, kind, .. } => match kind {
                ImportKind::Selective(items) => {
                    providers.extend(items.iter().map(|item| (module.clone(), item.name.clone())));
                }
                ImportKind::Qualified | ImportKind::Aliased(_) => {
                    providers.insert((module.clone(), "*".to_owned()));
                }
            },
            Decl::ExportDecl { form, .. } => {
                non_import_declarations += 1;
                let items = match form {
                    ExportForm::Facade { items, .. } | ExportForm::InScope { items } => items,
                };
                exports.extend(
                    items
                        .iter()
                        .map(|item| item.rename.clone().unwrap_or_else(|| item.name.clone())),
                );
            }
            _ => non_import_declarations += 1,
        }
    }

    PackageShape {
        providers,
        exports,
        non_import_declarations,
    }
}
