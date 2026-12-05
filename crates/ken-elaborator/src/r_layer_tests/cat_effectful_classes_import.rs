//! EffectfulClasses standalone-import acceptance controls.
//!
//! Promise class: durable invariants. The real catalog root resolves EC through
//! its exact semantic provider closure. Imported provider identities remain the
//! canonical declarations, EC-local dictionaries remain locally synthesized,
//! imports do not become EC exports, and module resolution erases to the same
//! kernel declarations as the equivalent flat environment.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ImportKind};
use ken_kernel::{Decl as KernelDecl, GlobalId, Term};

include!("../../tests/support/catalog_private/cat_effectful_classes_import.rs");

/// MEASURED: the root loader reports exactly eight EC-owned instance
/// dictionaries, including qualified `Identity` heads, and none appears in the
/// import inventory. CLAIMED: generated dictionaries split cleanly between LF
/// providers and EC-local synthesis. THE GAP: this does not re-prove instance
/// laws; the existing DS-7/DS-8 suites own those behaviors.
#[test]
fn effectful_classes_local_dictionary_inventory_is_exact() {
    let (env, ec_ids) = load_effectful_classes();
    let actual = env
        .class_env
        .instances
        .iter()
        .filter_map(|((class, head), instance)| {
            ec_ids
                .contains(&instance.instance_id)
                .then_some((class.clone(), head.clone()))
        })
        .collect::<BTreeSet<_>>();
    let expected = BTreeSet::from([
        (
            format!("{EFFECTFUL_CLASSES}.Applicative"),
            "List".to_owned(),
        ),
        (
            format!("{EFFECTFUL_CLASSES}.Applicative"),
            "Option".to_owned(),
        ),
        (
            format!("{EFFECTFUL_CLASSES}.Applicative"),
            format!("{EFFECTFUL_CLASSES}.Identity"),
        ),
        (
            "Core.Classes.LawfulFunctors.Functor".to_owned(),
            format!("{EFFECTFUL_CLASSES}.Identity"),
        ),
        (format!("{EFFECTFUL_CLASSES}.Monad"), "List".to_owned()),
        (format!("{EFFECTFUL_CLASSES}.Monad"), "Option".to_owned()),
        (
            format!("{EFFECTFUL_CLASSES}.Traversable"),
            "List".to_owned(),
        ),
        (
            format!("{EFFECTFUL_CLASSES}.Traversable"),
            "Option".to_owned(),
        ),
    ]);
    assert_eq!(
        actual, expected,
        "EC's locally synthesized instances changed"
    );

    let imported = parsed_import_inventory()
        .values()
        .flatten()
        .cloned()
        .collect::<BTreeSet<_>>();
    for local in [
        "Applicative_instance_Identity",
        "Applicative_instance_List",
        "Applicative_instance_Option",
        "Functor_instance_Identity",
        "Monad_instance_List",
        "Monad_instance_Option",
        "Traversable_instance_List",
        "Traversable_instance_Option",
    ] {
        assert!(
            !imported.contains(local),
            "EC-local dictionary `{local}` must not be imported"
        );
    }
}
