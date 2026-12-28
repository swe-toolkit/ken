//! Opt-in CLI observation of the checked identities fixed by elaboration.
//! No source spelling is resolved again here: every reference comes from the
//! route's already-checked kernel declarations.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::{Decl, GlobalId, Term};

use crate::{ElabEnv, ElabError, ElabResult};

#[derive(Clone, Eq, PartialEq, Ord, PartialOrd)]
enum Reference {
    PreSource(Option<String>),
    Imported(String, String),
    Source(String, Option<String>),
}

fn walk(term: &Term, found: &mut BTreeSet<GlobalId>) {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        match term {
            Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                found.insert(*id);
            }
            Term::Elim { fam, .. } => {
                found.insert(*fam);
            }
            _ => {}
        }
        pending.extend(term.children());
    }
}

fn declaration_references(
    env: &ElabEnv,
    id: GlobalId,
    found: &mut BTreeSet<GlobalId>,
) -> Result<(), ElabError> {
    match env.env.lookup(id) {
        Some(Decl::Transparent { ty, body, .. }) => {
            walk(ty, found);
            walk(body, found);
        }
        Some(Decl::Opaque { ty, .. } | Decl::Primitive { ty, .. }) => walk(ty, found),
        Some(Decl::Inductive(ind)) => {
            for param in &ind.params {
                walk(param, found);
            }
            for index in &ind.indices {
                walk(index, found);
            }
            walk(&ind.former_type, found);
            for ctor in &ind.constructors {
                for arg in &ctor.args {
                    walk(arg, found);
                }
                for index in &ctor.target_indices {
                    walk(index, found);
                }
                walk(&ctor.type_, found);
            }
        }
        None => {
            return Err(ElabError::Internal(format!(
                "resolution report: root declaration {id:?} is absent"
            )))
        }
    }
    Ok(())
}

fn ownership(results: &[ElabResult]) -> BTreeMap<GlobalId, String> {
    let mut owned = BTreeMap::new();
    for result in results {
        owned.insert(result.def_id, result.name.clone());
        for id in &result.auxiliary_ids {
            owned.insert(*id, result.name.clone());
        }
        for id in &result.postulate_ids {
            owned.insert(*id, result.name.clone());
        }
    }
    owned
}

/// The declaration of `owned` that `id` belongs to. A constructor belongs to the
/// declaration of its family, which the checked family itself says. Its source
/// spelling was captured with the declaration, never searched for by its identity.
fn owner<'o>(
    env: &ElabEnv,
    owned: &'o BTreeMap<GlobalId, String>,
    id: GlobalId,
) -> Result<Option<(&'o String, Option<String>)>, ElabError> {
    let family = env.env.constructor(id).map(|(family, _)| family.id);
    let Some(name) = family.and_then(|family| owned.get(&family)) else {
        return Ok(owned.get(&id).map(|name| (name, None)));
    };
    let key = env.module_state.source_name_for_report(id).ok_or_else(|| {
        ElabError::Internal(format!(
            "resolution report: constructor {id:?} has no captured name"
        ))
    })?;
    let constructor = key.rsplit('.').next().unwrap_or(key).to_owned();
    Ok(Some((name, Some(constructor))))
}

fn root_name<'a>(name: &'a str, module: Option<&str>) -> &'a str {
    module
        .and_then(|m| name.strip_prefix(m).and_then(|rest| rest.strip_prefix('.')))
        .unwrap_or(name)
}

/// The unit that declares `id`, and the name that the declaration has in it.
fn imported_name(
    env: &ElabEnv,
    imported: &[(&String, BTreeMap<GlobalId, String>)],
    id: GlobalId,
) -> Result<Option<(String, String)>, ElabError> {
    for (unit, owned) in imported {
        if let Some((name, constructor)) = owner(env, owned, id)? {
            let name = root_name(name, Some(unit));
            let name = match constructor {
                Some(constructor) => format!("{name}.{constructor}"),
                None => name.to_owned(),
            };
            return Ok(Some((unit.to_string(), name)));
        }
    }
    Ok(None)
}

fn quoted(s: &str) -> String {
    serde_json::to_string(s).expect("a Rust string is valid JSON text")
}

fn render_ref(reference: Reference) -> String {
    match reference {
        Reference::PreSource(Some(name)) => {
            format!("{{\"class\":\"pre-source\",\"name\":{}}}", quoted(&name))
        }
        Reference::PreSource(None) => "{\"class\":\"pre-source\",\"name\":null}".into(),
        Reference::Imported(module, declaration) => format!(
            "{{\"class\":\"imported\",\"module\":{},\"declaration\":{}}}",
            quoted(&module),
            quoted(&declaration)
        ),
        Reference::Source(declaration, Some(constructor)) => format!(
            "{{\"class\":\"source-declared\",\"declaration\":{},\"constructor\":{}}}",
            quoted(&declaration),
            quoted(&constructor)
        ),
        Reference::Source(declaration, None) => format!(
            "{{\"class\":\"source-declared\",\"declaration\":{}}}",
            quoted(&declaration)
        ),
    }
}

/// A single deterministic newline-terminated JSON document. `results` must be
/// the root's own results, not the transitive import closure; catalog check may
/// additionally pass its entry's checked-fence results. Never mutates `env`.
pub fn resolution_report(
    env: &ElabEnv,
    results: &[ElabResult],
    route: &str,
    module: Option<&str>,
) -> Result<String, ElabError> {
    if !matches!(route, "check" | "run" | "native-build") {
        return Err(ElabError::Internal(
            "resolution report: unknown route".into(),
        ));
    }
    let source = ownership(results);
    let imported: Vec<_> = env
        .module_state
        .loaded_results_for_report()
        .iter()
        .filter(|(unit, _)| Some(unit.as_str()) != module)
        .map(|(unit, declarations)| (unit, ownership(declarations)))
        .collect();
    let mut declarations = Vec::new();
    for result in results {
        let mut ids = BTreeSet::new();
        // A `temporal` declaration has none, and so no references.
        for id in result.admitted_ids() {
            declaration_references(env, id, &mut ids)?;
        }
        let mut refs = BTreeSet::new();
        for id in ids {
            let reference = if let Some(name) = env.prelude_env.pre_source_names.get(&id) {
                Reference::PreSource(
                    env.prelude_env
                        .pre_source_display_names
                        .get(&id)
                        .cloned()
                        .or_else(|| name.clone()),
                )
            } else if let Some((name, constructor)) = owner(env, &source, id)? {
                Reference::Source(root_name(name, module).to_owned(), constructor)
            } else if let Some((unit, name)) = imported_name(env, &imported, id)? {
                Reference::Imported(unit, name)
            } else if env.num_values.contains_key(&id) {
                continue;
            } else {
                return Err(ElabError::Internal(format!(
                    "resolution report: unattributed checked identity {id:?}"
                )));
            };
            refs.insert(reference);
        }
        let refs = refs
            .into_iter()
            .map(render_ref)
            .collect::<Vec<_>>()
            .join(",");
        declarations.push(format!(
            "{{\"declaration\":{},\"references\":[{refs}]}}",
            quoted(root_name(&result.name, module))
        ));
    }
    let module = module.map(quoted).unwrap_or_else(|| "null".into());
    Ok(format!("{{\"schema\":\"ken.resolution/v1\",\"route\":{},\"module\":{module},\"declarations\":[{}]}}\n", quoted(route), declarations.join(",")))
}
