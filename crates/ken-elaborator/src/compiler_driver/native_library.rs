//! A static library for other Ken programs
//! (`spec/40-runtime/49-library-artifact-contract.md`): an archive with one
//! adapter for each export whose values can cross, a saved export (46 section 1.3) for
//! each export, from which the kernel of the program that calls it can check it again,
//! and the companion file that binds them all. An export without an adapter is compiled
//! by the program, from its saved export.
//!
//! The companion file holds the fields of section 2.2 in their order and then the
//! 32 octets of `companion_hash`, which is the SHA-256 of all octets before it. The
//! provider's checked package is not supplied, only its three identities. Its saved
//! exports are what a consumer checks, and `companion_hash` is what it pins.

use std::path::PathBuf;

use ken_runtime::LibraryExportShape;
use sha2::{Digest, Sha256};

use super::library_effects::{
    described, encode_declarations, library_declarations, DeclarationTable,
};
use super::library_instances::{
    add_instances, instance_export, own_instances, unfound_instances, MissingInstance, OwnInstance,
};
use super::library_modules::{
    field_names, library_modules, meeting, stated_libraries, LibraryTable, ModuleTable,
};
use super::library_types::{
    export_type, is_type, is_type_definition, reached_from_types, ExportType,
};
use super::*;
use crate::ast::{self, Fixity, FixityAssoc};
use crate::checked_core::CanonicalSink;
use crate::saved_export::{
    is_of_prelude, is_own, library_of, saved_export_digest, write_saved_export, DeclaredNames,
    SavedExportError,
};

pub(super) const COMPANION_KIND: &str = "KenNativeLibraryCompanion";
pub(super) const COMPANION_VERSION: u64 = 8;
const COMPANION_SPEC_REF: &str = "spec/40-runtime/49-library-artifact-contract.md";
const NAME_KIND: &str = "KenNativeLibraryExportName";
const NAME_VERSION: u64 = 2;
const RUNTIME_SUPPORT_ABI: &str = "ken-runtime-support-abi-v0";

/// One export that the archive defines, as the companion lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeLibraryExport {
    pub symbol: StableSymbol,
    pub shape: LibraryExportShape,
    pub native_name: String,
    /// Of all octets of the export's file.
    pub saved_export_digest: [u8; 32],
    /// The one in force: `infixl 9` for an export without a declaration.
    pub fixity: Fixity,
}

/// One export without a native name: a type, or a value whose type section 4.1 does not
/// admit. No value of it crosses: a program that uses it compiles its checked body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedLibraryExport {
    pub symbol: StableSymbol,
    /// Of all octets of the export's file.
    pub saved_export_digest: [u8; 32],
    pub fixity: Fixity,
}

/// The fields of section 2.2, without annotations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeLibraryCompanion {
    pub package_identity: StableSymbol,
    pub core_semantic_hash: u64,
    pub artifact_hash: u64,
    /// In the order of the symbols' canonical encodings.
    pub exports: Vec<NativeLibraryExport>,
    /// In the same order.
    pub checked_exports: Vec<CheckedLibraryExport>,
    /// The type table (section 2.3): each public name that a program can use beside the
    /// exports, with the saved symbol of a data type, a constructor or a definition that
    /// is a type, or of anything that the module passes on from the prelude. By name.
    pub types: Vec<(String, StableSymbol)>,
    /// The field table (section 2.3): the saved symbol of each record that a program can
    /// meet, public or not, and the names of its fields in their order. By the octets of
    /// the symbol.
    pub records: Vec<(StableSymbol, Vec<String>)>,
    /// The declaration table (section 2.2): the effects of each export and of each
    /// declaration that a program can meet in its type, the path of the file module that
    /// declares it, where one does, and the premises of those that have any; which of all
    /// that the files hold is a class or an instance; and the `companion_hash` of each
    /// library with which this one was built. By the octets of the symbol, and then by the
    /// kind.
    pub declarations: Vec<(StableSymbol, DeclaredFact)>,
    pub native_archive_digest: [u8; 32],
    pub runtime_support_abi_identity: String,
    pub target_abi_identity: [u8; 32],
}

