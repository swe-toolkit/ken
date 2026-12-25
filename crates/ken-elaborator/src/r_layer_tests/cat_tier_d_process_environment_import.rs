//! Tier-D Process.Environment publication and strict-import controls.

#[path = "../../tests/support/catalog_or.rs"]
mod catalog_or;
#[path = "../../tests/support/catalog_publication.rs"]
mod catalog_publication;

use std::collections::BTreeSet;

use ken_elaborator::{Decl as SurfaceDecl, ElabEnv, ElabError, ImportKind, literate, parser};
use ken_kernel::{Decl, GlobalId, Term};

include!("../../tests/support/catalog_private/cat_tier_d_process_environment_import.rs");

const ENVIRONMENT: &str = "Capability.Process.Environment";

const PROVIDERS: [&str; 2] = ["Core.Classes.LawfulClasses", "Core.Logic.Transport"];

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn load_environment() -> (ElabEnv, BTreeSet<GlobalId>, BTreeSet<GlobalId>) {
    let mut env = ElabEnv::new().expect("base environment");
    let mut base_ids = env.globals.values().copied().collect::<BTreeSet<_>>();
    base_ids.extend(env.env.declarations().iter().map(Decl::id));
    for provider in PROVIDERS {
        env.elaborate_module_from_roots(&[catalog_or::catalog_root()], provider)
            .unwrap_or_else(|error| panic!("{provider} must roots-load: {error:?}"));
    }
    let before_trust = env.env.trusted_base();
    let before_classes = env.class_env.class_entries().count();
    let before_instances = env.class_env.instances.len();
    let mut owned = env
        .elaborate_module_from_roots(&[catalog_or::catalog_root()], ENVIRONMENT)
        .expect("Process.Environment must roots-load through its declared providers")
        .into_iter()
        .collect::<BTreeSet<_>>();
    owned.extend(
        env.globals
            .iter()
            .filter(|(name, _)| name.starts_with("Capability.Process.Environment."))
            .map(|(_, identity)| *identity),
    );
    assert_eq!(
        env.env.trusted_base(),
        before_trust,
        "Process.Environment publication must add no trust"
    );
    assert_eq!(
        env.class_env.class_entries().count(),
        before_classes,
        "Process.Environment must not mint a class"
    );
    assert_eq!(
        env.class_env.instances.len(),
        before_instances,
        "Process.Environment must not mint an instance"
    );
    (env, owned, base_ids)
}

fn collect_term_globals(term: &Term, out: &mut BTreeSet<GlobalId>) {
    match term {
        Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
            out.insert(*id);
        }
        Term::Elim { fam, .. } => {
            out.insert(*fam);
        }
        _ => {}
    }
    for child in term.children() {
        collect_term_globals(child, out);
    }
}

fn collect_decl_globals(declaration: &Decl, out: &mut BTreeSet<GlobalId>) {
    match declaration {
        Decl::Transparent { ty, body, .. } => {
            collect_term_globals(ty, out);
            collect_term_globals(body, out);
        }
        Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. } => {
            collect_term_globals(ty, out);
        }
        Decl::Inductive(inductive) => {
            for term in &inductive.params {
                collect_term_globals(term, out);
            }
            for term in &inductive.indices {
                collect_term_globals(term, out);
            }
            collect_term_globals(&inductive.former_type, out);
            for constructor in &inductive.constructors {
                for term in &constructor.args {
                    collect_term_globals(term, out);
                }
                for term in &constructor.target_indices {
                    collect_term_globals(term, out);
                }
                collect_term_globals(&constructor.type_, out);
            }
        }
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: every identity in the checked terms that is neither the module's nor
/// the prelude's belongs to one of the two imported modules. CLAIMED:
/// Process.Environment has no undeclared provider edge. THE GAP: an unused import
/// would not reach checked terms, so parsed imports are measured separately.
#[test]
fn process_environment_checked_provider_ledger_names_its_imports() {
    let (env, owned, base_ids) = load_environment();
    let mut resolved = BTreeSet::new();
    for identity in &owned {
        if let Some(declaration) = env.env.lookup(*identity) {
            collect_decl_globals(declaration, &mut resolved);
        }
    }
    let external = resolved
        .difference(&owned)
        .copied()
        .collect::<BTreeSet<_>>()
        .difference(&base_ids)
        .copied()
        .collect::<BTreeSet<_>>();
    let owner = |identity: &GlobalId| {
        env.globals
            .iter()
            .filter(|(_, known)| *known == identity)
            .find_map(|(name, _)| name.rsplit_once('.'))
            .map(|(module, _)| module.to_owned())
    };
    let owners = external.iter().map(owner).collect::<BTreeSet<_>>();
    assert_eq!(
        owners,
        PROVIDERS.map(|module| Some(module.to_owned())).into(),
        "Process.Environment checked terms must depend only on its imports"
    );
}

/// Promise class: normative compatibility vector.
///
/// MEASURED: loader publication queries return exactly the projection, the
/// look-up and its three laws, and a real external selective import preserves the
/// canonical GlobalId of both functions. CLAIMED: Decoder and the tools can
/// consume the provider without ambient resolution. THE GAP: the exact inventory
/// query covers every sibling whose accidental publication the positive client
/// would not observe.
#[test]
fn process_environment_loader_visible_surface_is_exact_and_usable() {
    let expected = names(&[
        "environment_value",
        "environment_value::first_has_another_name",
        "environment_value::first_has_name",
        "environment_value::no_entries",
        "process_environment",
    ]);
    assert_eq!(
        catalog_publication::published_module_surfaces(
            &*ENVIRONMENT_SOURCE,
            ENVIRONMENT,
            "process_environment",
        ),
        expected
    );
    let (mut env, _, _) = load_environment();
    let canonical = ["process_environment", "environment_value"]
        .map(|name| env.globals[&format!("{ENVIRONMENT}.{name}")]);
    env.elaborate_file(
        "import Capability.Process.Environment \
           (environment_value as cat_tier_d_environment_value, \
             process_environment as cat_tier_d_process_environment_projection) \
         fn cat_tier_d_process_environment_client (name : Bytes) (input : ProcessInput) \
           : Option Bytes = \
           cat_tier_d_environment_value name (cat_tier_d_process_environment_projection input)",
    )
    .expect("the tool-shaped client must import from its real provider");
    let client = env.globals["cat_tier_d_process_environment_client"];
    let declaration = env.env.lookup(client).expect("checked external client");
    let mut referenced = BTreeSet::new();
    collect_decl_globals(declaration, &mut referenced);
    for identity in canonical {
        assert!(
            referenced.contains(&identity),
            "the checked client must retain the provider's canonical identity"
        );
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: the unconsumed replacement rejects through an external import;
/// the exact publication enumerator separately queries the attached proof while
/// roots loading preserves trust, class, and instance populations. CLAIMED:
/// publication changes only the one consumer-required visibility edge. THE GAP:
/// byte preservation of the transparent bodies is a one-shot object audit.
#[test]
fn process_environment_publication_is_visibility_only() {
    let (mut env, _, _) = load_environment();
    match env.elaborate_file(&format!(
        "import {ENVIRONMENT} (replace_process_environment)"
    )) {
        Err(ElabError::UnboundName { name, .. }) => {
            assert_eq!(name, format!("{ENVIRONMENT}.replace_process_environment"));
        }
        other => panic!("replacement helper must stay private, got {other:?}"),
    }
}
