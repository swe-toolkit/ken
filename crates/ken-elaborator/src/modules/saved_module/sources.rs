//! The sources of a program, read before anything is checked, and the run that
//! uses saved modules for them (`LANG-CHECK-LOADS-SAVED-MODULES`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use sha2::{Digest, Sha256};

use super::needed::needed;
use super::SavedModules;
use crate::elab::ElabResult;
use crate::error::Span;
use crate::literate::KenMdExtraction;
use crate::modules::{parse_unit_text, read_unit_text, source_path, unit_imports, ParsedUnit};
use crate::{ElabEnv, ElabError};

/// What a saved module was made from: the module's dotted path, whether it is a
/// literate file, its source, and the path and key of each import in order. So a
/// change of any module that it reaches gives it another key. The compiler has no
/// part in it, because each compiler has a folder of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleKey([u8; 32]);

impl ModuleKey {
    pub fn hex(&self) -> String {
        self.0.iter().map(|octet| format!("{octet:02x}")).collect()
    }

    fn of(module: &str, literate: bool, text: &str, imports: &[(&str, ModuleKey)]) -> Self {
        let mut hash = Sha256::new();
        let mut part = |octets: &[u8]| {
            hash.update((octets.len() as u64).to_be_bytes());
            hash.update(octets);
        };
        part(module.as_bytes());
        part(&[u8::from(literate)]);
        part(text.as_bytes());
        for (import, key) in imports {
            part(import.as_bytes());
            part(&key.0);
        }
        Self(hash.finalize().into())
    }

    /// A file holds its key, a digest of everything else, and the module.
    pub fn seal(&self, octets: &[u8]) -> Vec<u8> {
        [&self.0, &self.digest(octets)[..], octets].concat()
    }

    /// The module in a file, if the file is the one of this key and undamaged.
    pub fn open(&self, file: &[u8]) -> Option<Vec<u8>> {
        let (key, rest) = file.split_at_checked(32)?;
        let (digest, octets) = rest.split_at_checked(32)?;
        (key == self.0 && digest == self.digest(octets)).then(|| octets.into())
    }

    fn digest(&self, octets: &[u8]) -> [u8; 32] {
        let hash = Sha256::new_with_prefix(self.0);
        hash.chain_update(octets).finalize().into()
    }
}

/// The program that is checked.
#[derive(Clone, Copy, Debug)]
pub enum Program<'p> {
    /// A text that belongs to no root.
    Isolated { text: &'p str, literate: bool },
    /// A module of the root.
    Unit(&'p str),
}

pub(in crate::modules) struct SourceUnit {
    pub(in crate::modules) path: PathBuf,
    pub(in crate::modules) parsed: Arc<ParsedUnit>,
    text: String,
    pub(in crate::modules) imports: Vec<String>,
    key: Option<ModuleKey>,
}

/// Every module that a program reaches, as far as it can be read. A module that
/// cannot be read or parsed is not here, and one that reaches it has no key: the
/// run says what is wrong.
#[derive(Default)]
pub struct Sources {
    units: BTreeMap<String, SourceUnit>,
    program: Vec<String>,
    has_libraries: bool,
}

impl Sources {
    pub fn read(roots: &[PathBuf], program: Program<'_>) -> Self {
        let mut sources = Self::default();
        let [root] = roots else {
            return sources;
        };
        let mut active = Vec::new();
        match program {
            Program::Unit(entry) => {
                sources.unit(root, entry, &mut active);
                if let Some(unit) = sources.units.get(entry) {
                    sources.program = texts(&unit.text, unit.parsed.literate.as_ref());
                }
            }
            Program::Isolated { text, literate } => {
                if let Ok(parsed) = parse_unit_text(text.into(), literate) {
                    for (import, _) in unit_imports(&parsed, None) {
                        sources.unit(root, &import, &mut active);
                    }
                    sources.program = texts(text, parsed.literate.as_ref());
                }
            }
        }
        sources
    }

    /// Read a module and what it imports. The answer is its key.
    fn unit(&mut self, root: &Path, module: &str, active: &mut Vec<String>) -> Option<ModuleKey> {
        if let Some(unit) = self.units.get(module) {
            return unit.key;
        }
        if active.iter().any(|name| name == module) {
            return None;
        }
        let path = source_path(root, module, &Span::zero()).ok()?;
        let text = read_unit_text(&path, &Span::zero()).ok()?;
        let literate = path.to_string_lossy().ends_with(".ken.md");
        let parsed = parse_unit_text(text.clone(), literate).ok()?;
        let imports = unit_imports(&parsed, Some(module));
        let imports: Vec<String> = imports.into_iter().map(|(import, _)| import).collect();
        active.push(module.into());
        let keys: Vec<Option<ModuleKey>> = imports
            .iter()
            .map(|import| self.unit(root, import, active))
            .collect();
        active.pop();
        let keys = imports.iter().map(String::as_str).zip(keys);
        let keys: Option<Vec<_>> = keys.map(|(import, key)| Some((import, key?))).collect();
        let key = keys.map(|keys| ModuleKey::of(module, literate, &text, &keys));
        let unit = SourceUnit {
            path,
            parsed: Arc::new(parsed),
            text,
            imports,
            key,
        };
        self.units.insert(module.into(), unit);
        key
    }

    /// The program is built with compiled libraries, each of which stands in the place of
    /// one of these `modules`. What a library gives is in no key, so neither these
    /// modules nor one that reaches them has a key here.
    pub fn with_libraries<'m>(mut self, modules: impl Iterator<Item = &'m str>) -> Self {
        let libraries: BTreeSet<&str> = modules.collect();
        self.has_libraries = !libraries.is_empty();
        let of_library = |module: &&String| {
            libraries.contains(module.as_str()) || !self.reached(module).is_disjoint(&libraries)
        };
        let others: Vec<String> = self.units.keys().filter(of_library).cloned().collect();
        for module in others {
            self.units.entry(module).and_modify(|unit| unit.key = None);
        }
        self
    }

    /// The modules that can have a file, with their keys.
    pub fn keys(&self) -> BTreeMap<String, ModuleKey> {
        let units = self.units.iter();
        units
            .filter_map(|(module, unit)| Some((module.clone(), unit.key?)))
            .collect()
    }

    pub(in crate::modules) fn get(&self, module: &str) -> Option<&SourceUnit> {
        self.units.get(module)
    }

    pub(super) fn modules(&self) -> impl Iterator<Item = &str> {
        self.units.keys().map(String::as_str)
    }

    /// Every module that `module` imports, directly or not, in the order of their
    /// paths.
    pub(super) fn reached(&self, module: &str) -> BTreeSet<&str> {
        let imports = |module: &str| self.units.get(module).into_iter().flat_map(|u| &u.imports);
        let mut reached = BTreeSet::new();
        let mut pending: Vec<&str> = imports(module).map(String::as_str).collect();
        while let Some(module) = pending.pop() {
            if reached.insert(module) {
                pending.extend(imports(module).map(String::as_str));
            }
        }
        reached
    }

    /// The texts that a run checks from source when it has `files`.
    pub(super) fn texts_without(&self, files: &BTreeMap<String, Vec<u8>>) -> Vec<&str> {
        let from_source = self.units.iter();
        let from_source = from_source.filter(|(module, _)| !files.contains_key(*module));
        let from_source = from_source.map(|(_, unit)| match &unit.parsed.literate {
            Some((_, extracted)) => extracted.source.as_str(),
            None => unit.text.as_str(),
        });
        from_source
            .chain(self.program.iter().map(String::as_str))
            .collect()
    }
}