impl NativeLibraryCompanion {
    /// The libraries with which this one was built, by the path of their module, with the
    /// `companion_hash` of each.
    pub fn libraries(&self) -> BTreeMap<String, [u8; 32]> {
        stated_libraries(&self.declarations)
    }

    fn fields(&self) -> Vec<u8> {
        let mut out = CanonicalSink::new();
        out.str(COMPANION_KIND);
        out.u64(COMPANION_VERSION);
        out.str(PRODUCER);
        out.str(COMPANION_SPEC_REF);
        self.package_identity.encode(&mut out);
        out.u64(self.core_semantic_hash);
        out.u64(self.artifact_hash);
        out.str(ken_runtime::LIBRARY_ABI_PROFILE_ID);
        out.seq_len(self.exports.len());
        for export in &self.exports {
            export.symbol.encode(&mut out);
            encode_shape(&export.shape, &mut out);
            out.str(&export.native_name);
            out.raw(&export.saved_export_digest);
            encode_fixity(export.fixity, &mut out);
        }
        out.seq_len(self.checked_exports.len());
        for export in &self.checked_exports {
            export.symbol.encode(&mut out);
            out.raw(&export.saved_export_digest);
            encode_fixity(export.fixity, &mut out);
        }
        encode_types(&self.types, &mut out);
        encode_records(&self.records, &mut out);
        encode_declarations(&self.declarations, &mut out);
        out.raw(&self.native_archive_digest);
        out.str(&self.runtime_support_abi_identity);
        out.raw(&self.target_abi_identity);
        out.seq_len(ken_runtime::LIBRARY_IMPORT_SET.len());
        for name in ken_runtime::LIBRARY_IMPORT_SET {
            out.str(name);
        }
        out.seq_len(0);
        out.finish()
    }

    /// What a program that imports the library expects.
    pub fn companion_hash(&self) -> [u8; 32] {
        Sha256::digest(self.fields()).into()
    }

    /// The octets of the companion file.
    pub fn octets(&self) -> Vec<u8> {
        let mut octets = self.fields();
        octets.extend(self.companion_hash());
        octets
    }
}

pub(super) fn encode_types(types: &[(String, StableSymbol)], out: &mut CanonicalSink) {
    out.seq_len(types.len());
    for (name, symbol) in types {
        out.str(name);
        symbol.encode(out);
    }
}

fn encode_records(records: &[(StableSymbol, Vec<String>)], out: &mut CanonicalSink) {
    out.seq_len(records.len());
    for (symbol, fields) in records {
        symbol.encode(out);
        out.seq_len(fields.len());
        fields.iter().for_each(|field| out.str(field));
    }
}

/// The key of a library in the declaration table, and in the checked package of what is
/// linked with it.
pub(super) fn library_key(module: &str) -> StableSymbol {
    StableSymbol::new(SymbolNamespace::Dependency, vec![module.to_string()])
}

/// Binds the field table to the native names, since nothing that the kernel checks has
/// the name of a field.
pub(super) fn records_digest(records: &[(StableSymbol, Vec<String>)]) -> [u8; 32] {
    let mut out = CanonicalSink::new();
    encode_records(records, &mut out);
    Sha256::digest(out.finish()).into()
}

fn encode_shape(shape: &LibraryExportShape, out: &mut CanonicalSink) {
    out.seq_len(shape.arguments.len());
    for ty in shape.arguments.iter().chain([&shape.result]) {
        out.str(&ty.name);
    }
}

fn encode_fixity(fixity: Fixity, out: &mut CanonicalSink) {
    out.str(fixity_word(fixity.associativity));
    out.u64(fixity.precedence.into());
}

pub(super) fn fixity_word(associativity: FixityAssoc) -> &'static str {
    match associativity {
        FixityAssoc::Left => "infixl",
        FixityAssoc::Right => "infixr",
        FixityAssoc::NonAssociative => "infix",
    }
}

