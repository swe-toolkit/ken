//! A program that calls separately compiled libraries
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 6 and 7).
//!
//! The build request names a library by its companion file and the `companion_hash`
//! that the program's author expects. Everything else follows from that one value:
//! it covers the digests of the archive and of the saved exports. All checks run
//! before the program itself is elaborated, and nothing is linked after a refusal. Only
//! the modules that it imports come first, so that a library built from one of them
//! meets its declarations.
//!
//! The exports are checked declarations of the program's own kernel, transparent
//! like any other. Only the native build treats those with a native name as what another
//! object defines: there each one is a primitive operation with that name. It compiles
//! the others as it does the program's own declarations.

use std::path::PathBuf;

use ken_kernel::Decl;
use ken_runtime::LibraryFunctions;
use sha2::{Digest, Sha256};

use super::constructor_digests::{constructor_digest, Origin};
use super::library_classes::{
    instance_name, register_classes, register_instances, stated_instances, Contained, Overlap,
};
use super::library_effects::{
    checked_declarations, described, read_fact, DeclarationTable, DeclaredFact,
};
use super::library_modules::{
    check_modules, compare_taken, meeting, stated_libraries, stated_modules, LibraryTable,
    ModuleTable,
};
use super::library_types::{
    export_type, is_type, is_type_definition, reached_from_types, ExportType,
};
use super::native_library::{
    encode_types, fixity_word, hex, library_key, native_name, records_digest,
    runtime_support_abi_identity, saved_export_file_name, COMPANION_KIND, COMPANION_VERSION,
};
use super::*;
use crate::ast::{Fixity, FixityAssoc};
use crate::checked_core::{
    canonical_operation_bytes, decode_stable_symbol, CanonicalCursor, CanonicalSink,
};
use crate::classes::InstanceHeadKey;
use crate::elab::{alias_head_root, sigma_chain_fields};
use crate::modules::{LibraryRecord, LibraryUnit, ModulesOfProgram, Program, PublicType};
use crate::saved_export::{
    collect_heads, is_of_prelude, is_own, library_of, of_library, Assumption, DeclaredNames,
    LibraryReader, ModuleDeclarations, ReadLibrary, SavedExportError, Shared,
};

/// One library of a build request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryImport {
    /// Archive and saved exports stand beside it.
    pub companion: PathBuf,
    /// Obtained independently of the files.
    pub companion_hash: [u8; 32],
}

/// The check that refused a library, in the order of section 6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryImportCheck {
    Companion,
    Pin,
    /// It must be named after another library.
    Order,
    /// It was built with a library that the request does not name.
    Missing,
    SavedExport,
    Trust,
    Shape,
    Archive,
    Abi,
}

impl fmt::Display for LibraryImportCheck {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Companion => "invalid companion",
            Self::Pin => "companion mismatch",
            Self::Order => "libraries named in another order than they need",
            Self::Missing => "a library that it was built with is missing",
            Self::SavedExport => "saved export refused",
            Self::Trust => "assumption refused",
            Self::Shape => "unsupported export shape or shape mismatch",
            Self::Archive => "archive digest mismatch",
            Self::Abi => "ABI, export binding or symbol set refused",
        })
    }
}

type Checked<T> = Result<T, (LibraryImportCheck, String)>;

fn at<E: ToString>(check: LibraryImportCheck) -> impl Fn(E) -> (LibraryImportCheck, String) {
    move |error| (check, error.to_string())
}

/// The libraries of one build, after every check.
#[derive(Clone, Debug, Default)]
pub struct ImportedLibraries {
    /// The exports with a native name.
    functions: BTreeMap<GlobalId, (String, ExportType)>,
    /// From which the constructors of the libraries' types take their numbers.
    constructors: BTreeMap<GlobalId, [u8; 32]>,
    /// `companion_hash` by module path.
    dependencies: BTreeMap<String, [u8; 32]>,
    /// With which libraries each one was built, and the `companion_hash` of each.
    built_with: BTreeMap<String, BTreeMap<String, [u8; 32]>>,
    archives: Vec<Vec<u8>>,
    /// The native names that the archive of each defines.
    defined: BTreeMap<String, Vec<String>>,
    checked: Vec<CheckedExport>,
    /// The last component of the name of each declaration that a library brought, and
    /// whose it is, for messages.
    declared: BTreeMap<GlobalId, (String, String)>,
}

#[derive(Clone, Debug)]
struct CheckedExport {
    symbol: StableSymbol,
    assumptions: Vec<StableSymbol>,
    /// The archive defines it.
    is_linked: bool,
    is_type: bool,
}

impl ImportedLibraries {
    pub(super) fn is_empty(&self) -> bool {
        self.dependencies.is_empty()
    }

    pub(super) fn archives(&self) -> &[Vec<u8>] {
        &self.archives
    }

    pub(super) fn companion_hashes(&self) -> &BTreeMap<String, [u8; 32]> {
        &self.dependencies
    }

    /// What the archives define.
    pub(super) fn native_names(&self) -> BTreeSet<&str> {
        self.functions_of(&self.dependencies)
    }

    /// What the archives of these `libraries` define.
    fn functions_of(&self, libraries: &BTreeMap<String, [u8; 32]>) -> BTreeSet<&str> {
        let defined = libraries
            .keys()
            .filter_map(|module| self.defined.get(module));
        defined.flatten().map(String::as_str).collect()
    }

    pub(super) fn gives(&self, id: GlobalId) -> bool {
        self.functions.contains_key(&id)
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = GlobalId> + '_ {
        self.functions.keys().copied()
    }

    pub(super) fn constructor_digest(&self, id: GlobalId) -> Option<[u8; 32]> {
        self.constructors.get(&id).copied()
    }

