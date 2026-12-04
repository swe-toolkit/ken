//! CAT-MIGRATE-TIER-C-DATA-VALUE BytesKeys closeout controls.
//!
//! Promise class: durable invariants. BytesKeys remains a consumer-only
//! compatibility package whose only direct provider surface is LawfulClasses'
//! canonical `DecEq` class. It owns and publishes no definitions. The broader
//! no-shadowing registry control remains
//! `primitive_class_owner_instances_are_canonical_across_isolated_consumers`
//! in `cat_bool_pub_export`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ExportForm, ImportKind};
use ken_kernel::GlobalId;

include!("../../tests/support/catalog_private/cat_bytes_keys_closeout.rs");

const LAWFUL: &str = "Core.Classes.LawfulClasses";

fn instance_id(env: &ElabEnv, class: &str, head: &str) -> GlobalId {
    env.class_env
        .instance_search(&format!("{LAWFUL}.{class}"), head)
        .unwrap_or_else(|| panic!("{class} {head} must be registered"))
}

fn instance_package(env: &ElabEnv, id: GlobalId) -> &str {
    env.class_env
        .instances
        .values()
        .find(|instance| instance.instance_id == id)
        .unwrap_or_else(|| panic!("instance {id:?} must have registry metadata"))
        .defining_package
        .as_str()
}

/// MEASURED: isolated roots loading returns no entry-unit identity, creates no
/// qualified BytesKeys global, and executes the complete checked-fence set.
/// CLAIMED: BytesKeys is standalone and owns no definitions or dictionaries.
/// THE GAP: none; loader results are the entry unit's complete definition set,
/// while dependency units are tracked independently.
#[test]
fn bytes_keys_owned_inventory_is_empty_and_standalone() {
    let (mut env, owned) = load(BYTES_KEYS);
    assert!(
        owned.is_empty(),
        "BytesKeys must remain consumer-only, but it owns {owned:?}"
    );
    let prefix = format!("{BYTES_KEYS}.");
    assert!(
        env.globals.keys().all(|name| !name.starts_with(&prefix)),
        "BytesKeys must not own a qualified definition identity"
    );
    assert!(
        env.class_env
            .instances
            .values()
            .all(|instance| instance.defining_package != BYTES_KEYS),
        "BytesKeys must not own a class dictionary"
    );
    env.execute_loaded_entry_checked_fences(BYTES_KEYS)
        .expect("BytesKeys Definition and every checked fence must elaborate");
}

/// MEASURED: the parsed semantic import boundary selects exactly one provider
/// identity, LC's `DecEq`; loading through BytesKeys yields the same class and
/// two relevant dictionary IDs as loading LC directly. Import aliases are
/// deliberately ignored because they cannot change provider identity. CLAIMED:
/// BytesKeys's exact direct provider set is `{LawfulClasses.DecEq}`, with the
/// canonical UInt8 and Bytes dictionaries. THE GAP: none; eager dependency
/// loading cannot reveal a selective item set, so the parsed import population
/// is joined to the loader's identity verdict.
#[test]
fn bytes_keys_direct_lawfulclasses_provider_is_exact() {
    let (via_bytes_keys, _) = load(BYTES_KEYS);
    let (direct_lawful, _) = load(LAWFUL);
    let via_class = via_bytes_keys
        .globals
        .get("Core.Classes.LawfulClasses.DecEq")
        .and_then(|id| via_bytes_keys.class_env.class_by_id(*id))
        .expect("BytesKeys must register LC's DecEq class")
        .projection
        .type_id;
    let direct_class = direct_lawful
        .globals
        .get("Core.Classes.LawfulClasses.DecEq")
        .and_then(|id| direct_lawful.class_env.class_by_id(*id))
        .expect("LawfulClasses must register DecEq")
        .projection
        .type_id;
    assert_eq!(
        via_class, direct_class,
        "BytesKeys must retain LawfulClasses' canonical DecEq identity"
    );

    for head in ["UInt8", "Bytes"] {
        let via = instance_id(&via_bytes_keys, "DecEq", head);
        let direct = instance_id(&direct_lawful, "DecEq", head);
        assert_eq!(
            via, direct,
            "BytesKeys must register LC's canonical DecEq {head} dictionary"
        );
        assert_eq!(instance_package(&via_bytes_keys, via), LAWFUL);
    }

    let shape = package_shape();
    assert_eq!(
        shape.providers,
        BTreeSet::from([(LAWFUL.to_owned(), "DecEq".to_owned())]),
        "BytesKeys must select exactly LawfulClasses.DecEq"
    );
    assert_eq!(
        shape.non_import_declarations, 0,
        "BytesKeys must remain a pure selective-import compatibility package"
    );
}
