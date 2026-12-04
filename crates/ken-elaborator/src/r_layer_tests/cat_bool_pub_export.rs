//! CAT class-owner provider-surface acceptance controls.
//!
//! Promise class: durable invariants. The two provider modules expose exactly
//! their authorized loader-visible surfaces while retaining provider identity.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ExportForm};
use ken_kernel::{GlobalId, Term};

include!("../../tests/support/catalog_private/cat_bool_pub_export.rs");

const BYTES_KEYS: &str = "Data.Binary.BytesKeys";

const STRING_KEYS: &str = "Data.Text.StringKeys";

const EMPTY_DEC: &str = "Core.Logic.EmptyDec";

fn canonical_instance(env: &ElabEnv, class: &str, head: &str) -> GlobalId {
    let class_id = env.globals[&format!("{LAWFUL}.{class}")];
    let head_id = env.globals[head];
    let mut instances =
        env.class_env
            .instances
            .iter()
            .filter(|((candidate_class, candidate_head), info)| {
                env.globals.get(candidate_class) == Some(&class_id)
                    && env.globals.get(candidate_head) == Some(&head_id)
                    && info.class_name == *candidate_class
            });
    let (_, instance) = instances
        .next()
        .unwrap_or_else(|| panic!("the loader registry must contain canonical {class} {head}"));
    assert!(
        instances.next().is_none(),
        "the loader registry must contain exactly one canonical {class} {head} dictionary"
    );
    assert_eq!(instance.defining_package, LAWFUL);
    instance.instance_id
}

/// MEASURED: each historical primitive-instance package roots-loads from a fresh
/// built-in environment, and its registry contains exactly one dictionary for
/// every moved `(class, head)` pair, all owned by LawfulClasses. No catalog
/// module is preloaded, so every catalog dependency must arrive through the
/// consumer's declared imports. Loading all three consumers after their provider
/// preserves the same five dictionary identities. CLAIMED: the primitive-head
/// instances were relocated rather than shadowed, and every consumer now reaches
/// only their canonical class-owner definitions. THE GAP: compiler-installed
/// conveniences are deliberately in the fresh base environment; operation
/// behavior and proof fields are covered by their focused acceptance suites.
#[test]
fn primitive_class_owner_instances_are_canonical_across_isolated_consumers() {
    let pairs = [
        ("DecEq", "Bool"),
        ("DecEq", "UInt8"),
        ("DecEq", "Bytes"),
        ("DecEq", "String"),
        ("Ord", "String"),
    ];

    for module in [BYTES_KEYS, STRING_KEYS, EMPTY_DEC] {
        let mut env = ElabEnv::new().expect("base environment");
        env.elaborate_module_from_roots(&[catalog_root()], module)
            .unwrap_or_else(|error| panic!("{module} must isolated-roots-load: {error:?}"));
        for (class, head) in pairs {
            canonical_instance(&env, class, head);
        }
    }

    let mut combined = ElabEnv::new().expect("base environment");
    combined
        .elaborate_module_from_roots(&[catalog_root()], LAWFUL)
        .expect("LawfulClasses must isolated-roots-load");
    let canonical = pairs.map(|(class, head)| canonical_instance(&combined, class, head));
    for module in [BYTES_KEYS, STRING_KEYS, EMPTY_DEC] {
        combined
            .elaborate_module_from_roots(&[catalog_root()], module)
            .unwrap_or_else(|error| {
                panic!("{module} must not redeclare a moved instance: {error:?}")
            });
        assert_eq!(
            pairs.map(|(class, head)| canonical_instance(&combined, class, head)),
            canonical,
            "loading {module} must preserve every canonical class-owner dictionary"
        );
    }
}
