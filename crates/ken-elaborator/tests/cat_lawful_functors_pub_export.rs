//! LawfulFunctors provider publication acceptance controls.
//!
//! Promise class: durable invariants. `Core.Classes.LawfulFunctors` exposes
//! exactly the authorized ordinary and attached definitions in EC's
//! signature-closed provider set plus the downstream Semigroup class, while
//! retaining their existing identities and trust posture. Its Bool algebra
//! dictionaries consume the one canonical LawfulClasses conjunction family.

use std::collections::BTreeSet;
use std::path::PathBuf;

use ken_elaborator::{parser, Decl, ElabEnv, ElabError, ExportForm};
use ken_kernel::{convert, convert_type, Context, Decl as KernelDecl, GlobalId, Term};

include!("support/catalog_private/cat_lawful_functors_pub_export.rs");

fn published_module_surfaces() -> BTreeSet<String> {
    let queries = module_publication_queries();
    let mut env = load_lawful_functors();
    if !queries.dependency_imports.is_empty() {
        env.elaborate_file(&queries.dependency_imports)
            .expect("LawfulFunctors dependency imports must resolve for publication probes");
    }
    let mut probe = |query: &PublicationQuery| match env.elaborate_file(&query.source) {
        Ok(_) => true,
        Err(ElabError::UnboundName { name: rejected, .. }) => {
            assert!(
                query.unpublished_names.contains(&rejected),
                "publication query for {} failed at unrelated name {rejected}",
                query.surface
            );
            false
        }
        Err(other) => panic!(
            "loader publication query for {} failed: {other:?}\n{}",
            query.surface, query.source
        ),
    };

    let direct = queries
        .direct
        .into_iter()
        .filter(|query| probe(query))
        .map(|query| query.surface)
        .collect::<BTreeSet<_>>();
    let direct_imports = direct.iter().cloned().collect::<Vec<_>>();
    let attached = queries
        .attached
        .into_iter()
        .enumerate()
        .filter_map(|(query_index, mut query)| {
            let subject = query
                .surface
                .split_once("::")
                .expect("attached surface has a subject")
                .0;
            let (subject_import, declaration) = query
                .source
                .split_once('\n')
                .expect("attached query has a subject import and theorem");
            let mut declaration = declaration.to_owned();
            let mut dependency_imports = Vec::new();
            for (index, dependency) in direct_imports
                .iter()
                .filter(|surface| surface.as_str() != subject)
                .enumerate()
            {
                let alias = format!("ec_closure_export_dependency_{query_index}_{index}");
                let renamed = rename_identifier(&declaration, dependency, &alias);
                if renamed != declaration {
                    dependency_imports.push(format!(
                        "import {LAWFUL_FUNCTORS} ({dependency} as {alias})"
                    ));
                    declaration = renamed;
                }
            }
            dependency_imports.push(subject_import.to_owned());
            dependency_imports.push(declaration);
            query.source = dependency_imports.join("\n");
            probe(&query).then_some(query.surface)
        })
        .collect::<BTreeSet<_>>();

    direct.union(&attached).cloned().collect()
}

fn authorized_surfaces() -> BTreeSet<String> {
    [
        "Foldable",
        "Functor",
        "Monoid",
        "Semigroup",
        "fold_map_step",
        "monoid_mempty",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// MEASURED: every parsed publishable definition and attached proof is queried
/// through the real roots loader, and the successful queries equal a literal
/// authorized set. CLAIMED: LawfulFunctors exposes exactly EC's eligible
/// signature-closed provider surfaces plus the downstream Semigroup class.
/// THE GAP: generated instance dictionaries are not publishable declaration
/// forms and are deliberately outside this provider-surface inventory.
#[test]
fn lawful_functors_loader_visible_inventory_is_exact() {
    assert_eq!(
        published_module_surfaces(),
        authorized_surfaces(),
        "LawfulFunctors must expose exactly the authorized provider inventory"
    );
}

/// Promise class: durable invariant (CAT-3 structural map laws).
/// MEASURED: a roots-loaded clean client imports only Derived's list_append
/// and map, then checks the generic append proof at free types, function,
/// and lists without adding trust. CLAIMED: map preserves append for all
/// inputs through its public attached proof. THE GAP: the same free variables
/// occur on both endpoints and in the proof call, with no closed fixtures.
#[test]
fn derived_map_append_is_publicly_instantiable_without_new_trust() {
    let mut env = ElabEnv::new().expect("clean Derived client environment");
    env.elaborate_module_from_roots(&[catalog_root()], DERIVED)
        .expect("Derived must load through the real roots loader");
    let before = env.env.trusted_base().into_iter().collect::<BTreeSet<_>>();
    env.elaborate_file(
        r#"
        import Data.Collections.Derived (list_append, map)

        theorem client_map_append
            (a : Type) (b : Type) (f : a → b) (xs : List a) (ys : List a)
            : Equal
                (List b)
                (map a b f (list_append a xs ys))
                (list_append b (map a b f xs) (map a b f ys)) =
          (proof append for map) a b f xs ys
        "#,
    )
    .expect("a public generic map-append proof must check without another import");
    assert_eq!(
        env.env.trusted_base().into_iter().collect::<BTreeSet<_>>(),
        before,
        "using the public map-append proof must not add trust"
    );
}
