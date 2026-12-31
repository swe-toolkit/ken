//! The instances that a library brings to a program
//! (`spec/40-runtime/49-library-artifact-contract.md` section 2.3).
//!
//! From source an import of a module gives its instances with it. So a library exports,
//! without a request, each instance of its own that its exports lead to: the types of the
//! exports reach its class or the type that it is for. An instance leads to further ones by
//! its class, its type and its premises, so the search goes on until nothing is added.
//!
//! An instance has the visibility of its class. One that a program could not take is left
//! out, and the builder says so: a file that rests on something which nobody proved would
//! make every program refuse the whole library.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::inductive::peel_app;
use ken_kernel::{GlobalId, Term};

use super::library_classes::{instance_name, InstanceHead};
use super::library_effects::{DeclarationTable, DeclaredFact};
use super::library_modules::{LibraryTable, ModuleTable};
use super::library_types::reached_from_types;
use super::native_library::{
    module_of, public_ids, stated_declarations, unnamed, ExportForm, LibraryRoot,
};
use super::{ElaboratedNativeProgramV1, NativeProgramBuildError};
use crate::classes::InstanceHeadKey;
use crate::elab::alias_head_root;
use crate::saved_export::{is_own, write_saved_export, DeclaredNames, SavedExportError};

/// An instance that the library declares itself.
pub(super) struct OwnInstance {
    pub(super) id: GlobalId,
    /// As a program imports it.
    pub(super) name: String,
    class: GlobalId,
    /// The type that it is for, if that is a declaration.
    head: Option<GlobalId>,
    /// Whether its class is.
    pub(super) is_public: bool,
}

/// A public instance that a program finds from source and not with the library, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingInstance {
    pub name: String,
    pub reason: String,
}

/// The instances of the library's own module, by their number.
pub(super) fn own_instances(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
) -> Result<Vec<OwnInstance>, SavedExportError> {
    let env = &library.env;
    let is_here = |id: GlobalId| {
        let is_own = is_own(names.symbol(id)?);
        Ok(is_own && env.module_state.declaring_module(id) == module_of(library))
    };
    let public = public_ids(library)
        .map(|(_, id)| *id)
        .collect::<BTreeSet<_>>();
    let mut found = BTreeMap::new();
    for ((class, key), info) in &env.class_env.instances_by_id {
        let id = info.instance_id;
        if !is_here(id)? {
            continue;
        }
        let head = match key {
            InstanceHeadKey::Global(id) => Some(*id),
            InstanceHeadKey::Parameter(_) | InstanceHeadKey::Structural(_) => None,
        };
        let symbol = names.symbol(id)?;
        let of = env.class_env.class_by_id(*class);
        let of = of.map(|class| class.projection.owner_name);
        let name = instance_name(symbol, of)
            .ok_or_else(|| SavedExportError::Names(format!("{symbol} is no instance's name")))?;
        let instance = OwnInstance {
            id,
            name,
            class: *class,
            head,
            // The class of another module is public there, or no source could name it.
            is_public: !is_here(*class)? || public.contains(class),
        };
        found.insert(id, instance);
    }
    Ok(found.into_values().collect())
}

/// `instance` as an export, or why it is none.
pub(super) fn instance_export(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    instance: &OwnInstance,
) -> Result<LibraryRoot, String> {
    let OwnInstance { id, name, .. } = instance;
    let env = &library.env;
    // A program knows the classes that the library names, and not which one this is of.
    let symbol = names.symbol(*id).map_err(|error| error.to_string())?;
    let classes = env.class_env.class_entries();
    let classes = classes.map(|class| class.projection.owner_name);
    if instance_name(symbol, classes).as_ref() != Some(name) {
        return Err("no program can read its name from its symbol".to_string());
    }
    let saved = write_saved_export(env, *id);
    let saved = saved.map_err(|error| format!("it cannot be saved: {error}"))?;
    // What the table states of it and of what it leads to does not depend on the others.
    let (modules, libraries) = (ModuleTable::new(), LibraryTable::new());
    stated_declarations(library, names, &[*id], &modules, &libraries).map_err(
        |error| match error {
            NativeProgramBuildError::LibraryExport { name, reason } => format!("{name}: {reason}"),
            other => other.to_string(),
        },
    )?;
    Ok(LibraryRoot {
        name: name.clone(),
        id: *id,
        form: ExportForm::Instance,
        saved,
    })
}