    /// The checked bodies behind the exports that the program reaches: their own, and
    /// those of the recursive functions behind them, which normalization does not
    /// unfold. They are not compiled here, but whether a call can fault is read from
    /// them. `compiled` holds the bodies that the program compiles; an export that they
    /// do not reach has no part in it.
    pub(super) fn checked_bodies<'a>(
        &self,
        env: &'a GlobalEnv,
        compiled: &[(GlobalId, &Term)],
    ) -> Vec<(GlobalId, &'a Term)> {
        if self.functions.is_empty() {
            return Vec::new();
        }
        let mut named = BTreeSet::new();
        for (_, body) in compiled {
            collect_term_constants(body, &mut named);
        }
        let (reached, _) = self.reached(env, named, |id| self.gives(id));
        let (_, behind) = self.reached(env, reached.iter().map(|(id, _)| *id).collect(), |_| false);
        let of_library = |id: GlobalId| self.gives(id) || env.is_recursive_transparent(id);
        let behind = behind.into_iter().filter(|(id, _)| of_library(*id));
        behind.collect()
    }

    /// The transparent declarations that `open` leads to: those at which the walk
    /// `stops`, and the others.
    #[allow(clippy::type_complexity)]
    fn reached<'a>(
        &self,
        env: &'a GlobalEnv,
        open: BTreeSet<GlobalId>,
        stops: impl Fn(GlobalId) -> bool,
    ) -> (Vec<(GlobalId, &'a Term)>, Vec<(GlobalId, &'a Term)>) {
        let (mut stopped, mut passed) = (Vec::new(), Vec::new());
        let mut seen = open.clone();
        let mut open = open.into_iter().collect::<Vec<_>>();
        while let Some(id) = open.pop() {
            let Some(Decl::Transparent { body, .. }) = env.lookup(id) else {
                continue;
            };
            if stops(id) {
                stopped.push((id, body));
                continue;
            }
            passed.push((id, body));
            let mut named = BTreeSet::new();
            collect_term_constants(body, &mut named);
            open.extend(named.into_iter().filter(|id| seen.insert(*id)));
        }
        (stopped, passed)
    }

    /// The table by which the backend knows a library call.
    pub(super) fn runtime_functions(&self) -> LibraryFunctions {
        let functions = self.functions.values();
        functions.map(|(name, ty)| (name.clone(), ty.shape.clone())).collect()
    }

    /// In a native package an export has its native name, as a primitive has that of
    /// its operation.
    pub(super) fn name(
        &self,
        symbols: &mut BTreeMap<GlobalId, StableSymbol>,
        table: &mut StableSymbolTable,
    ) {
        for (id, (name, _)) in &self.functions {
            let symbol = StableSymbol::primitive(name.clone());
            symbols.insert(*id, symbol.clone());
            table.insert_global(*id, symbol);
        }
    }

    /// The operations with their types, and the libraries as the package's dependencies.
    pub(super) fn describe(
        &self,
        table: &StableSymbolTable,
        outside: impl Fn(&StableSymbol, CanonicalEncodingError) -> CompilerDriverError,
        semantic: &mut CheckedCoreSemanticInputs,
    ) -> Result<(), CompilerDriverError> {
        for (name, ty) in self.functions.values() {
            let symbol = StableSymbol::primitive(name.clone());
            let payload = canonical_operation_bytes(&symbol, &ty.function_type(), name, table)
                .map_err(|error| outside(&symbol, error))?;
            semantic.declarations.insert(symbol.clone(), payload);
            semantic
                .primitive_refs
                .insert(symbol.clone(), format!("primitive-registry:{name}"));
            semantic.primitive_metadata.insert(
                symbol.clone(),
                PrimitiveMetadata {
                    registry_symbol: name.clone(),
                    reduction: PrimitiveReductionMetadata::Op,
                    // Like the division of `Int`, which traps at a zero divisor.
                    partiality: PartialityMetadata::Total,
                    lowerability: LowerabilityStatus::Supported,
                },
            );
            semantic
                .lowerability
                .insert(symbol, LowerabilityStatus::Supported);
        }
        for (module, hash) in &self.dependencies {
            let symbol = library_key(module);
            semantic.symbols.insert(symbol.clone());
            semantic
                .dependency_semantic_hashes
                .insert(symbol, format!("companion-sha256:{}", hex(hash)));
        }
        Ok(())
    }

    /// `term`, a normalized body, with every call that has too few arguments written
    /// as one of `λa. λb. f a b`, or `None` if it has no such call. The arguments stay
    /// where they are. The result is to be normalized again: that decides, as for any
    /// function of the program, what is computed before the function is passed on.
    pub(super) fn write_out_calls(&self, term: &Term) -> Option<Term> {
        self.lacks_arguments(term).then(|| self.written_out(term))
    }

    /// The function and the number of arguments of a call.
    fn called(&self, term: &Term) -> Option<(&ExportType, usize)> {
        let (mut head, mut given) = (term, 0);
        while let Term::App(callee, _) = head {
            (head, given) = (callee, given + 1);
        }
        let Term::Const { id, .. } = head else {
            return None;
        };
        let (_, ty) = self.functions.get(id)?;
        Some((ty, given))
    }

    /// Whether `term` has a call of an export without all of its arguments.
    pub(super) fn lacks_arguments(&self, term: &Term) -> bool {
        if self.functions.is_empty() {
            return false;
        }
        match self.called(term) {
            Some((ty, given)) if given < ty.arguments.len() => return true,
            Some(_) => {}
            None => return term.children().into_iter().any(|t| self.lacks_arguments(t)),
        }
        let mut head = term;
        while let Term::App(callee, argument) = head {
            if self.lacks_arguments(argument) {
                return true;
            }
            head = callee;
        }
        false
    }

    fn written_out(&self, term: &Term) -> Term {
        let Some((ty, given)) = self.called(term) else {
            return map_children(term, &mut |child| self.written_out(child));
        };
        let mut arguments = Vec::with_capacity(given);
        let mut head = term;
        while let Term::App(callee, argument) = head {
            arguments.push(self.written_out(argument));
            head = callee;
        }
        let callee = if given < ty.arguments.len() {
            let variables = (0..ty.arguments.len()).rev().map(Term::var);
            let function = ty.function(variables.fold(head.clone(), Term::app));
            Term::Ascript(Box::new(function), Box::new(ty.function_type()))
        } else {
            head.clone()
        };
        arguments.into_iter().rev().fold(callee, Term::app)
    }

    /// `error` of a program that uses the libraries. Where the kernel compares two types,
    /// it says which declarations of one name in them are not the same. Where the program
    /// declares an instance for a class and a type of others, it says whose there is.
    pub fn explain(&self, env: &ElabEnv, error: ElabError) -> NativeProgramBuildError {
        let pairs = match &error {
            ElabError::KernelRejected {
                error: ken_kernel::KernelError::TypeMismatch { expected, found },
                ..
            } if !self.is_empty() => self.namesakes(env, expected, found),
            ElabError::OrphanInstance {
                class, head_type, ..
            } => self
                .present_instance(env, class, head_type)
                .into_iter()
                .collect(),
            _ => Vec::new(),
        };
        let error = CompilerDriverError::Elaboration(error);
        if pairs.is_empty() {
            NativeProgramBuildError::Driver(error)
        } else {
            NativeProgramBuildError::Namesakes { error, pairs }
        }
    }

    /// The last component of the name of `id`, and whose it is.
    fn whose(
        &self,
        env: &ElabEnv,
        globals: &BTreeMap<GlobalId, String>,
        id: GlobalId,
    ) -> Option<(String, String)> {
        if let Some(declared) = self.declared.get(&id) {
            return Some(declared.clone());
        }
        let name = globals.get(&id)?.rsplit('.').next()?;
        let owner = match env.module_state.declaring_module(id) {
            _ if env.prelude_env.pre_source_names.contains_key(&id) => "the prelude".into(),
            Some(module) => format!("the module {module}"),
            None => "this program".into(),
        };
        Some((name.to_string(), owner))
    }

    /// Which library has an instance of `class` for `head` already, both by their full names.
    fn present_instance(&self, env: &ElabEnv, class: &str, head: &str) -> Option<String> {
        let [class, head] = [class, head].map(|name| env.globals.get(name).copied());
        let key = (
            class?,
            InstanceHeadKey::Global(alias_head_root(&env.env, head?)),
        );
        let id = env.class_env.instances_by_id.get(&key)?.instance_id;
        let (_, owner) = self.declared.get(&id)?;
        Some(format!("the instance of {owner} is there already"))
    }

    fn namesakes(&self, env: &ElabEnv, expected: &Term, found: &Term) -> Vec<String> {
        let globals = crate::names_by_id(&env.globals);
        let whose = |id: GlobalId| self.whose(env, &globals, id);
        let [expected, found] = [expected, found].map(|ty| {
            let mut heads = BTreeSet::new();
            collect_heads(&env.env, ty, &mut heads);
            heads
        });
        let mut pairs = Vec::new();
        for (id, other) in expected
            .iter()
            .flat_map(|id| found.iter().map(move |o| (id, o)))
        {
            let (Some((name, owner)), Some((same, other_owner))) = (whose(*id), whose(*other))
            else {
                continue;
            };
            if id != other && name == same {
                pairs.push(format!(
                    "{name} of {owner} and {same} of {other_owner} are two types"
                ));
            }
        }
        pairs
    }

    /// The three lanes of section 7.3.
    pub(super) fn trust_report(&self) -> String {
        let mut text = String::from("checked package facts\n");
        for export in &self.checked {
            text += &format!(
                "  {}: admitted again by this kernel with its closure\n",
                export.symbol
            );
            if export.is_type {
                text += "    a type, it has no code\n";
            } else if !export.is_linked {
                text += "    compiled here from its checked body\n";
            }
            for assumption in &export.assumptions {
                text += &format!("    assumes {assumption}\n");
            }
        }
        for (module, hash) in &self.dependencies {
            let hash = hex(hash);
            text += &format!("  {module}: companion_hash {hash}, archive digest compared\n");
        }
        for (module, libraries) in &self.built_with {
            for (library, hash) in libraries {
                let hash = hex(hash);
                text += &format!(
                    "  {module}: built with the library {library}, companion_hash {hash}\n"
                );
            }
        }
        text += "tested native behavior\n";
        for export in self.checked.iter().filter(|export| export.is_linked) {
            text += &format!("  {}: linked from the library\n", export.symbol);
        }
        text += "  none: this build ran nothing\n";
        text += "unavailable\n";
        for module in self.dependencies.keys() {
            text += &format!(
                "  {module}: effects that its types carry: as the companion states\n"
            );
        }
        for lane in [
            "lowering pass certificates",
            "Ken-checked validators",
            "translation validation of the library objects",
            "native reproducibility checks",
            "whole-compiler proof",
        ] {
            text += &format!("  {lane}\n");
        }
        text
    }
}

