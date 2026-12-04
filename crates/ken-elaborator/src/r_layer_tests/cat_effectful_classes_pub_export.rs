//! EffectfulClasses Applicative-provider publication controls.
//!
//! Promise class: durable invariants. The real roots loader publishes exactly
//! the four Validation-facing EC providers, preserves their canonical identities
//! and the existing class/instance owner set, retains a private sibling, and
//! adds no trusted authority.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ExportForm};
use ken_kernel::{Decl as KernelDecl, GlobalId, Term};

include!("../../tests/support/catalog_private/cat_effectful_classes_pub_export.rs");

/// MEASURED: roots loading owns exactly the existing three EC class identities
/// and eight EC instance heads; the published Applicative identity is the same
/// class-registry entry mentioned by its three instance dictionaries. CLAIMED:
/// publication mints no second class or instance and retains one canonical EC
/// owner. THE GAP: source-byte preservation is a one-shot differential because
/// a live test must not pin repository text.
#[test]
fn effectful_classes_publication_preserves_class_and_instance_owners() {
    let (env, ec_ids) = load_effectful_classes();
    let owned_classes = env
        .class_env
        .class_entries()
        .filter(|class| ec_ids.contains(&class.projection.type_id))
        .map(|class| {
            (
                class.projection.owner_name.to_owned(),
                class.projection.type_id,
            )
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        owned_classes
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "Core.Classes.EffectfulClasses.Applicative",
            "Core.Classes.EffectfulClasses.Monad",
            "Core.Classes.EffectfulClasses.Traversable",
        ]),
        "EC's owned class population changed"
    );

    let applicative = provider_identity(&env, "Applicative");
    assert_eq!(
        applicative, owned_classes["Core.Classes.EffectfulClasses.Applicative"],
        "the public name and class registry must retain one Applicative identity"
    );
    let owned_instances = env
        .class_env
        .instances
        .iter()
        .filter_map(|((class, head), instance)| {
            ec_ids.contains(&instance.instance_id).then_some((
                class.clone(),
                head.clone(),
                instance.instance_id,
            ))
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        owned_instances
            .iter()
            .map(|(class, head, _)| (class.as_str(), head.as_str()))
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            (
                "Core.Classes.EffectfulClasses.Applicative",
                "Core.Classes.EffectfulClasses.Identity"
            ),
            ("Core.Classes.EffectfulClasses.Applicative", "List"),
            ("Core.Classes.EffectfulClasses.Applicative", "Option"),
            (
                "Core.Classes.LawfulFunctors.Functor",
                "Core.Classes.EffectfulClasses.Identity"
            ),
            ("Core.Classes.EffectfulClasses.Monad", "List"),
            ("Core.Classes.EffectfulClasses.Monad", "Option"),
            ("Core.Classes.EffectfulClasses.Traversable", "List"),
            ("Core.Classes.EffectfulClasses.Traversable", "Option"),
        ]),
        "EC's owned instance population changed"
    );
    let applicative_instances = owned_instances
        .iter()
        .filter(|(class, _, _)| class == "Core.Classes.EffectfulClasses.Applicative")
        .collect::<Vec<_>>();
    assert_eq!(applicative_instances.len(), 3);
    for (_, _, instance) in applicative_instances {
        let ty = match env.env.lookup(*instance) {
            Some(KernelDecl::Transparent { ty, .. }) => ty,
            other => panic!("Applicative instance must be transparent, got {other:?}"),
        };
        assert!(
            term_mentions(ty, applicative),
            "each Applicative dictionary must retain the one EC class identity"
        );
    }
}