/// The export's Global symbol (section 3).
pub(super) fn native_name(
    package_identity: &StableSymbol,
    core_semantic_hash: u64,
    symbol: &StableSymbol,
    shape: &LibraryExportShape,
    records_digest: &[u8; 32],
) -> String {
    let mut out = CanonicalSink::new();
    out.str(NAME_KIND);
    out.u64(NAME_VERSION);
    out.str(ken_runtime::LIBRARY_ABI_PROFILE_ID);
    package_identity.encode(&mut out);
    out.u64(core_semantic_hash);
    symbol.encode(&mut out);
    encode_shape(shape, &mut out);
    out.raw(records_digest);
    format!("ken_lib_v1_{}", hex(&Sha256::digest(out.finish())))
}

pub(super) fn hex(octets: &[u8]) -> String {
    octets.iter().map(|octet| format!("{octet:02x}")).collect()
}

/// Covers every layout that a library shares with the program that links it.
pub(super) fn runtime_support_abi_identity() -> String {
    let mut out = CanonicalSink::new();
    for (name, value) in ken_runtime::library_abi::library_abi_facts() {
        out.str(&name);
        out.u64(value);
    }
    format!(
        "{RUNTIME_SUPPORT_ABI}:{}",
        hex(&Sha256::digest(out.finish()))
    )
}

#[derive(Clone, Debug)]
pub struct NativeLibraryBuildOutput {
    pub archive_path: PathBuf,
    pub companion_path: PathBuf,
    /// In the order of the companion's entries.
    pub saved_export_paths: Vec<PathBuf>,
    pub companion: NativeLibraryCompanion,
    /// The exports that a program compiles itself, with the reason why section 4.1 does
    /// not admit the type of each. In the order of the companion's entries, and without the
    /// instances, which are never linked.
    pub compiled_by_programs: Vec<(String, String)>,
    /// The public types that the type table leaves out, by name.
    pub unnamed_types: Vec<UnnamedType>,
    /// The names in the request that are the prelude's, which every program has.
    pub of_prelude: Vec<String>,
    /// The introductions of the propositions in the type table. A program that imports the
    /// library has the proposition's name and not these.
    pub missing_introductions: Vec<MissingIntroduction>,
    /// The library's instances of public classes that a program has, and that a `where` in
    /// it does not find.
    pub unfound_instances: Vec<MissingInstance>,
    /// Those that the library does not bring.
    pub missing_instances: Vec<MissingInstance>,
    pub open_obligation_reports: Vec<String>,
    /// Present if it was asked for.
    pub resolution_report: Option<String>,
}

/// An introduction such as `Proof.intro` of a proposition that a library makes public.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissingIntroduction {
    pub name: String,
    /// The module from which a program can import it, if it is not the library's own.
    pub module: Option<String>,
}

/// A public type that a program which imports the library cannot name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnnamedType {
    pub name: String,
    pub reason: UnnamedReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnnamedReason {
    NotReached,
    Assumed,
}

impl fmt::Display for UnnamedType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.reason {
            UnnamedReason::NotReached => "no export has it in its type",
            UnnamedReason::Assumed => "it is assumed and has no definition",
        };
        write!(f, "{}: {reason}", self.name)
    }
}