/// A term with `map` applied to each direct subterm. Binders are the caller's care.
fn map_children(term: &Term, map: &mut dyn FnMut(&Term) -> Term) -> Term {
    let mut boxed = |term: &Term| Box::new(map(term));
    match term {
        Term::Type(_)
        | Term::Omega(_)
        | Term::Var(_)
        | Term::IntLit(_)
        | Term::Const { .. }
        | Term::IndFormer { .. }
        | Term::Constructor { .. } => term.clone(),
        Term::Pi(a, b) => Term::Pi(boxed(a), boxed(b)),
        Term::Lam(a, b) => Term::Lam(boxed(a), boxed(b)),
        Term::App(a, b) => Term::App(boxed(a), boxed(b)),
        Term::Sigma(a, b) => Term::Sigma(boxed(a), boxed(b)),
        Term::Pair(a, b) => Term::Pair(boxed(a), boxed(b)),
        Term::Ascript(a, b) => Term::Ascript(boxed(a), boxed(b)),
        Term::Absurd(a, b) => Term::Absurd(boxed(a), boxed(b)),
        Term::Proj1(a) => Term::Proj1(boxed(a)),
        Term::Proj2(a) => Term::Proj2(boxed(a)),
        Term::Refl(a) => Term::Refl(boxed(a)),
        Term::QuotClass(a) => Term::QuotClass(boxed(a)),
        Term::Trunc(a) => Term::Trunc(boxed(a)),
        Term::TruncProj(a) => Term::TruncProj(boxed(a)),
        Term::Let { ty, val, body } => Term::Let {
            ty: boxed(ty),
            val: boxed(val),
            body: boxed(body),
        },
        Term::Eq(a, b, c) => Term::Eq(boxed(a), boxed(b), boxed(c)),
        Term::J(a, b, c) => Term::J(boxed(a), boxed(b), boxed(c)),
        Term::Quot(a, b, c) => Term::Quot(boxed(a), boxed(b), boxed(c)),
        Term::Cast(a, b, c, d) => Term::Cast(boxed(a), boxed(b), boxed(c), boxed(d)),
        Term::QuotElim {
            motive,
            method,
            respect,
            scrut,
        } => Term::QuotElim {
            motive: boxed(motive),
            method: boxed(method),
            respect: boxed(respect),
            scrut: boxed(scrut),
        },
        Term::Elim {
            fam,
            level_args,
            params,
            motive,
            methods,
            indices,
            scrut,
        } => Term::Elim {
            fam: *fam,
            level_args: level_args.clone(),
            params: params.iter().map(|term| *boxed(term)).collect(),
            motive: boxed(motive),
            methods: methods.iter().map(|term| *boxed(term)).collect(),
            indices: indices.iter().map(|term| *boxed(term)).collect(),
            scrut: boxed(scrut),
        },
    }
}

/// A program of a build request, before any of it is elaborated.
#[derive(Clone, Copy, Debug)]
pub(super) struct ImportingProgram<'p> {
    pub roots: &'p [PathBuf],
    pub program: Program<'p>,
}

/// The companion files of a build request, which are read once and before anything is
/// elaborated.
#[derive(Default)]
pub struct Companions {
    /// With the path of the module that each library is.
    libraries: Vec<(LibraryImport, String, Companion)>,
}

fn refused(
    import: &LibraryImport,
) -> impl FnOnce((LibraryImportCheck, String)) -> NativeProgramBuildError {
    let library = import.companion.display().to_string();
    move |(check, reason)| NativeProgramBuildError::LibraryImport {
        library,
        check,
        reason,
    }
}

impl Companions {
    pub fn read(imports: &[LibraryImport]) -> Result<Self, NativeProgramBuildError> {
        let libraries = imports.iter().map(|import| {
            let (path, companion) = Companion::expected(import).map_err(refused(import))?;
            Ok((import.clone(), path, companion))
        });
        let libraries = libraries.collect::<Result<Vec<_>, NativeProgramBuildError>>()?;
        for (place, (import, path, companion)) in libraries.iter().enumerate() {
            let named = libraries
                .iter()
                .map(|(_, path, companion)| (path, companion.hash));
            companion
                .check_libraries(path, place, &named.collect::<Vec<_>>())
                .map_err(refused(import))?;
        }
        Ok(Self { libraries })
    }

    /// The paths of the modules that the libraries are.
    pub fn modules(&self) -> impl Iterator<Item = &str> {
        self.libraries.iter().map(|(_, path, _)| path.as_str())
    }
}

