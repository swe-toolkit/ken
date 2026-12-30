//! The declarations of file modules that a library shares with a program
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 2.2, 2.3 and 6).
//!
//! A program that uses a library and imports a type from the catalog itself has one such
//! type and not two. The library says which of the declarations in the types of its
//! exports come from a file module. Where the program, or a library before, has the same
//! declaration of that module, it is used, and none is admitted beside it. The same holds
//! for what another library declares with which this one was built: there its companion's
//! hash is what the library says.
//!
//! The kernel's declarations hold neither the names of a record's fields nor effects, nor
//! which arguments are premises, so two that differ only in these have the same octets.
//! All three are compared here.

use std::collections::{BTreeMap, BTreeSet};

use ken_kernel::GlobalId;

use super::library_effects::{DeclarationTable, DeclaredFact};
use super::library_types::reached_from_types;
use crate::checked_core::StableSymbol;
use crate::saved_export::{
    is_own, library_of, DeclaredNames, ModuleDeclarations, SavedExportError,
};
use crate::ElabEnv;

/// The path of the file module that declares each, by the saved symbol.
pub(super) type ModuleTable = BTreeMap<StableSymbol, String>;

/// The `companion_hash` of each library with which one was built, by the path of its module.
pub(super) type LibraryTable = BTreeMap<String, [u8; 32]>;

/// The entries of the kind `module`.
pub(super) fn stated_modules(declarations: &DeclarationTable) -> ModuleTable {
    let modules = declarations.iter().filter_map(|(symbol, fact)| match fact {
        DeclaredFact::Module(module) => Some((symbol.clone(), module.clone())),
        DeclaredFact::Effects(_) | DeclaredFact::Library(_) | DeclaredFact::Requires(_) => None,
    });
    modules.collect()
}

/// The entries of the kind `library`. The key of each is the library and no declaration.
pub(super) fn stated_libraries(declarations: &DeclarationTable) -> LibraryTable {
    let libraries = declarations.iter().filter_map(|(symbol, fact)| match fact {
        DeclaredFact::Library(hash) => Some((symbol.components.first()?.clone(), *hash)),
        DeclaredFact::Effects(_) | DeclaredFact::Module(_) | DeclaredFact::Requires(_) => None,
    });
    libraries.collect()
}

/// The declarations that may meet others of the same module in a program: what the types
/// of the exports reach, and what each declaration of another library reaches that the
/// exports lead to through their bodies. A program has the latter already, with what they
/// are made of, and a second copy of that would not fit them.
pub(super) fn meeting(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
) -> Result<BTreeMap<StableSymbol, GlobalId>, SavedExportError> {
    let mut meeting = reached_from_types(env, names, exports.iter().copied())?;
    let all = names.reached(&env.env, exports.iter().copied())?;
    let of_libraries = all
        .iter()
        .filter(|(symbol, _)| library_of(symbol).is_some());
    let of_libraries = of_libraries.map(|(_, (id, _))| *id).collect::<Vec<_>>();
    let behind = names.reached(&env.env, of_libraries)?.into_iter();
    meeting.extend(behind.map(|(symbol, (id, _))| (symbol, id)));
    Ok(meeting)
}

/// Of what is [`meeting`], all that a file module declares. `reached` is closed, so what
/// such a declaration reaches is there too.
pub(super) fn library_modules(
    env: &ElabEnv,
    reached: &BTreeMap<StableSymbol, GlobalId>,
) -> ModuleTable {
    let declaring = |(symbol, id): (&StableSymbol, &GlobalId)| {
        let module = env.module_state.declaring_module(*id)?;
        Some((symbol.clone(), module.to_string()))
    };
    let of_library = reached.iter().filter(|(symbol, _)| is_own(symbol));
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
        let Some(id) = reached.get(symbol).filter(|_| is_own(symbol)) else {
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
    for symbol in shared.keys().filter(|symbol| is_own(symbol)) {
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
/// do not hold. The tables have it for what the types of the exports reach. What only
/// another library reaches was compared when that one was read. The export that has the
/// first other one in its type, and why.
pub(super) fn compare_taken(
    env: &ElabEnv,
    names: &DeclaredNames,
    exports: &[GlobalId],
    taken: &BTreeSet<StableSymbol>,
    records: &[(StableSymbol, Vec<String>)],
    declarations: &DeclarationTable,
    present: &ModuleDeclarations,
) -> Result<(), (GlobalId, SavedExportError)> {
    let in_types = reached_from_types(env, names, exports.iter().copied());
    let in_types = in_types.map_err(|error| (exports[0], error))?;
    let records = records.iter().map(|(symbol, fields)| (symbol, fields));
    let records = records.collect::<BTreeMap<_, _>>();
    let mut stated = BTreeMap::<_, Vec<_>>::new();
    for (symbol, fact) in declarations {
        match fact {
            DeclaredFact::Effects(_) | DeclaredFact::Requires(_) => {
                stated.entry(symbol).or_default().push(fact);
            }
            DeclaredFact::Library(_) | DeclaredFact::Module(_) => {}
        }
    }
    for symbol in taken.iter().filter(|symbol| in_types.contains_key(symbol)) {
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
