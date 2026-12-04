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

include!("support/catalog_private/cat_bytes_keys_closeout.rs");

/// MEASURED: every semantic re-export item is queried through the already
/// loaded BytesKeys module, and the successful set is empty. Relevant imported
/// provider spellings plus an independent would-be local name each reject as
/// exact qualified `UnboundName`. CLAIMED: BytesKeys publishes nothing and does
/// not facade-export its provider. THE GAP: local publications are subsumed by
/// the stronger empty-owned-inventory control; this test exhausts re-exports.
#[test]
fn bytes_keys_loader_visible_inventory_is_empty() {
    let shape = package_shape();
    let (mut env, _) = load(BYTES_KEYS);
    let published = shape
        .exports
        .iter()
        .filter(|surface| {
            let alias = surface.replace("::", "_");
            let source = format!("import {BYTES_KEYS} ({surface} as closeout_{alias})");
            match env.elaborate_file(&source) {
                Ok(_) => true,
                Err(error) => {
                    panic!("declared BytesKeys export {surface} was not loader-visible: {error:?}")
                }
            }
        })
        .cloned()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        published,
        BTreeSet::new(),
        "BytesKeys loader-visible inventory must stay empty"
    );

    for name in [
        "DecEq",
        "uint8_deceq_eq",
        "bytes_deceq_eq",
        "bytes_keys_local_name",
    ] {
        let source = format!("import {BYTES_KEYS} ({name} as closeout_{name})");
        match env.elaborate_file(&source) {
            Err(ElabError::UnboundName { name: rejected, .. }) => {
                assert_eq!(rejected, format!("{BYTES_KEYS}.{name}"));
            }
            Err(other) => {
                panic!("BytesKeys import of {name} failed for the wrong reason: {other:?}")
            }
            Ok(_) => panic!("BytesKeys unexpectedly published {name}"),
        }
    }
}