/// The checks of section 6 for each library in turn, and before each one the load of the
/// modules that `programs` import and that need no library still to come. The exports are
/// then loaded modules of `env`, which must not hold any source of the programs yet.
pub(super) fn import_libraries(
    env: &mut ElabEnv,
    companions: &Companions,
    programs: &[ImportingProgram<'_>],
) -> Result<ImportedLibraries, NativeProgramBuildError> {
    let mut libraries = ImportedLibraries::default();
    if companions.libraries.is_empty() {
        return Ok(libraries);
    }
    let modules = programs
        .iter()
        .map(|program| ModulesOfProgram::read(program.roots, program.program));
    let modules = modules.collect::<Vec<_>>();
    let paths = companions.modules().map(str::to_string).collect::<Vec<_>>();
    let mut brought = Brought::default();
    for (place, (import, path, companion)) in companions.libraries.iter().enumerate() {
        let to_come = paths[place..].iter().cloned().collect();
        for program in &modules {
            let loaded = program.load(env, &to_come);
            loaded.map_err(|error| libraries.explain(env, error))?;
        }
        let from = companion.modules.values().cloned().collect::<BTreeSet<_>>();
        let (path, companion) = (path.clone(), companion.clone());
        import_library(env, import, path, companion, &mut brought, &mut libraries)
            .map_err(refused(import))?;
        // Such a module would be loaded after the library, and then have a second copy
        // of what the library brought of it.
        for (module, program) in from
            .iter()
            .flat_map(|m| modules.iter().map(move |p| (m, p)))
        {
            if let Some(library) = program.waits(env, module, &paths[place + 1..]) {
                let reason = match library {
                    Some(other) => format!(
                        "{module} was built into the library {0}; name the library {other}, \
                         which {module} imports, before {0}",
                        paths[place]
                    ),
                    None => format!(
                        "{module} was built into the library {}, so the program cannot be it",
                        paths[place]
                    ),
                };
                return Err(refused(import)((LibraryImportCheck::Order, reason)));
            }
        }
    }
    Ok(libraries)
}

/// What the libraries so far have brought into the environment.
#[derive(Default)]
struct Brought {
    of_modules: ModuleDeclarations,
    /// Of each library, all that its files name.
    libraries: BTreeMap<String, ModuleDeclarations>,
    /// What the tables of a library state the effects of, and with them the fields.
    described: BTreeSet<GlobalId>,
}

/// What stands in `env` of the file modules that `companion` names: what the program
/// loaded, and what earlier libraries `brought`.
fn present_modules(
    env: &ElabEnv,
    companion: &Companion,
    brought: &Brought,
) -> Result<ModuleDeclarations, SavedExportError> {
    let mut present = brought.of_modules.clone();
    if !companion.modules.is_empty() {
        let names = DeclaredNames::of(env)?;
        present.add(&env.env, &names, None, |id, _| {
            env.module_state.declaring_module(id).map(str::to_string)
        });
    }
    Ok(present)
}

fn import_library(
    env: &mut ElabEnv,
    import: &LibraryImport,
    module: String,
    companion: Companion,
    brought: &mut Brought,
    libraries: &mut ImportedLibraries,
) -> Checked<()> {
    use LibraryImportCheck as Check;

    let folder = import.companion.parent().unwrap_or(Path::new(""));

    let classes = companion.classes(env);
    let names = companion
        .exports
        .iter()
        .map(|export| companion.name(export, &module, &classes))
        .collect::<Result<Vec<_>, _>>()
        .map_err(at(Check::SavedExport))?;
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        return Err((Check::Companion, "two exports have one name".into()));
    }
    let present = present_modules(env, &companion, brought).map_err(at(Check::SavedExport))?;
    let listed = brought.libraries.iter();
    let listed = listed.filter(|(library, _)| companion.libraries.contains_key(*library));
    let shared = Shared {
        modules: &companion.modules,
        present: &present,
        libraries: &listed
            .map(|(library, table)| (library.as_str(), table))
            .collect(),
    };
    let reader = LibraryReader::new(env, shared);
    let mut reader = reader.map_err(at(Check::SavedExport))?;
    let mut roots = Vec::with_capacity(names.len());
    for (export, name) in companion.exports.iter().zip(&names) {
        let refused = |reason: String| (Check::SavedExport, format!("{}: {reason}", export.symbol));
        let path = folder.join(saved_export_file_name(&module, name));
        let octets = std::fs::read(path).map_err(|error| refused(error.to_string()))?;
        let (symbol, root, assumptions) = reader
            .read(&octets, export.saved_export_digest)
            .map_err(|error| refused(error.to_string()))?;
        if symbol != export.saved_symbol() {
            return Err(refused(format!("the file is the export {symbol}")));
        }
        // What this program's prelude and its own modules assume, it assumes already.
        let foreign = |assumption: &&Assumption| {
            let id = reader.id(&assumption.symbol);
            let module = id.and_then(|id| env.module_state.declaring_module(id));
            !is_of_prelude(&assumption.symbol) && module.is_none()
        };
        if let Some(assumption) = assumptions.iter().find(foreign) {
            let mut reason = format!(
                "{} rests on {} : {}, which nobody proved",
                export.symbol,
                assumption.symbol,
                reader.statement(assumption)
            );
            if let Some(module) = companion.modules.get(&assumption.symbol) {
                let is_loaded = env.module_state.has_loaded(module);
                reason += &match present.get(&assumption.symbol) {
                    _ if !is_loaded => {
                        format!("; a program that imports {module} assumes it itself")
                    }
                    Some(_) => format!("; the module {module} of this program has another one"),
                    None => format!("; the module {module} of this program does not have it"),
                };
            }
            return Err((Check::Trust, reason));
        }
        roots.push(root);
        libraries.checked.push(CheckedExport {
            symbol: export.symbol.clone(),
            assumptions: assumptions.into_iter().map(|a| a.symbol).collect(),
            is_linked: export.native.is_some(),
            // Known when all files are admitted.
            is_type: false,
        });
    }
    let ReadLibrary {
        env: admitted,
        literals,
        names: declared,
        taken,
    } = reader.finish();
    let before = env.env.decls().count();
    // What has a smaller number was there.
    let first = env.env.next_global_id();
    let is_new = |id: GlobalId| id.0 >= first.0;
    env.env = admitted;
    crate::record_decl_owners(
        &env.env,
        before,
        &format!("library:{module}"),
        &mut env.decl_owner,
        &mut env.owner_ordinals,
    );
    for (id, value) in literals {
        env.num_values.entry(id).or_insert(value);
    }
    env.class_env.enter_loaded_unit();
    let number = env.class_env.current_module;
    let new = env.env.decls().skip(before).map(|decl| (decl.id(), number));
    env.class_env.global_modules.extend(new);

    let all = declared.reached(&env.env, roots.iter().copied());
    let all = all.map_err(|error| (Check::Shape, error.to_string()))?;
    // The request for the library can have named more.
    let used = all.keys().filter_map(library_of).map(str::to_string);
    let used = used.collect::<BTreeSet<_>>();
    let contained = all
        .into_iter()
        .filter(|(symbol, _)| is_own(symbol))
        .map(|(symbol, (id, _))| (symbol, id));
    let contained = contained.collect::<Contained>();
    let in_table = |(symbol, reason): (StableSymbol, String)| {
        (
            Check::Shape,
            format!("declaration table, {symbol}: {reason}"),
        )
    };
    let facts = &companion.declarations;
    let name = |symbol: &StableSymbol| source_name(&module, symbol, 0);
    register_classes(env, &contained, &companion.records, facts, name).map_err(in_table)?;

    let mut types = Vec::with_capacity(roots.len());
    for (export, root) in companion.exports.iter().zip(&roots) {
        let ty = match env.env.lookup(*root) {
            Some(Decl::Transparent {
                ty, level_params, ..
            }) if level_params.is_empty() => {
                let admitted = export_type(env, &declared, ty);
                export.admitted(admitted, is_type(env, *root))
            }
            Some(Decl::Inductive(family)) if family.level_params.is_empty() => {
                export.admitted(Err("it is a type".to_string()), true)
            }
            Some(Decl::Transparent { .. } | Decl::Inductive(_)) => {
                Err("it is polymorphic".to_string())
            }
            _ => Err("it has no body".to_string()),
        };
        types.push(ty.map_err(|reason| (Check::Shape, format!("{}: {reason}", export.symbol)))?);
    }
    let are_types = roots.iter().map(|root| is_type(env, *root)).collect::<Vec<_>>();
    let checked_before = libraries.checked.len() - roots.len();
    for (checked, is_type) in libraries.checked[checked_before..].iter_mut().zip(&are_types) {
        checked.is_type = *is_type;
    }
    let reached = reached_from_types(env, &declared, roots.iter().copied())
        .map_err(|error| (Check::Shape, error.to_string()))?;
    let public = public_types(env, &companion, &names, &are_types, &declared, &reached, is_new)
        .map_err(|reason| (Check::Shape, reason))?;
    let mut records = library_records(env, &companion, &module, &reached)
        .map_err(|reason| (Check::Shape, reason))?;
    let described = described(env, &declared, &roots)
        .map_err(|error| (Check::Shape, error.to_string()))?;
    let declarations = checked_declarations(env, &declared, &roots, &described, &contained, facts)
        .map_err(in_table)?;
    let instances = stated_instances(&contained, facts);
    let of_module = |symbol: &StableSymbol, _| companion.modules.contains_key(symbol);
    let meeting = meeting(env, &declared, &roots, &instances, of_module);
    let meeting = meeting.map_err(|error| (Check::Shape, error.to_string()))?;
    check_modules(
        env,
        &declared,
        &meeting,
        &companion.modules,
        &instances,
        &present,
    )
    .map_err(|reason| (Check::Shape, reason))?;
    let undescribed = taken.iter().filter_map(|symbol| {
        let there = present
            .get(symbol)
            .filter(|there| there.library.is_some())?;
        (!brought.described.contains(&there.id)).then_some(there.id)
    });
    let undescribed = undescribed.collect::<BTreeSet<_>>();
    let same = compare_taken(
        env,
        &declared,
        &roots,
        &taken,
        &companion.records,
        facts,
        &present,
        &undescribed,
    );
    same.map_err(|(export, error)| {
        let place = roots.iter().position(|root| *root == export);
        let export = &companion.exports[place.unwrap_or(0)].symbol;
        (Check::Shape, format!("{export}: {error}"))
    })?;
    records.retain(|record| is_new(record.id) || undescribed.contains(&record.id));
    let package = |symbol: &StableSymbol| companion.modules.get(symbol).unwrap_or(&module).clone();
    register_instances(env, &declared, &contained, facts, &package).map_err(|overlap| {
        let Overlap {
            class,
            head,
            symbol,
            present,
        } = overlap;
        let own = owner_of(&companion, &module, &symbol);
        let other = libraries.whose(env, &crate::names_by_id(&env.globals), present);
        let other = other.map_or_else(|| "this program".to_string(), |(_, owner)| owner);
        let reason = format!(
            "{module} brings the instance {class} {head} of {own}, and there is the one of {other}"
        );
        (Check::Shape, reason)
    })?;

    let archive =
        std::fs::read(folder.join(format!("lib{module}.a"))).map_err(at(Check::Archive))?;
    if Sha256::digest(&archive)[..] != companion.archive_digest {
        return Err((Check::Archive, "the archive is not the expected one".into()));
    }

    let refused = |reason: &str| Err((Check::Abi, reason.to_string()));
    if companion.target_abi != ken_runtime::NATIVE_TARGET_ABI_MANIFEST_HASH {
        return refused("the library is for another target");
    }
    if companion.runtime_support_abi != runtime_support_abi_identity() {
        return refused("the library is for another runtime support");
    }
    if !companion.imports.iter().eq(ken_runtime::LIBRARY_IMPORT_SET) {
        return refused("the import set is not that of the profile");
    }
    let records_digest = records_digest(&companion.records);
    let mut native_names = Vec::new();
    for (export, ty) in companion.exports.iter().zip(&types) {
        let (Some(native), Some(ty)) = (&export.native, ty) else {
            continue;
        };
        let derived = native_name(
            &companion.package_identity,
            companion.core_semantic_hash,
            &export.symbol,
            &ty.shape,
            &records_digest,
        );
        if derived != native.name {
            return refused("a native name is not the one of its export");
        }
        native_names.push(native.name.clone());
    }
    // The request can name more libraries than those that this one was built with.
    let of_libraries = libraries.functions_of(&companion.libraries);
    let defines = native_names.iter().map(String::as_str).collect::<Vec<_>>();
    ken_runtime::check_library_archive(&archive, &defines, &of_libraries)
        .map_err(at(Check::Abi))?;

    let fixities = companion.exports.iter().map(|export| export.fixity);
    let exports = names.into_iter().zip(roots.iter().copied()).zip(fixities);
    let exports = exports.map(|((name, id), fixity)| (name, id, fixity));
    let exports = exports.collect::<Vec<_>>();
    let results = declared_since(env, before, &module, &exports);
    let mut constructor_names = Vec::new();
    for (id, symbol) in declared.symbols().filter(|(id, _)| is_new(*id)) {
        if let Some((family, _)) = env.env.constructor(id) {
            let shared = declared.symbol(family.id);
            let shared = shared.is_ok_and(|family| companion.modules.contains_key(family));
            let origin = match shared {
                true => Origin::Module,
                false => Origin::Package(&companion.package_identity),
            };
            libraries
                .constructors
                .insert(id, constructor_digest(origin, symbol));
            constructor_names.push((id, source_name(&module, symbol, 1)));
        }
        let owner = owner_of(&companion, &module, symbol);
        libraries
            .declared
            .insert(id, (leaf(symbol).to_string(), owner));
        if !declared.is_literal(id) {
            let name = of_library(&module, symbol);
            env.module_state.library_names.insert(id, name);
        }
    }
    brought
        .described
        .extend(described.values().map(|(_, id)| *id));
    let table = ModuleDeclarations::of_library(&env.env, &declared, &module);
    brought.libraries.insert(module.clone(), table);
    brought
        .of_modules
        .add(&env.env, &declared, Some(&module), |id, symbol| {
            let path = companion.modules.get(symbol);
            path.filter(|_| is_new(id)).cloned()
        });
    // A type has its name from the type table.
    let are_values = are_types.iter().map(|is_type| !is_type);
    let exports = exports.into_iter().zip(are_values);
    let exports = exports.filter_map(|(export, is_value)| is_value.then_some(export));
    let instances = facts
        .iter()
        .filter(|(_, fact)| matches!(fact, DeclaredFact::Instance(_)));
    let providers = instances.map(|(symbol, _)| package(symbol));
    let providers = providers.chain(used).collect();
    let unit = LibraryUnit {
        exports: exports.collect(),
        types: public,
        records,
        declarations,
        constructor_names,
        providers,
        results,
    };
    crate::modules::install_library_unit(env, &module, unit).map_err(at(Check::Companion))?;
    for ((export, ty), root) in companion.exports.into_iter().zip(types).zip(roots) {
        if let (Some(native), Some(ty)) = (export.native, ty) {
            libraries.functions.insert(root, (native.name, ty));
        }
    }
    libraries.defined.insert(module.clone(), native_names);
    if !companion.libraries.is_empty() {
        libraries
            .built_with
            .insert(module.clone(), companion.libraries);
    }
    libraries.dependencies.insert(module, companion.hash);
    libraries.archives.push(archive);
    Ok(())
}