/// Build `lib<package>.a`, `<package>.kenlib` and one `<package>.<export>.kenexport`
/// for each export in `output_dir`. Each of `exports` is the name of a `pub`
/// declaration of the source. Nothing is written before everything is built and the
/// archive has been read back and accepted. The companion is written last, so it
/// never names a file that is not there.
pub fn build_native_library(
    package_name: &str,
    library: ElaboratedNativeProgramV1,
    exports: &[String],
    output_dir: &Path,
    report: bool,
) -> Result<NativeLibraryBuildOutput, NativeProgramBuildError> {
    require_native_package_name(package_name)?;
    if library
        .libraries
        .companion_hashes()
        .contains_key(package_name)
    {
        return Err(NativeProgramBuildError::LibraryExport {
            name: package_name.to_string(),
            reason: "a library of this name is among those that it is built with".into(),
        });
    }
    let names = DeclaredNames::of(&library.env).map_err(unnamed)?;
    let instances = own_instances(&library, &names).map_err(unnamed)?;
    let (mut roots, of_prelude) = library_roots(&library, &names, &instances, exports)?;
    let missing_instances = add_instances(&library, &names, &mut roots)?;
    let exports = roots.iter().map(|root| root.id).collect::<Vec<_>>();
    let ProgramNames {
        types,
        records,
        modules,
        unnamed: unnamed_types,
        missing_introductions,
    } = program_names(&library, &names, &exports).map_err(unnamed)?;
    let hashes = library.libraries.companion_hashes();
    let facts = stated_declarations(&library, &names, &exports, &modules, hashes)?;
    let unfound_instances =
        unfound_instances(&library, &names, &instances, &facts).map_err(unnamed)?;
    let records_digest = records_digest(&records);
    let ElaboratedNativeProgramV1 {
        env,
        sources,
        declarations,
        examples,
        example_ids,
        selection: _,
        libraries,
    } = library;
    let resolution_report = report
        .then(|| {
            crate::resolution_report::resolution_report(&env, &declarations, "native-build", None)
        })
        .transpose()
        .map_err(CompilerDriverError::Elaboration)
        .map_err(NativeProgramBuildError::Driver)?;
    // The same declarations as in the package of a program.
    let mut admitted = declarations
        .iter()
        .flat_map(ElabResult::admitted_ids)
        .chain(
            env.env
                .decls()
                .map(Decl::id)
                .filter(|id| !example_ids.contains(id)),
        )
        .collect::<Vec<_>>();
    admitted.sort();
    admitted.dedup();
    let obligations = PackageObligations::of(&declarations, &examples);
    let mut results = declarations;
    results.extend(examples);
    let open_obligation_reports = crate::render_open_obligations_of_run(&env, &results);
    let manifest = CompilerManifest::new(package_name, Vec::new());
    let emit = |native: Option<Vec<u8>>, libraries: &ImportedLibraries| {
        emit_package_with_libraries(
            &manifest,
            &sources,
            &env,
            &admitted,
            &obligations,
            &example_ids,
            native,
            libraries,
            None,
        )
        .map_err(NativeProgramBuildError::Driver)
    };
    // The library's identity is the source's meaning alone. The package that is
    // compiled also names the native primitives and what other libraries define, and
    // later the compiler's plans.
    let provider = emit(None, &ImportedLibraries::default())?;
    let package = emit(Some(b"KenNativeLibraryV0".to_vec()), &libraries)?;
    let (mut symbols, mut symbol_table) = stable_symbols_for_env(package_name, &env, true)
        .map_err(NativeProgramBuildError::Driver)?;
    let constructor_digests = constructor_digests(
        &provider.header.package_identity,
        &env,
        &symbols,
        &libraries,
    )
    .map_err(NativeProgramBuildError::Driver)?;
    libraries.name(&mut symbols, &mut symbol_table);

    // The order of the companion's entries, for everything that is written.
    roots.sort_by_cached_key(|root| {
        let symbol = symbols.get(&root.id).map(canonical_symbol_bytes);
        (!matches!(root.form, ExportForm::Linked(..)), symbol)
    });
    let mut listed = Vec::with_capacity(roots.len());
    let (mut checked_exports, mut compiled_by_programs) = (Vec::new(), Vec::new());
    let mut files = Vec::with_capacity(roots.len() + 2);
    let mut objects = Vec::with_capacity(roots.len());
    for LibraryRoot {
        name,
        id,
        form,
        saved,
    } in roots
    {
        let symbol = symbols
            .get(&id)
            .cloned()
            .ok_or(NativeProgramBuildError::Driver(
                CompilerDriverError::MissingStableSymbol { id },
            ))?;
        let saved_export_digest = saved_export_digest(&saved);
        let fixity = env.fixities.get(&id).copied().unwrap_or(Fixity::DEFAULT);
        files.push((
            output_dir.join(saved_export_file_name(package_name, &name)),
            saved,
        ));
        let (ExportType { shape, .. }, body) = match form {
            ExportForm::Linked(ty, body) => (ty, body),
            ExportForm::Compiled(_) | ExportForm::Instance | ExportForm::Type => {
                checked_exports.push(CheckedLibraryExport {
                    symbol,
                    saved_export_digest,
                    fixity,
                });
                if let ExportForm::Compiled(reason) = form {
                    compiled_by_programs.push((name, reason));
                }
                continue;
            }
        };
        let root = NativeRoot {
            id,
            symbol: symbol.clone(),
            kind: CompilerTargetKind::Library,
            body: Some(body),
        };
        let native_name = native_name(
            &provider.header.package_identity,
            provider.core_semantic_hash,
            &symbol,
            &shape,
            &records_digest,
        );
        let object = with_way_back(|one| {
            let closure = normalize_native_closure(
                &manifest,
                &env,
                &package,
                &symbols,
                &symbol_table,
                &root,
                &libraries,
                one,
            )?;
            let mut program = erase_library_export(&manifest, &name, &symbol, &shape, closure)?;
            program.erased_core.metadata.constructor_digests = Some(constructor_digests.clone());
            program.erased_core.metadata.library_functions = libraries.runtime_functions();
            let target = symbol.to_string();
            ken_runtime::emit_library_export_object(&program, &target, &native_name, &shape)
                .map_err(NativeProgramBuildError::Packaging)
        })?;
        objects.push((native_name.clone(), object));
        listed.push(NativeLibraryExport {
            symbol,
            shape,
            native_name,
            saved_export_digest,
            fixity,
        });
    }
    let archive = ken_runtime::build_library_archive(objects, &libraries.native_names())
        .map_err(NativeProgramBuildError::Packaging)?;
    let companion = NativeLibraryCompanion {
        package_identity: provider.header.package_identity.clone(),
        core_semantic_hash: provider.core_semantic_hash,
        artifact_hash: provider.artifact_hash,
        exports: listed,
        checked_exports,
        types,
        records,
        declarations: facts,
        native_archive_digest: Sha256::digest(&archive).into(),
        runtime_support_abi_identity: runtime_support_abi_identity(),
        target_abi_identity: ken_runtime::NATIVE_TARGET_ABI_MANIFEST_HASH,
    };
    let saved_export_paths = files.iter().map(|(path, _)| path.clone()).collect();
    let archive_path = output_dir.join(format!("lib{package_name}.a"));
    let companion_path = output_dir.join(format!("{package_name}.kenlib"));
    files.push((archive_path.clone(), archive));
    files.push((companion_path.clone(), companion.octets()));
    write_all_or_none(output_dir, &files).map_err(|error| {
        NativeProgramBuildError::Driver(CompilerDriverError::Io(format!(
            "cannot write the library to {}: {error}",
            output_dir.display()
        )))
    })?;
    Ok(NativeLibraryBuildOutput {
        archive_path,
        companion_path,
        saved_export_paths,
        companion,
        compiled_by_programs,
        unnamed_types,
        of_prelude,
        missing_introductions,
        unfound_instances,
        missing_instances,
        open_obligation_reports,
        resolution_report,
    })
}