/// The Ken text of a program and of the fences that are checked with it.
fn texts(text: &str, literate: Option<&(String, KenMdExtraction)>) -> Vec<String> {
    let Some((_, extracted)) = literate else {
        return vec![text.into()];
    };
    let fences = extracted
        .reject_ranges
        .iter()
        .chain(&extracted.example_ranges);
    let fences = fences.filter_map(|range| text.get(range.clone()));
    let fences = fences.map(Into::into);
    std::iter::once(extracted.source.clone())
        .chain(fences)
        .collect()
}

/// What a run admits of the saved modules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// What the program needs.
    Needed,
    /// Every declaration.
    Whole,
    /// Nothing: every module is checked from source.
    Source,
}

/// A checked program. Its environment holds the saved modules of the last run.
pub struct SavedRun<T = Vec<ElabResult>, E = ElabError> {
    pub elab: ElabEnv,
    pub results: Result<T, E>,
    /// The runs that were made. The last one gave the answer.
    pub ways: Vec<Way>,
}

/// Check a program with the saved modules `files`, by the path of the module.
/// `check` elaborates it in the environment that it is given, and does all else that
/// asks this environment something.
///
/// The answer is the one that a run from source gives:
/// - A run that admits only what is needed counts if the program is accepted and
///   the environment was not asked about anything left out. Otherwise the run is
///   repeated with every declaration.
/// - A program with compiled libraries gets every declaration at once. A library is
///   compared with the declarations that are there of the modules that it was built
///   with. One that was left out would not be compared, and the environment is not
///   asked about it.
/// - If the loader refuses a file, no file is used.
///
/// An error of this function is one of the prelude.
pub fn check_with_saved_modules<T, E>(
    sources: Sources,
    mut files: BTreeMap<String, Vec<u8>>,
    check: impl Fn(&mut ElabEnv) -> Result<T, E>,
) -> Result<SavedRun<T, E>, ElabError> {
    files.retain(|module, _| sources.get(module).is_some());
    let sources = Arc::new(sources);
    let mut ways = Vec::new();
    let mut way = match files.is_empty() {
        true => Way::Source,
        false if sources.has_libraries => Way::Whole,
        false => Way::Needed,
    };
    loop {
        let mut elab = ElabEnv::new()?;
        let mut saved = SavedModules {
            sources: Some(sources.clone()),
            ..SavedModules::default()
        };
        if way == Way::Needed {
            match needed(elab.module_state.prelude_numbers, &sources, &files) {
                Ok(needed) => saved.needed = Some(needed),
                Err(_) => way = Way::Source,
            }
        }
        if way != Way::Source {
            saved.files = files.clone();
        }
        elab.module_state.saved_modules = Some(saved);
        ways.push(way);
        let results = check(&mut elab);
        let refused = |saved: &SavedModules| !saved.refused.is_empty();
        let left_out = |saved: &SavedModules| saved.left_out > 0;
        let saved = &elab.module_state.saved_modules;
        way = match way {
            _ if saved.as_ref().is_some_and(refused) => Way::Source,
            Way::Needed
                if saved.as_ref().is_some_and(left_out)
                    && (results.is_err() || elab.env.asked_for_left_out()) =>
            {
                Way::Whole
            }
            _ => {
                return Ok(SavedRun {
                    elab,
                    results,
                    ways,
                })
            }
        };
    }
}