/// The type table, with what each entry names: a type or a constructor of the library
/// that an export reaches or is, or a declaration of the prelude. A name of `exports` is
/// taken unless it is a type, and a type among them stands in the table under that name.
fn public_types(
    env: &ElabEnv,
    companion: &Companion,
    exports: &[String],
    are_types: &[bool],
    declared: &DeclaredNames,
    reached: &BTreeMap<StableSymbol, GlobalId>,
    is_new: impl Fn(GlobalId) -> bool,
) -> Result<Vec<PublicType>, String> {
    let prelude = declared.of_prelude();
    let globals = crate::names_by_id(&env.globals);
    let mut named = BTreeMap::new();
    for (symbol, id) in reached {
        if let Some(family) = env.env.inductive(*id) {
            for constructor in &family.constructors {
                let symbol = declared.symbol(constructor.id).map_err(|e| e.to_string())?;
                named.insert(symbol, (constructor.id, Some(family)));
            }
            named.insert(symbol, (*id, Some(family)));
        } else if is_type_definition(env, *id) {
            named.insert(symbol, (*id, None));
        }
    }
    let kinds = exports.iter().zip(are_types);
    let taken = kinds.filter_map(|(name, is_type)| (!is_type).then_some(name));
    let mut taken = taken.collect::<BTreeSet<_>>();
    for ((name, is_type), export) in exports.iter().zip(are_types).zip(&companion.exports) {
        let own = (name.clone(), export.saved_symbol());
        if *is_type && !companion.types.contains(&own) {
            return Err(format!("type table: it does not have the exported type {name}"));
        }
    }
    let mut types = Vec::with_capacity(companion.types.len());
    for (name, symbol) in &companion.types {
        let refused = |reason: &str| Err(format!("type table, {name}: {reason}"));
        if !taken.insert(name) {
            return refused("the name stands twice");
        }
        if is_of_prelude(symbol) {
            let id = prelude.get(symbol).copied();
            let id = id.filter(|id| !env.module_state.is_withheld(*id));
            let Some((id, global)) = id.and_then(|id| Some((id, globals.get(&id)?))) else {
                return refused(&format!("the prelude gives no program {symbol}"));
            };
            types.push(PublicType {
                name: name.clone(),
                id,
                global: Some(global.clone()),
                family: None,
            });
            continue;
        }
        let Some((id, family)) = named.get(symbol) else {
            return refused(&format!(
                "{symbol} is no type or constructor of the library that an export reaches"
            ));
        };
        let family = family.map(|family| {
            let constructors = family.constructors.iter().map(|constructor| {
                let symbol = declared.symbol(constructor.id).map_err(|e| e.to_string())?;
                Ok((leaf(symbol).to_string(), constructor.id))
            });
            let constructors = constructors.collect::<Result<_, String>>()?;
            Ok::<_, String>((family.id, constructors))
        });
        types.push(PublicType {
            name: name.clone(),
            id: *id,
            global: globals.get(id).filter(|_| !is_new(*id)).cloned(),
            family: family.transpose()?,
        });
    }
    Ok(types)
}