/// The name of an operator may hold a `/`. What is no letter, digit, `_` or `'` is
/// written as `%` and two hexadecimal digits for each octet, so two exports never
/// have the same file.
pub(super) fn saved_export_file_name(package_name: &str, export: &str) -> String {
    let export = export
        .chars()
        .map(|c| match c {
            c if c.is_alphanumeric() || c == '_' || c == '\'' => c.to_string(),
            c => c.to_string().bytes().map(|b| format!("%{b:02x}")).collect(),
        })
        .collect::<String>();
    format!("{package_name}.{export}.kenexport")
}

/// After an error nothing that was written is left, the file that was begun
/// included. A file that could not be opened was not touched and stays.
fn write_all_or_none(directory: &Path, files: &[(PathBuf, Vec<u8>)]) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let mut begun = Vec::with_capacity(files.len());
    let written = files.iter().try_for_each(|(path, octets)| {
        let mut file = std::fs::File::create(path)?;
        begun.push(path);
        std::io::Write::write_all(&mut file, octets)
    });
    if written.is_err() {
        for path in begun {
            let _ = std::fs::remove_file(path);
        }
    }
    written
}

pub(super) enum ExportForm {
    /// The type, and `λx1 .. xn. body x1 .. xn`, so that the erased callable takes as many
    /// arguments as the checked type says.
    Linked(ExportType, Term),
    /// Why section 4.1 does not admit the type.
    Compiled(String),
    /// It is the instance of a class, and a pair for the kernel. No value of one crosses.
    Instance,
    /// It is a type, and has no code.
    Type,
}