/// Adds to `roots`, which are what the build asked for, the instances that they lead to.
pub(super) fn add_instances(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    roots: &mut Vec<LibraryRoot>,
) -> Result<Vec<MissingInstance>, NativeProgramBuildError> {
    let env = &library.env;
    let requested = roots.iter().map(|root| root.id).collect::<Vec<_>>();
    let mut waiting = own_instances(library, names).map_err(unnamed)?;
    waiting.retain(|instance| instance.is_public && !requested.contains(&instance.id));
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    // A program that takes the requested exports has to assume this anyway.
    let assumed = names.assumed(&env.env, requested).map_err(unnamed)?;
    let mut missing = Vec::new();
    loop {
        let exports = roots.iter().map(|root| root.id);
        let reached = reached_from_types(env, names, exports).map_err(unnamed)?;
        let reached = reached.into_values().collect::<BTreeSet<_>>();
        let is_reached = |instance: &OwnInstance| {
            let mut leads = [Some(instance.class), instance.head].into_iter().flatten();
            leads.any(|id| reached.contains(&id))
        };
        let (found, others) = waiting.into_iter().partition::<Vec<_>, _>(is_reached);
        if found.is_empty() {
            return Ok(missing);
        }
        waiting = others;
        for instance in found {
            let unproved = names.assumed(&env.env, [instance.id]).map_err(unnamed)?;
            let export = if let Some(symbol) = unproved.difference(&assumed).next() {
                let assumption = symbol.components.get(1..).unwrap_or_default().join(".");
                // Its number follows, if it is one of several that a declaration makes.
                let assumption = assumption.split('#').next().unwrap_or_default();
                Err(format!("it rests on {assumption}, which nobody proved"))
            } else if roots.iter().any(|root| root.name == instance.name) {
                Err("another export has its name".to_string())
            } else {
                instance_export(library, names, &instance)
            };
            match export {
                Ok(root) => roots.push(root),
                Err(reason) => missing.push(MissingInstance {
                    name: instance.name,
                    reason,
                }),
            }
        }
    }
}

/// The public instances of the library that a program has and that a `where` does not find,
/// though it does from source.
pub(super) fn unfound_instances(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    instances: &[OwnInstance],
    facts: &DeclarationTable,
) -> Result<Vec<MissingInstance>, SavedExportError> {
    let env = &library.env;
    let mut stated = BTreeMap::new();
    for instance in instances {
        let symbol = names.symbol(instance.id)?;
        let entry = facts.iter().find_map(|(of, fact)| match fact {
            DeclaredFact::Instance(entry) if of == symbol => Some(entry),
            _ => None,
        });
        stated.extend(entry.map(|entry| (instance.id, entry)));
    }
    let mut unfound = Vec::new();
    for instance in instances.iter().filter(|instance| instance.is_public) {
        let Some(entry) = stated.get(&instance.id) else {
            continue;
        };
        let info = env.class_env.instance_by_id(instance.id);
        let premises = info.into_iter().flat_map(|info| &info.constraints);
        // Nobody exports an instance of a private class. One that a body holds is brought.
        let mut hidden = premises.filter(|premise| {
            // For a parameter, any instance of the class can be the one.
            let mut head = None;
            if let (Term::Const { id, .. } | Term::IndFormer { id, .. }, _) =
                peel_app(&premise.head_core)
            {
                head = Some(alias_head_root(&env.env, id));
            }
            let mut fitting = instances.iter().filter(|instance| {
                instance.class == premise.class_id
                    && !instance.is_public
                    && (head.is_none() || instance.head == head)
            });
            let is_there = fitting.clone().next().is_some();
            is_there && !fitting.any(|instance| stated.contains_key(&instance.id))
        });
        let reason = if entry.head == InstanceHead::Unstated {
            "its class has no parameter".to_string()
        } else if let Some(premise) = hidden.next() {
            let class = names.symbol(premise.class_id)?.components.last();
            let class = class.map_or("", String::as_str);
            format!("it needs an instance of the class {class}, which is not declared `pub`")
        } else {
            continue;
        };
        unfound.push(MissingInstance {
            name: instance.name.clone(),
            reason,
        });
    }
    Ok(unfound)
}