/// The field table, with what each entry names: a record that the type of an export
/// reaches. Whether an entry is missing, and whether the names are the library's, is seen
/// in the native names alone.
fn library_records(
    env: &ElabEnv,
    companion: &Companion,
    module: &str,
    reached: &BTreeMap<StableSymbol, GlobalId>,
) -> Result<Vec<LibraryRecord>, String> {
    let record = |(symbol, field_names): &(StableSymbol, Vec<String>)| {
        let refused = |reason: &str| Err(format!("field table, {symbol}: {reason}"));
        let Some(id) = reached.get(symbol).filter(|_| is_own(symbol)) else {
            return refused("no export of the library reaches it");
        };
        let nil = env.class_env.record_nil_id;
        let field_types = match env.env.lookup(*id) {
            Some(Decl::Transparent {
                body, level_params, ..
            }) if level_params.is_empty() => sigma_chain_fields(body, nil),
            _ => None,
        };
        let Some(field_types) = field_types else {
            return refused("it is no record");
        };
        if field_types.len() != field_names.len() {
            return refused("it has another number of fields");
        }
        if field_names.iter().collect::<BTreeSet<_>>().len() != field_names.len() {
            return refused("two fields have one name");
        }
        Ok(LibraryRecord {
            name: source_name(module, symbol, 0),
            id: *id,
            field_names: field_names.clone(),
            field_types,
        })
    };
    companion.records.iter().map(record).collect()
}

/// The name that a declaration of the library has when its source is compiled with the
/// program, for messages. `owners` is the number of components before the last that name
/// its data type and not a module.
fn source_name(module: &str, symbol: &StableSymbol, owners: usize) -> String {
    let end = symbol.components.len().saturating_sub(1 + owners);
    let path = symbol.components.get(1..end).unwrap_or_default();
    let name = leaf(symbol);
    match path {
        [] => format!("{module}.{name}"),
        path => format!("{}.{name}", path.join(".")),
    }
}

/// Whose the declaration `symbol` of the library `module` is, for a message.
fn owner_of(companion: &Companion, module: &str, symbol: &StableSymbol) -> String {
    match companion.modules.get(symbol) {
        Some(module) => format!("the module {module}"),
        None => format!("the library {module}"),
    }
}

/// The last component of a constructor of a catalog module has the module in front.
fn leaf(symbol: &StableSymbol) -> &str {
    let name = symbol.components.last().map_or("", String::as_str);
    name.rsplit('.').next().unwrap_or(name)
}