pub(super) struct LibraryRoot {
    pub(super) name: String,
    pub(super) id: GlobalId,
    pub(super) form: ExportForm,
    /// The checked declaration and everything that it depends on.
    pub(super) saved: Vec<u8>,
}

pub(super) fn unnamed(error: SavedExportError) -> NativeProgramBuildError {
    NativeProgramBuildError::Driver(CompilerDriverError::Elaboration(ElabError::Internal(
        format!("a declaration of the library has no name: {error}"),
    )))
}

/// What the companion says of names beside the exports (section 2.3).
struct ProgramNames {
    types: Vec<(String, StableSymbol)>,
    records: Vec<(StableSymbol, Vec<String>)>,
    modules: ModuleTable,
    unnamed: Vec<UnnamedType>,
    missing_introductions: Vec<MissingIntroduction>,
}

/// From what the types of the exports reach: the types and constructors that the module
/// makes public, the fields of every record, and the file modules. Of the prelude, the
/// names alone that the module passes on.
fn program_names(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    exports: &[GlobalId],
) -> Result<ProgramNames, SavedExportError> {
    let env = &library.env;
    let of_module = |_: &StableSymbol, id| env.module_state.declaring_module(id).is_some();
    let instances = env.class_env.instance_ids();
    let modules = library_modules(env, &meeting(env, names, exports, &instances, of_module)?);
    let mut reached = reached_from_types(env, names, exports.iter().copied())?;
    reached.retain(|symbol, _| !is_of_prelude(symbol));
    let globals = crate::names_by_id(&env.globals);
    let ids = reached.values().copied().collect::<BTreeSet<_>>();
    let (mut types, mut unnamed) = (BTreeMap::new(), BTreeMap::new());
    let mut missing_introductions = Vec::new();
    for (name, id) in public_ids(library) {
        let symbol = names.symbol(*id)?;
        if is_of_prelude(symbol) {
            types.insert(name.clone(), symbol.clone());
            continue;
        }
        let family = env.env.constructor(*id).map(|(family, _)| family.id);
        let ty = family.unwrap_or(*id);
        if !is_type(env, ty) {
            continue;
        }
        let reason = if !ids.contains(&ty) {
            UnnamedReason::NotReached
        } else if env.env.inductive(ty).is_none() && !is_type_definition(env, ty) {
            UnnamedReason::Assumed
        } else {
            // A module can pass on a proposition of another one, which has introductions
            // under its name there.
            let canonical = globals.get(id).unwrap_or(name);
            let module = env.module_state.declaring_module(*id);
            let module = module.filter(|module| Some(*module) != module_of(library));
            let introductions = env.module_state.introductions_of(canonical).iter();
            missing_introductions.extend(introductions.map(|intro| MissingIntroduction {
                name: format!("{name}.{intro}"),
                module: module.map(str::to_string),
            }));
            types.insert(name.clone(), symbol.clone());
            continue;
        };
        if family.is_none() {
            let name = name.clone();
            unnamed.insert(name.clone(), UnnamedType { name, reason });
        }
    }
    missing_introductions.sort();
    let mut records = Vec::new();
    for (symbol, id) in reached.into_iter().filter(|(symbol, _)| is_own(symbol)) {
        if let Some(fields) = field_names(env, id) {
            records.push((symbol, fields));
        }
    }
    records.sort_by_cached_key(|(symbol, _)| canonical_symbol_bytes(symbol));
    Ok(ProgramNames {
        types: types.into_iter().collect(),
        records,
        modules,
        unnamed: unnamed.into_values().collect(),
        missing_introductions,
    })
}

