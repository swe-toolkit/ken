//! The modules of a program that are loaded before a compiled library is read
//! (`spec/40-runtime/49-library-artifact-contract.md` section 6).
//!
//! A library that was built from a module of the program must meet the declarations of
//! that module, so the module comes first. One that itself imports a library waits for
//! it.
//!
//! The ordinary load goes through the imports in their order afterwards and finds these
//! modules loaded. Each is loaded here in the setting that it would have there: the
//! unit whose import comes to it first decides which instances it may use.

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use super::saved_module::Program;
use super::{
    admission_boundary, load_unit, select_catalog_roots_v1, unit_imports, InstanceAdmission,
    Sources,
};
use crate::error::Span;
use crate::{ElabEnv, ElabError};

/// What a program reaches through its imports, as far as it can be read.
pub(crate) struct ModulesOfProgram {
    roots: Vec<PathBuf>,
    /// The program itself, if it is a module of the root.
    entry: Option<String>,
    /// The imports of a program that is none.
    imports: Vec<(String, Span)>,
    sources: Sources,
}

impl ModulesOfProgram {
    /// A program that cannot be read has no modules here. The ordinary load says what is
    /// wrong with it, and with a module that cannot be read.
    pub(crate) fn read(roots: &[PathBuf], program: Program<'_>) -> Self {
        let (entry, imports) = match program {
            Program::Unit(entry) => (Some(entry.to_string()), Vec::new()),
            Program::Isolated { text, literate } => {
                let parsed = super::parse_unit_text(text.into(), literate);
                let imports = parsed.map(|parsed| unit_imports(&parsed, None));
                (None, imports.unwrap_or_default())
            }
        };
        Self {
            roots: roots.to_vec(),
            entry,
            imports,
            sources: Sources::read(roots, program),
        }
    }

    /// Loads every module that needs none of the libraries `to_come`.
    pub(crate) fn load(
        &self,
        elab: &mut ElabEnv,
        to_come: &BTreeSet<String>,
    ) -> Result<(), ElabError> {
        if self.roots.is_empty() {
            return Ok(());
        }
        select_catalog_roots_v1(elab, &self.roots, true)?;
        let mut seen = BTreeSet::new();
        let loaded = match &self.entry {
            Some(entry) => self.visit(elab, entry, &Span::zero(), to_come, &mut seen),
            None => self
                .imports
                .iter()
                .try_for_each(|(import, span)| self.visit(elab, import, span, to_come, &mut seen)),
        };
        let packages = std::mem::take(&mut elab.class_env.source_instance_packages);
        elab.module_state.instances_ahead.extend(packages);
        loaded
    }

    fn visit<'s>(
        &'s self,
        elab: &mut ElabEnv,
        module: &'s str,
        span: &Span,
        to_come: &BTreeSet<String>,
        seen: &mut BTreeSet<&'s str>,
    ) -> Result<(), ElabError> {
        if elab.module_state.loaded_units.contains_key(module) {
            reach(elab, module);
            return Ok(());
        }
        let Some(unit) = self.sources.get(module) else {
            return Ok(());
        };
        if to_come.contains(module) || !seen.insert(module) {
            return Ok(());
        }
        let is_entry = self.entry.as_deref() == Some(module);
        if !is_entry && self.is_ready(elab, module, to_come) {
            return load_unit(elab, module, span, false).map(|_| ());
        }
        let boundary = admission_boundary(&unit.parsed.decls)?;
        let header = boundary.as_ref().map(|(header, _)| header);
        let previous = InstanceAdmission::enter(elab, module, header);
        let mut loaded = Ok(());
        for (import, span) in unit_imports(&unit.parsed, Some(module)) {
            // The name of the unit's own table lives as long as the sources.
            let import = unit.imports.iter().find(|name| **name == import);
            if let (Ok(()), Some(import)) = (&loaded, import) {
                loaded = self.visit(elab, import, &span, to_come, seen);
            }
        }
        previous.leave(elab);
        loaded
    }

    /// Whether everything that `module` reaches can be loaded now.
    fn is_ready(&self, elab: &ElabEnv, module: &str, to_come: &BTreeSet<String>) -> bool {
        let mut reached = HashSet::new();
        let mut open = vec![module];
        while let Some(name) = open.pop() {
            if elab.module_state.loaded_units.contains_key(name) || !reached.insert(name) {
                continue;
            }
            match self.sources.get(name) {
                Some(unit) if !to_come.contains(name) => {
                    open.extend(unit.imports.iter().map(String::as_str));
                }
                _ => return false,
            }
        }
        // The entry is loaded as such, after the libraries.
        !self
            .entry
            .iter()
            .any(|entry| reached.contains(entry.as_str()))
    }

    /// The modules that `start` reaches and that are not loaded, `start` among them. An
    /// import of a library, loaded or `to_come`, leads to no source, though the catalog
    /// may have one.
    fn still_to_load<'s>(
        &'s self,
        elab: &ElabEnv,
        start: impl IntoIterator<Item = &'s str>,
        to_come: &[String],
    ) -> HashSet<&'s str> {
        let mut reached = HashSet::new();
        let mut open = start.into_iter().collect::<Vec<_>>();
        while let Some(name) = open.pop() {
            if elab.module_state.loaded_units.contains_key(name) || !reached.insert(name) {
                continue;
            }
            if !to_come.iter().any(|library| library == name) {
                let unit = self.sources.get(name);
                let imports = unit.into_iter().flat_map(|unit| &unit.imports);
                open.extend(imports.map(String::as_str));
            }
        }
        reached
    }

    /// Whether the program loads the source of `module` later, and if so, which of the
    /// libraries `to_come` it waits for.
    pub(crate) fn waits<'l>(
        &self,
        elab: &ElabEnv,
        module: &str,
        to_come: &'l [String],
    ) -> Option<Option<&'l str>> {
        let imports = self.imports.iter().map(|(import, _)| import.as_str());
        let start = imports.chain(self.entry.as_deref());
        let reached = self.still_to_load(elab, start, to_come);
        let module = *reached.get(module)?;
        if to_come.iter().any(|library| library == module) || self.sources.get(module).is_none() {
            return None;
        }
        let reached = self.still_to_load(elab, [module], to_come);
        let mut to_come = to_come.iter().map(String::as_str);
        Some(to_come.find(|library| reached.contains(library)))
    }
}

/// An import comes to a loaded module: from here on its instances count, with those of
/// the modules that it imports, or that it brings if it is a compiled library.
pub(super) fn reach(elab: &mut ElabEnv, module: &str) {
    let state = &mut elab.module_state;
    if state.instances_ahead.is_empty() {
        return;
    }
    let mut seen = HashSet::new();
    let mut open = vec![module];
    while let Some(name) = open.pop() {
        if seen.insert(name) {
            let imports = state.loaded_unit_dependencies.get(name);
            open.extend(imports.into_iter().flatten().map(String::as_str));
            let brought = state.library_providers.get(name);
            open.extend(brought.into_iter().flatten().map(String::as_str));
            if state.instances_ahead.contains(name) {
                let packages = &mut elab.class_env.source_instance_packages;
                packages.insert(name.to_string());
            }
        }
    }
    let packages = &elab.class_env.source_instance_packages;
    state
        .instances_ahead
        .retain(|name| !packages.contains(name));
}
