//! CAT-ORD-NAT-CANONICAL-OWNER acceptance controls.
//!
//! Promise classes: the identity, ownership, trust, and behavior controls are
//! durable invariants. Pair floor realization and the checked Conjunction
//! import close Compare's former Strict frontier; ownership controls remain
//! on the compatibility loader. These controls use parsed module identities,
//! loader-produced `GlobalId`s, and the class registry. They do not treat
//! repository prose or frozen numeric ids as an oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::modules::PRELUDE_FLOOR_NAMES;
use ken_elaborator::{literate, parser, Decl, ElabEnv, ExportForm};
use ken_kernel::{Decl as KernelDecl, GlobalId, Term};

include!("support/catalog_private/cat_ord_nat_canonical_owner.rs");

const COMPARE: &str = "Core.Logic.Compare";

fn parse_source(path: &Path) -> Vec<Decl> {
    let source = fs::read_to_string(path).expect("catalog source must be readable UTF-8");
    if path.to_string_lossy().ends_with(".ken.md") {
        let extracted = literate::extract_ken_md(&source).expect("literate extraction");
        literate::validate_ken_md_fences(&extracted).expect("valid literate fences");
        parser::parse_decls(&extracted.source).expect("catalog Ken must parse")
    } else {
        parser::parse_decls(&source).expect("catalog Ken must parse")
    }
}

fn canonical_module(root: &Path, path: &Path) -> String {
    let relative = path
        .strip_prefix(root)
        .expect("discovered source must be below the selected catalog root");
    let rendered = relative.to_string_lossy();
    let without_suffix = rendered
        .strip_suffix(".ken.md")
        .or_else(|| rendered.strip_suffix(".ken"))
        .expect("catalog source has a Ken suffix");
    without_suffix.replace(std::path::MAIN_SEPARATOR, ".")
}

fn collect_imports_and_public_targets(
    module: &str,
    decls: &[Decl],
    imports: &mut BTreeSet<String>,
    public_targets: &mut BTreeSet<String>,
    instance_classes: &mut BTreeSet<String>,
) {
    for decl in decls {
        match decl {
            Decl::Pub(inner) => {
                let name = inner.name();
                if !name.is_empty() {
                    public_targets.insert(format!("{module}.{name}"));
                }
            }
            Decl::ImportDecl {
                module: provider, ..
            } => {
                imports.insert(provider.clone());
            }
            Decl::ExportDecl {
                form:
                    ExportForm::Facade {
                        module: provider,
                        items,
                    },
                ..
            } => {
                imports.insert(provider.clone());
                public_targets.extend(items.iter().map(|item| format!("{provider}.{}", item.name)));
            }
            Decl::InstanceDecl { class_name, .. } => {
                instance_classes.insert(class_name.clone());
            }
            Decl::ModuleDecl { decls, .. } => collect_imports_and_public_targets(
                module,
                decls,
                imports,
                public_targets,
                instance_classes,
            ),
            _ => {}
        }
    }
}

#[derive(Debug)]
struct ParsedUnit {
    imports: BTreeSet<String>,
    public_targets: BTreeSet<String>,
    instance_classes: BTreeSet<String>,
}

fn discover_units(root: &Path) -> BTreeMap<String, ParsedUnit> {
    fn walk(root: &Path, dir: &Path, units: &mut BTreeMap<String, ParsedUnit>) {
        for entry in fs::read_dir(dir).expect("read catalog directory") {
            let path = entry.expect("read catalog entry").path();
            if path.is_dir() {
                walk(root, &path, units);
                continue;
            }
            if !path.to_string_lossy().ends_with(".ken")
                && !path.to_string_lossy().ends_with(".ken.md")
            {
                continue;
            }
            let module = canonical_module(root, &path);
            let decls = parse_source(&path);
            let mut imports = BTreeSet::new();
            let mut public_targets = BTreeSet::new();
            let mut instance_classes = BTreeSet::new();
            collect_imports_and_public_targets(
                &module,
                &decls,
                &mut imports,
                &mut public_targets,
                &mut instance_classes,
            );
            assert!(
                units
                    .insert(
                        module,
                        ParsedUnit {
                            imports,
                            public_targets,
                            instance_classes,
                        },
                    )
                    .is_none(),
                "canonical module identities must be unique"
            );
        }
    }

    let mut units = BTreeMap::new();
    walk(root, root, &mut units);
    units
}