/// One result for each declaration of the library, without an obligation. One that is
/// not exported has the name of its owner and its number there.
fn declared_since(
    env: &ElabEnv,
    before: usize,
    module: &str,
    exports: &[(String, GlobalId, Fixity)],
) -> Vec<ElabResult> {
    let name = |id: GlobalId| match exports.iter().find(|(_, export, _)| *export == id) {
        Some((name, ..)) => format!("{module}.{name}"),
        None => {
            let (owner, ordinal) = &env.decl_owner[&id];
            format!("{owner}#{ordinal}")
        }
    };
    env.env
        .decls()
        .skip(before)
        .map(|decl| ElabResult {
            name: name(decl.id()),
            def_id: decl.id(),
            auxiliary_ids: Vec::new(),
            postulate_ids: Vec::new(),
            obligations: Vec::new(),
            foreign_binding: None,
            temporal_obligations: Vec::new(),
            effect_row_type: None,
        })
        .collect()
}

/// A companion file whose form and own hash are right (section 2.2). Nothing else is
/// known of its fields yet.
#[derive(Clone)]
struct Companion {
    package_identity: StableSymbol,
    core_semantic_hash: u64,
    /// Those with a native name, then the others.
    exports: Vec<CompanionExport>,
    /// The type table, in ascending order.
    types: Vec<(String, StableSymbol)>,
    /// The field table.
    records: Vec<(StableSymbol, Vec<String>)>,
    declarations: DeclarationTable,
    /// Its entries of the kind `module`.
    modules: ModuleTable,
    /// The libraries with which it was built, and the `companion_hash` of each.
    libraries: LibraryTable,
    archive_digest: [u8; 32],
    runtime_support_abi: String,
    target_abi: [u8; 32],
    imports: Vec<String>,
    hash: [u8; 32],
}

#[derive(Clone)]
struct CompanionExport {
    symbol: StableSymbol,
    /// `None` for an entry of the table of exports that the program compiles.
    native: Option<NativeExport>,
    saved_export_digest: [u8; 32],
    fixity: Fixity,
}

#[derive(Clone)]
struct NativeExport {
    /// The spelled types, the answer's last.
    shape: Vec<String>,
    name: String,
}

impl CompanionExport {
    /// Whether the export stands in the right table: the type of one with a native name,
    /// and `None` for one that the program compiles.
    fn admitted(
        &self,
        ty: Result<ExportType, String>,
        is_type: bool,
    ) -> Result<Option<ExportType>, String> {
        match (&self.native, ty) {
            (Some(native), Ok(ty)) => {
                let spelled = ty.shape.arguments.iter().chain([&ty.shape.result]);
                if spelled.map(|ty| &ty.name).eq(&native.shape) {
                    Ok(Some(ty))
                } else {
                    Err("the companion gives another shape".to_string())
                }
            }
            (Some(_), Err(reason)) => Err(reason),
            (None, Ok(_)) if is_type => Ok(None),
            (None, Ok(_)) => Err("it has no native name, and its type crosses".to_string()),
            (None, Err(_)) => Ok(None),
        }
    }

    /// The root of its saved export (section 6).
    fn saved_symbol(&self) -> StableSymbol {
        let mut symbol = self.symbol.clone();
        symbol.components[0] = "source".into();
        symbol
    }
}

fn read_digest(cursor: &mut CanonicalCursor<'_>) -> Result<[u8; 32], String> {
    let octets = cursor.read_exact(32)?;
    Ok(octets.try_into().expect("32 octets were read"))
}

fn read_fixity(cursor: &mut CanonicalCursor<'_>) -> Result<Fixity, String> {
    let word = cursor.read_str()?;
    let associativity = [
        FixityAssoc::Left,
        FixityAssoc::Right,
        FixityAssoc::NonAssociative,
    ];
    let associativity = associativity.into_iter().find(|a| fixity_word(*a) == word);
    let associativity = associativity.ok_or_else(|| format!("unknown fixity {word:?}"))?;
    match cursor.read_u64()? {
        precedence @ 0..=9 => Ok(Fixity {
            associativity,
            precedence: precedence as u8,
        }),
        larger => Err(format!("the precedence {larger} is above 9")),
    }
}