pub(super) fn stated_declarations(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    exports: &[GlobalId],
    modules: &ModuleTable,
    libraries: &LibraryTable,
) -> Result<DeclarationTable, NativeProgramBuildError> {
    let env = &library.env;
    let described = described(env, names, exports).map_err(unnamed)?;
    let all = names.reached(&env.env, exports.iter().copied());
    let own = all.map_err(unnamed)?.into_iter();
    let own = own.filter(|(symbol, _)| is_own(symbol));
    let contained = own.map(|(symbol, (id, _))| (symbol, id)).collect();
    let table = library_declarations(
        env, names, exports, &described, &contained, modules, libraries,
    );
    table.map_err(|(symbol, reason)| NativeProgramBuildError::LibraryExport {
        name: symbol.components.last().cloned().unwrap_or_default(),
        reason,
    })
}

/// The path of the library's module, if it was loaded by one.
pub(super) fn module_of(library: &ElaboratedNativeProgramV1) -> Option<&str> {
    match &library.selection {
        NativeMainSelection::Isolated => None,
        NativeMainSelection::LoadedUnit(entry) => Some(entry),
    }
}

/// The public names of the library's module, passed-on ones among them.
pub(super) fn public_ids(
    library: &ElaboratedNativeProgramV1,
) -> impl Iterator<Item = (&String, &GlobalId)> {
    library.env.module_state.public_ids(module_of(library))
}

/// The exports, and the requested names that the module passes on from the prelude.
fn library_roots(
    library: &ElaboratedNativeProgramV1,
    names: &DeclaredNames,
    instances: &[OwnInstance],
    exports: &[String],
) -> Result<(Vec<LibraryRoot>, Vec<String>), NativeProgramBuildError> {
    let refuse = |name: &str, reason: String| NativeProgramBuildError::LibraryExport {
        name: name.to_string(),
        reason,
    };
    let env = &library.env;
    let mut visible = BTreeMap::new();
    for source in &library.sources {
        let text = if source.name.ends_with(".ken.md") {
            crate::literate::extract_ken_md(&source.text).map(|parts| parts.source)
        } else {
            Ok(source.text.clone())
        };
        let declarations = text
            .and_then(|text| crate::parser::parse_decls(&text))
            .map_err(CompilerDriverError::Elaboration)
            .map_err(NativeProgramBuildError::Driver)?;
        // An instance has the name of its class there.
        let named = declarations.iter().filter(|decl| {
            !matches!(
                decl,
                ast::Decl::InstanceDecl { .. } | ast::Decl::DeriveDecl { .. }
            )
        });
        visible.extend(named.map(|decl| (decl.name().to_string(), decl.is_pub())));
    }
    let passed_on = public_ids(library).collect::<BTreeMap<_, _>>();
    let mut roots = Vec::<LibraryRoot>::with_capacity(exports.len());
    let mut of_prelude = Vec::new();
    for name in exports {
        if env
            .boundary_header()
            .is_some_and(|header| header.kind == crate::BoundaryKind::Program)
        {
            return Err(refuse(
                name,
                "its source is a program, not a library".into(),
            ));
        }
        if roots.iter().any(|root| root.name == *name) || of_prelude.contains(name) {
            return Err(refuse(name, "it is named twice".into()));
        }
        match visible.get(name) {
            Some(true) => {}
            Some(false) => return Err(refuse(name, "it is not declared `pub`".into())),
            None => {
                if let Some(instance) = instances.iter().find(|i| i.name == *name) {
                    if !instance.is_public {
                        return Err(refuse(name, "its class is not declared `pub`".into()));
                    }
                    let export = instance_export(library, names, instance);
                    roots.push(export.map_err(|reason| refuse(name, reason))?);
                    continue;
                }
                let id = passed_on.get(name).copied().copied();
                let symbol = id.map(|id| names.symbol(id)).transpose().map_err(unnamed)?;
                if symbol.is_some_and(is_of_prelude) {
                    of_prelude.push(name.clone());
                    continue;
                }
                let module = id.and_then(|id| env.module_state.declaring_module(id));
                let owner = match (module, symbol.and_then(library_of)) {
                    (Some(module), _) => Some(format!("the module {module}")),
                    (None, library) => library.map(|library| format!("the library {library}")),
                };
                let reason = match owner {
                    Some(owner) => {
                        format!("{owner} declares it, from which a program can import it")
                    }
                    None => "the source does not declare it".to_string(),
                };
                return Err(refuse(name, reason));
            }
        }
        let qualified = match &library.selection {
            NativeMainSelection::Isolated => name.clone(),
            NativeMainSelection::LoadedUnit(entry) => format!("{entry}.{name}"),
        };
        let declared = library
            .declarations
            .iter()
            .find(|result| result.name == qualified)
            .and_then(|result| env.env.lookup(result.def_id));
        let (id, level_params) = match declared {
            Some(Decl::Transparent {
                id, level_params, ..
            }) => (*id, level_params),
            Some(Decl::Inductive(family)) => (family.id, &family.level_params),
            _ => return Err(refuse(name, "it has no body".into())),
        };
        if !level_params.is_empty() {
            return Err(refuse(name, "it is polymorphic".into()));
        }
        // The program that imports the library reads the name from the symbol.
        let symbol = names.symbol(id).map_err(unnamed)?;
        if symbol.components.last() != Some(name) {
            return Err(refuse(name, "the prelude has a declaration of this name".into()));
        }
        let form = match declared {
            Some(Decl::Transparent { ty, body, .. }) if !is_type(env, id) => {
                match export_type(env, names, ty, body) {
                    Ok(ty) => {
                        let body = eta_long(&ty, body);
                        ExportForm::Linked(ty, body)
                    }
                    Err(reason) => ExportForm::Compiled(reason),
                }
            }
            _ => ExportForm::Type,
        };
        let saved = write_saved_export(env, id)
            .map_err(|error| refuse(name, format!("it cannot be saved: {error}")))?;
        roots.push(LibraryRoot {
            name: name.clone(),
            id,
            form,
            saved,
        });
    }
    match of_prelude.first() {
        Some(name) if roots.is_empty() => Err(refuse(
            name,
            "every program has it from the prelude, and no other export is named".into(),
        )),
        _ => Ok((roots, of_prelude)),
    }
}