/// MEASURED: parsed module identities give LawfulClasses -> Compare directly;
/// Order reaches the unique LawfulClasses Ord provider, the catalog publishes no
/// competing Pair identity, and Strict Compare loads through its checked
/// Conjunction provider without requiring an ambient And. CLAIMED: Pair's
/// floor realization and the explicit Conjunction edge close Compare's former
/// ambient boundary. THE GAP: this one package does not close other consumers;
/// the whole-catalog strict census checks their independent import closures.
#[test]
fn pair_floor_and_conjunction_close_strict_compare_boundary() {
    let root = catalog_root();
    let units = discover_units(&root);
    let ord_providers: BTreeSet<_> = units
        .values()
        .flat_map(|unit| {
            unit.public_targets
                .iter()
                .filter(|target| target.rsplit('.').next() == Some("Ord"))
                .cloned()
        })
        .collect();
    assert_eq!(
        ord_providers,
        BTreeSet::from([format!("{LAWFUL}.Ord")]),
        "the parsed provider inventory must give Ord one canonical identity even when a facade republishes it"
    );
    assert!(
        units[ORDER].imports.contains(LAWFUL)
            || units[ORDER].instance_classes.contains("Ord"),
        "Order must reach its unique LawfulClasses Ord provider explicitly or through its parsed instance subject"
    );
    assert!(units[LAWFUL].imports.contains(COMPARE));
    assert!(units[COMPARE].imports.contains("Core.Logic.Conjunction"));

    let pair_providers: BTreeSet<_> = units
        .values()
        .flat_map(|unit| {
            unit.public_targets
                .iter()
                .filter(|target| target.rsplit('.').next() == Some("Pair"))
                .cloned()
        })
        .collect();
    assert!(
        pair_providers.is_empty(),
        "the floor realization must not create a catalog Pair provider: {pair_providers:?}"
    );
    assert!(PRELUDE_FLOOR_NAMES.contains(&"Pair"));

    let mut strict = ElabEnv::new().expect("base environment");
    let canonical_pair = strict.globals["Pair"];
    let owned = strict
        .elaborate_module_from_roots(&[root], COMPARE)
        .expect("Compare must close through checked Conjunction after Pair's floor realization");
    assert_eq!(strict.globals["Pair"], canonical_pair);
    assert!(
        owned.contains(&strict.globals["Core.Logic.Compare.pair_compare"]),
        "Compare must own its structural comparison"
    );
    for name in ["and", "and_intro"] {
        let provider = strict.globals[&format!("Core.Logic.Conjunction.{name}")];
        assert!(
            matches!(
                strict.env.lookup(provider),
                Some(KernelDecl::Transparent { .. })
            ),
            "{name} must come from the checked Conjunction provider"
        );
    }
}

/// MEASURED: ordinary roots elaborate both real units. CLAIMED: Pair floor
/// realization changes no ownership or behavior on the compatibility surface.
/// THE GAP: this is not Strict closure evidence.
#[test]
fn compatibility_roots_still_build_lawful_classes_and_order() {
    for module in [LAWFUL, ORDER] {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[catalog_root()], module)
            .unwrap_or_else(|error| panic!("{module} compatibility load failed: {error}"));
    }
}

/// MEASURED: direct provider lookup yields one attached-proof GlobalId, while
/// the Order module has no competing attached identity. CLAIMED: the bridge is
/// owned by the canonical `bool_or` provider. THE GAP: a same-shaped proof is
/// not identity evidence; only the loader's resolved registry is used here.
#[test]
fn bool_or_bridge_has_only_the_provider_identity() {
    let env = load_order();
    let provider = format!("{LAWFUL}.bool_or::eq_true_of_or");
    let forbidden = format!("{ORDER}.bool_or::eq_true_of_or");
    let bridge = env.globals[&provider];
    assert!(env.env.transparent_body(bridge).is_some());
    assert!(
        !env.globals.contains_key(&forbidden),
        "Order must not mint a competing bridge identity"
    );
}
