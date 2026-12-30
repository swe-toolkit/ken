//! The declarations of file modules that a library shares with a program
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3 and 6).
//!
//! A program that uses a library and imports a type from the catalog itself has one such
//! type and not two. The library says which of the declarations in the types of its
//! exports come from a file module. Where the program, or a library before, has the same
//! declaration of that module, it is used, and none is admitted beside it.
//!
//! The kernel's declarations hold neither the names of a record's fields nor effects, nor
//! which arguments are premises, so two that differ only in these have the same octets.
//! All three are compared here.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::GlobalId;

use super::library_effects::{DeclarationTable, DeclaredFact};
use super::library_types::reached_from_types;
use crate::checked_core::StableSymbol;
use crate::saved_export::{is_of_prelude, DeclaredNames, ModuleDeclarations, SavedExportError};
use crate::ElabEnv;

/// The path of the file module that declares each, by the saved symbol.
pub(super) type ModuleTable = BTreeMap<StableSymbol, String>;

/// The entries of the kind `module`.
pub(super) fn stated_modules(declarations: &DeclarationTable) -> ModuleTable {
    let modules = declarations.iter().filter_map(|(symbol, fact)| match fact {
        DeclaredFact::Module(module) => Some((symbol.clone(), module.clone())),
        DeclaredFact::Effects(_) | DeclaredFact::Requires(_) => None,
    });
    modules.collect()
}

/// Of what the types of the exports reach, all that a file module declares. `reached` is
/// closed, so what such a declaration reaches is there too.
pub(super) fn library_modules(
    env: &ElabEnv,
    reached: &BTreeMap<StableSymbol, GlobalId>,
) -> ModuleTable {
    let declaring = |(symbol, id): (&StableSymbol, &GlobalId)| {
        let module = env.module_state.declaring_module(*id)?;
        Some((symbol.clone(), module.to_string()))
    };
    let of_library = reached.iter().filter(|(symbol, _)| !is_of_prelude(symbol));
    of_library.filter_map(declaring).collect()
}

/// Step 4 of section 6 for the entries of the kind `module`.
pub(super) fn check_modules(
    env: &ElabEnv,
    names: &DeclaredNames,
    reached: &BTreeMap<StableSymbol, GlobalId>,
    modules: &ModuleTable,
    present: &ModuleDeclarations,
) -> Result<(), String> {
    let refused =
        |symbol: &StableSymbol, reason: &str| Err(format!("declaration table, {symbol}: {reason}"));
    let mut ids = BTreeSet::new();
    for (symbol, module) in modules {
        let Some(id) = reached.get(symbol).filter(|_| !is_of_prelude(symbol)) else {
            return refused(symbol, "it has a module, and no export has it in its type");
        };
        let path = module.split('.').collect::<Vec<_>>();
        let name = symbol.components.get(1..).unwrap_or_default();
        if path.len() >= name.len() || !path.iter().eq(&name[..path.len()]) {
            return refused(
                symbol,
                &format!("it is no declaration of the module {module}"),
            );
        }
        ids.insert(*id);
    }
    let shared = names
        .reached(&env.env, ids)
        .map_err(|error| error.to_string())?;
    for symbol in shared.keys().filter(|symbol| !is_of_prelude(symbol)) {
        if !modules.contains_key(symbol) {
            return refused(
                symbol,
                "a declaration of a module reaches it, and it has no module",
            );
        }
    }
    // The reader took what is there of the same module. What is there under another
    // module would now stand twice.
    for (symbol, module) in modules {
        let Some(there) = present.get(symbol) else {
            continue;
        };
        if there.module != *module {
            let reason = format!(
                "the library has it from the module {module}, and it is here from {}",
                there.module
            );
            return refused(symbol, &reason);
        }
    }
    Ok(())
}

/// The fields of a record that is no class.
pub(super) fn field_names(env: &ElabEnv, id: GlobalId) -> Option<Vec<String>> {
    let fields = env.class_env.projection_by_type_id(id)?;
    let is_class = env.class_env.class_by_id(id).is_some();
    (!is_class).then(|| fields.field_names.to_vec())
}

/// Step 4 for the declarations that stood in the environment already: what their octets
/// do not hold. The export that has the first other one in its type, and why.
pub(super) fn compare_taken(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    taken: &BTreeSet<StableSymbol>,
    records: &[(StableSymbol, Vec<String>)],
    declarations: &DeclarationTable,
    present: &ModuleDeclarations,
) -> Result<(), (GlobalId, SavedExportError)> {
    let records = records.iter().map(|(symbol, fields)| (symbol, fields));
    let records = records.collect::<BTreeMap<_, _>>();
    let mut stated = BTreeMap::<_, Vec<_>>::new();
    for (symbol, fact) in declarations {
        if !matches!(fact, DeclaredFact::Module(_)) {
            stated.entry(symbol).or_default().push(fact);
        }
    }
    for symbol in taken {
        let there = present.get(symbol).expect("what was taken is present");
        let of_library = stated.get(symbol).into_iter().flatten().copied();
        let same = field_names(env, there.id).as_ref() == records.get(symbol).copied()
            && DeclaredFact::of_source(env, there.id)
                .is_ok_and(|facts| facts.iter().eq(of_library));
        if !same {
            let has = |export: &&GlobalId| {
                reached_from_types(env, names, [**export])
                    .is_ok_and(|reached| reached.contains_key(symbol))
            };
            let export = exports.iter().find(has).unwrap_or(&exports[0]);
            return Err((*export, there.differs(symbol)));
        }
    }
    Ok(())
}