/// `entries` entries, each larger than the one before.
fn read_ascending<T, K: Ord>(
    cursor: &mut CanonicalCursor<'_>,
    what: &str,
    mut read: impl FnMut(&mut CanonicalCursor<'_>) -> Result<(K, T), String>,
) -> Result<Vec<T>, String> {
    let count = cursor.read_count()?;
    let mut entries = Vec::new();
    let mut last: Option<K> = None;
    for _ in 0..count {
        let (key, entry) = read(cursor)?;
        if last.is_some_and(|last| last >= key) {
            return Err(format!("the {what} are not in ascending order"));
        }
        last = Some(key);
        entries.push(entry);
    }
    Ok(entries)
}

/// In the order that the hash is taken in (section 2.2), whatever order the file has. Two
/// entries of one name can be read; section 6 refuses them at step 4.
fn read_types(cursor: &mut CanonicalCursor<'_>) -> Result<Vec<(String, StableSymbol)>, String> {
    let mut types = Vec::new();
    for _ in 0..cursor.read_count()? {
        types.push((cursor.read_str()?, decode_stable_symbol(cursor)?));
    }
    types.sort_by_cached_key(|(name, symbol)| (name.clone(), canonical_symbol_bytes(symbol)));
    Ok(types)
}

impl Companion {
    /// Steps 1 and 2 of section 6: the companion that `import` names, if it is the
    /// expected one, and the path of its module.
    fn expected(import: &LibraryImport) -> Checked<(String, Self)> {
        use LibraryImportCheck as Check;

        let octets = std::fs::read(&import.companion).map_err(at(Check::Companion))?;
        let companion = Self::read(&octets).map_err(at(Check::Companion))?;
        if companion.hash != import.companion_hash {
            return Err((
                Check::Pin,
                format!(
                    "the request expects {}, the companion is {}",
                    hex(&import.companion_hash),
                    hex(&companion.hash)
                ),
            ));
        }
        let module = module_path(&companion.package_identity, SymbolNamespace::Module);
        let module = module.map_err(at(Check::Companion))?;
        Ok((module, companion))
    }

    fn read(octets: &[u8]) -> Result<Self, String> {
        let cursor = &mut CanonicalCursor::new(octets);
        let kind = cursor.read_str()?;
        if kind != COMPANION_KIND {
            return Err(format!("its kind is {kind:?}"));
        }
        let version = cursor.read_u64()?;
        if version != COMPANION_VERSION {
            return Err(format!("unknown version {version}"));
        }
        let (_producer, _spec) = (cursor.read_str()?, cursor.read_str()?);
        let package_identity = decode_stable_symbol(cursor)?;
        let (core_semantic_hash, _artifact_hash) = (cursor.read_u64()?, cursor.read_u64()?);
        let profile = cursor.read_str()?;
        if profile != ken_runtime::LIBRARY_ABI_PROFILE_ID {
            return Err(format!("unknown library profile {profile:?}"));
        }
        let read_export = |cursor: &mut CanonicalCursor<'_>, is_native: bool| {
            let symbol = decode_stable_symbol(cursor)?;
            let native = if is_native {
                let shape = (0..=cursor.read_count()?).map(|_| cursor.read_str());
                let shape = shape.collect::<Result<Vec<_>, _>>()?;
                let name = cursor.read_str()?;
                Some(NativeExport { shape, name })
            } else {
                None
            };
            let export = CompanionExport {
                native,
                saved_export_digest: read_digest(cursor)?,
                fixity: read_fixity(cursor)?,
                symbol,
            };
            Ok((canonical_symbol_bytes(&export.symbol), export))
        };
        let mut exports = read_ascending(cursor, "exports", |cursor| read_export(cursor, true))?;
        exports.extend(read_ascending(
            cursor,
            "exports without a native name",
            |cursor| read_export(cursor, false),
        )?);
        let before_types = octets.len() - cursor.remaining();
        let types = read_types(cursor)?;
        let after_types = octets.len() - cursor.remaining();
        let records = read_ascending(cursor, "records", |cursor| {
            let symbol = decode_stable_symbol(cursor)?;
            let fields = (0..cursor.read_count()?).map(|_| cursor.read_str());
            let fields = fields.collect::<Result<Vec<_>, _>>()?;
            Ok((canonical_symbol_bytes(&symbol), (symbol, fields)))
        })?;
        let declarations = read_ascending(cursor, "declarations", |cursor| {
            let symbol = decode_stable_symbol(cursor)?;
            let (kind, fact) = read_fact(cursor)?;
            Ok(((canonical_symbol_bytes(&symbol), kind), (symbol, fact)))
        })?;
        for (symbol, fact) in &declarations {
            let is_library = symbol.namespace == SymbolNamespace::Dependency;
            if is_library != matches!(fact, DeclaredFact::Library(_)) {
                return Err(format!("{symbol} has no entry of this kind"));
            }
            if is_library {
                module_path(symbol, SymbolNamespace::Dependency)?;
            }
        }
        let libraries = stated_libraries(&declarations);
        let own = package_identity.components.first();
        if own.is_some_and(|module| libraries.contains_key(module)) {
            return Err("it names itself as a library that it was built with".into());
        }
        let archive_digest = read_digest(cursor)?;
        let runtime_support_abi = cursor.read_str()?;
        let target_abi = read_digest(cursor)?;
        let imports = read_ascending(cursor, "imports", |cursor| {
            let name = cursor.read_str()?;
            Ok((name.clone(), name))
        })?;
        read_ascending(cursor, "annotations", |cursor| {
            let key = cursor.read_str()?;
            let length = cursor.read_len()?;
            cursor.read_exact(length)?;
            Ok((key, ()))
        })?;
        let fields = octets.len() - cursor.remaining();
        let hash = read_digest(cursor)?;
        if cursor.remaining() != 0 {
            return Err("octets follow its last field".into());
        }
        let mut sorted = CanonicalSink::new();
        encode_types(&types, &mut sorted);
        let digest = Sha256::new()
            .chain_update(&octets[..before_types])
            .chain_update(sorted.finish())
            .chain_update(&octets[after_types..fields])
            .finalize();
        if digest[..] != hash {
            return Err("its fields do not have its companion_hash".into());
        }
        Ok(Self {
            package_identity,
            core_semantic_hash,
            exports,
            types,
            records,
            modules: stated_modules(&declarations),
            libraries,
            declarations,
            archive_digest,
            runtime_support_abi,
            target_abi,
            imports,
            hash,
        })
    }

    /// The full names of the classes that the instances of this library can be of: those it
    /// states, and those of the libraries with which it was built. `env` has these already.
    fn classes(&self, env: &ElabEnv) -> Vec<String> {
        let stated = self.declarations.iter().filter_map(|(symbol, fact)| {
            let path = symbol.components.get(1..)?;
            matches!(fact, DeclaredFact::Class(_)).then(|| path.join("."))
        });
        let of_others = env.class_env.class_entries().filter(|class| {
            let id = class.projection.type_id;
            let library = env.module_state.library_names.get(&id);
            let library = library.and_then(library_of);
            library.is_some_and(|library| self.libraries.contains_key(library))
        });
        let of_others = of_others.map(|class| class.projection.owner_name.to_string());
        stated.chain(of_others).collect()
    }

    /// The name of `export` in the library `module`. The stable symbol is the package, then
    /// the module path or nothing, then the name of the declaration. An instance has the
    /// symbol of its class in front, which can be another module's.
    fn name(
        &self,
        export: &CompanionExport,
        module: &str,
        classes: &[String],
    ) -> Result<String, String> {
        let symbol = &export.symbol;
        let refused = || format!("{symbol} is no declaration of {module}");
        let [package, path @ .., last] = &symbol.components[..] else {
            return Err(refused());
        };
        let saved = export.saved_symbol();
        let mut entries = self.declarations.iter();
        let is_instance =
            entries.any(|(of, fact)| *of == saved && matches!(fact, DeclaredFact::Instance(_)));
        let classes = classes.iter().map(String::as_str);
        let of_instance = is_instance.then(|| instance_name(&saved, classes));
        let of_instance = of_instance.flatten();
        let is_own = match of_instance {
            Some(_) => {
                let declaring = self.modules.get(&saved);
                declaring.is_none_or(|declaring| declaring == module)
            }
            None => path.is_empty() || path.iter().map(String::as_str).eq(module.split('.')),
        };
        if symbol.namespace != SymbolNamespace::Declaration || package != module || !is_own {
            return Err(refused());
        }
        Ok(of_instance.unwrap_or_else(|| last.clone()))
    }

    /// Step 2 of section 6 for the libraries with which `module` was built, the one at
    /// `place` among those that are `named`: each comes before it, and is that very build.
    fn check_libraries(
        &self,
        module: &str,
        place: usize,
        named: &[(&String, [u8; 32])],
    ) -> Checked<()> {
        use LibraryImportCheck as Check;

        for (library, hash) in &self.libraries {
            let hash = hex(hash);
            let Some(at) = named.iter().position(|(path, _)| *path == library) else {
                let reason = format!(
                    "{module} was built with the library {library}, companion_hash {hash}; name \
                     it before {module}"
                );
                return Err((Check::Missing, reason));
            };
            let here = hex(&named[at].1);
            if here != hash {
                let reason = format!(
                    "{module} was built with the library {library} of companion_hash {hash}; this \
                     build has the one of {here}"
                );
                return Err((Check::Pin, reason));
            }
            if at > place {
                let reason = format!("name the library {library} before {module}");
                return Err((Check::Order, reason));
            }
        }
        Ok(())
    }
}

/// The name of a provider's package, or of a library in the table of another one, is the
/// path by which a program imports it, and stands in the names of the files.
fn module_path(symbol: &StableSymbol, namespace: SymbolNamespace) -> Result<String, String> {
    match &symbol.components[..] {
        [module]
            if symbol.namespace == namespace
                && module.split('.').all(|part| !part.is_empty())
                && !module.contains(['/', '\0']) =>
        {
            Ok(module.clone())
        }
        _ => Err(format!("{symbol} is no module path")),
    }
}