fn eta_long(ty: &ExportType, body: &Term) -> Term {
    // The body is closed, so no index in it moves.
    let applied = (0..ty.arguments.len()).rev().map(Term::var);
    ty.function(applied.fold(body.clone(), Term::app))
}

/// The runtime program of one export: the way of an ordinary target, since a
/// function whose values cross has no host root.
fn erase_library_export(
    manifest: &CompilerManifest,
    name: &str,
    symbol: &StableSymbol,
    shape: &LibraryExportShape,
    closure: NormalizedNativeClosure,
) -> Result<ken_runtime::RuntimeProgram, NativeProgramBuildError> {
    let refuse = |reason: &str| NativeProgramBuildError::LibraryExport {
        name: name.to_string(),
        reason: reason.to_string(),
    };
    if !closure.bracket_regions.is_empty() {
        return Err(refuse("it opens a host resource"));
    }
    let (mut program, plan) = crate::erasure::erase_checked_package_for_target_with_oriented_plan(
        &closure.package,
        closure.closure.reachable_declarations.iter(),
        symbol,
        closure.recursive_invocation_templates,
        closure.computational_ih_slot_templates,
        closure.computational_ih_call_templates,
    )
    .map_err(NativeProgramBuildError::Erasure)?;
    embed_oriented_plan(manifest, closure.package, &plan, &mut program)?;
    let callable = program
        .declarations
        .iter()
        .find_map(|declaration| match &declaration.kind {
            ken_runtime::RuntimeDeclarationKind::Transparent {
                body: ken_runtime::RuntimeExpr::Closure { params, .. },
            } if declaration.symbol == symbol.to_string() => Some(params.len()),
            _ => None,
        });
    if callable != Some(shape.arguments.len()) {
        return Err(refuse(
            "its compiled form does not take its arguments at once",
        ));
    }
    retain_trust_of_declarations(&mut program);
    Ok(program)
}

#[cfg(test)]
mod tests;
