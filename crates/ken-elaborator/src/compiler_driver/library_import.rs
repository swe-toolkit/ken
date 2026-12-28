//! A program that calls separately compiled libraries
//! (`spec/40-runtime/49-library-artifact-contract.md` sections 6 and 7).
//!
//! The build request names a library by its companion file and the `companion_hash`
//! that the program's author expects. Everything else follows from that one value:
//! it covers the digests of the archive and of the saved exports. All checks run
//! before the program is elaborated, and nothing is linked after a refusal.
//!
//! The exports are checked declarations of the program's own kernel, transparent
//! like any other. Only the native build treats them as what another object defines:
//! there each one is a primitive operation with the export's native name.

use std::path::PathBuf;

use ken_kernel::Decl;
use ken_runtime::{LibraryExportShape, LibraryFunctions};
use sha2::{Digest, Sha256};

use super::native_library::{
    export_shape, fixity_word, hex, native_name, runtime_support_abi_identity,
    saved_export_file_name, COMPANION_KIND, COMPANION_VERSION,
};
use super::*;
use crate::ast::{Fixity, FixityAssoc};
use crate::checked_core::{decode_stable_symbol, CanonicalCursor};
use crate::saved_export::{Assumption, LibraryReader};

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
    functions: BTreeMap<GlobalId, (String, LibraryExportShape)>,
    /// `companion_hash` in hexadecimal by module path.
    dependencies: BTreeMap<String, String>,
    archives: Vec<Vec<u8>>,
    checked: Vec<CheckedExport>,
}

#[derive(Clone, Debug)]
struct CheckedExport {
    symbol: StableSymbol,
    assumptions: Vec<StableSymbol>,
}

impl ImportedLibraries {
    pub(super) fn is_empty(&self) -> bool {
        self.dependencies.is_empty()
    }

    pub(super) fn archives(&self) -> &[Vec<u8>] {
        &self.archives
    }

    pub(super) fn gives(&self, id: GlobalId) -> bool {
        self.functions.contains_key(&id)
    }

    pub(super) fn ids(&self) -> impl Iterator<Item = GlobalId> + '_ {
        self.functions.keys().copied()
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
        self.functions.values().cloned().collect()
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

    /// The operations, and the libraries as the package's dependencies.
    pub(super) fn describe(&self, semantic: &mut CheckedCoreSemanticInputs) {
        for (name, _) in self.functions.values() {
            let symbol = StableSymbol::primitive(name.clone());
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
            let symbol = StableSymbol::new(SymbolNamespace::Dependency, vec![module.clone()]);
            semantic.symbols.insert(symbol.clone());
            semantic
                .dependency_semantic_hashes
                .insert(symbol, format!("companion-sha256:{hash}"));
        }
    }

    /// `term`, a normalized body, with every call that has too few arguments written
    /// as one of `λa. λb. f a b`, or `None` if it has no such call. The arguments stay
    /// where they are. The result is to be normalized again: that decides, as for any
    /// function of the program, what is computed before the function is passed on.
    pub(super) fn write_out_calls(&self, term: &Term, env: &ElabEnv) -> Option<Term> {
        self.lacks_arguments(term)
            .then(|| self.written_out(term, env))
    }

    /// The function and the number of arguments of a call.
    fn called(&self, term: &Term) -> Option<(&LibraryExportShape, usize)> {
        let (mut head, mut given) = (term, 0);
        while let Term::App(callee, _) = head {
            (head, given) = (callee, given + 1);
        }
        let Term::Const { id, .. } = head else {
            return None;
        };
        let (_, shape) = self.functions.get(id)?;
        Some((shape, given))
    }

    /// Whether `term` has a call of an export without all of its arguments.
    pub(super) fn lacks_arguments(&self, term: &Term) -> bool {
        if self.functions.is_empty() {
            return false;
        }
        match self.called(term) {
            Some((shape, given)) if given < shape.arguments.len() => return true,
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

    fn written_out(&self, term: &Term, env: &ElabEnv) -> Term {
        let Some((shape, given)) = self.called(term) else {
            return map_children(term, &mut |child| self.written_out(child, env));
        };
        let mut arguments = Vec::with_capacity(given);
        let mut head = term;
        while let Term::App(callee, argument) = head {
            arguments.push(self.written_out(argument, env));
            head = callee;
        }
        let callee = if given < shape.arguments.len() {
            let ty = |scalar| super::native_library::scalar_type(env, scalar);
            let count = shape.arguments.len();
            let call = (0..count)
                .rev()
                .map(Term::var)
                .fold(head.clone(), Term::app);
            let argument = |body, scalar: &_| Term::lam(ty(*scalar), body);
            let function = shape.arguments.iter().rev().fold(call, argument);
            let argument = |result, scalar: &_| Term::pi(ty(*scalar), result);
            let its_type = shape
                .arguments
                .iter()
                .rev()
                .fold(ty(shape.result), argument);
            Term::Ascript(Box::new(function), Box::new(its_type))
        } else {
            head.clone()
        };
        arguments.into_iter().rev().fold(callee, Term::app)
    }

    /// The three lanes of section 7.3.
    pub(super) fn trust_report(&self) -> String {
        let mut text = String::from("checked package facts\n");
        for export in &self.checked {
            text += &format!(
                "  {}: admitted again by this kernel with its closure\n",
                export.symbol
            );
            for assumption in &export.assumptions {
                text += &format!("    assumes {assumption}\n");
            }
        }
        for (module, hash) in &self.dependencies {
            text += &format!("  {module}: companion_hash {hash}, archive digest compared\n");
        }
        text += "tested native behavior\n  none: this build ran nothing\n";
        text += "unavailable\n";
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

/// The checks of section 6 for each library in turn. Its exports are then loaded
/// modules of `env`, which must not hold any source of the program yet.
pub fn import_libraries(
    env: &mut ElabEnv,
    imports: &[LibraryImport],
) -> Result<ImportedLibraries, NativeProgramBuildError> {
    let mut libraries = ImportedLibraries::default();
    for import in imports {
        import_library(env, import, &mut libraries).map_err(|(check, reason)| {
            NativeProgramBuildError::LibraryImport {
                library: import.companion.display().to_string(),
                check,
                reason,
            }
        })?;
    }
    Ok(libraries)
}

fn import_library(
    env: &mut ElabEnv,
    import: &LibraryImport,
    libraries: &mut ImportedLibraries,
) -> Checked<()> {
    use LibraryImportCheck as Check;

    let octets = std::fs::read(&import.companion).map_err(at(Check::Companion))?;
    let companion = Companion::read(&octets).map_err(at(Check::Companion))?;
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
    let folder = import.companion.parent().unwrap_or(Path::new(""));
    let module = companion.module().map_err(at(Check::Companion))?;

    let names = companion
        .exports
        .iter()
        .map(|export| export.name(&module))
        .collect::<Result<Vec<_>, _>>()
        .map_err(at(Check::SavedExport))?;
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        return Err((Check::SavedExport, "two exports have one name".into()));
    }
    let mut reader = LibraryReader::new(env).map_err(at(Check::SavedExport))?;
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
        // What the prelude of this program assumes, it assumes already.
        let foreign = |assumption: &&Assumption| assumption.symbol.components[0] != "prelude";
        if let Some(assumption) = assumptions.iter().find(foreign) {
            return Err((
                Check::Trust,
                format!(
                    "{} rests on {} : {}, which nobody proved",
                    export.symbol,
                    assumption.symbol,
                    reader.statement(assumption)
                ),
            ));
        }
        roots.push(root);
        libraries.checked.push(CheckedExport {
            symbol: export.symbol.clone(),
            assumptions: assumptions.into_iter().map(|a| a.symbol).collect(),
        });
    }
    let (admitted, literals) = reader.finish();
    let before = env.env.decls().count();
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

    let mut shapes = Vec::with_capacity(roots.len());
    for (export, root) in companion.exports.iter().zip(&roots) {
        let checked = match env.env.lookup(*root) {
            Some(Decl::Transparent {
                ty, level_params, ..
            }) if level_params.is_empty() => export_shape(env, ty),
            _ => Err("it is not a function with a body".to_string()),
        };
        let shape = checked
            .and_then(|shape| {
                let spelled = shape.arguments.iter().chain([&shape.result]);
                if spelled.map(|scalar| scalar.as_str()).eq(&export.shape) {
                    Ok(shape)
                } else {
                    Err("the companion gives another shape".to_string())
                }
            })
            .map_err(|reason| (Check::Shape, format!("{}: {reason}", export.symbol)))?;
        shapes.push(shape);
    }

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
    for (export, shape) in companion.exports.iter().zip(&shapes) {
        let derived = native_name(
            &companion.package_identity,
            companion.core_semantic_hash,
            &export.symbol,
            shape,
        );
        if derived != export.native_name {
            return refused("a native name is not the one of its export");
        }
    }
    let native_names = companion
        .exports
        .iter()
        .map(|export| export.native_name.as_str())
        .collect::<Vec<_>>();
    ken_runtime::check_library_archive(&archive, &native_names).map_err(at(Check::Abi))?;

    let fixities = companion.exports.iter().map(|export| export.fixity);
    let exports = names.into_iter().zip(roots.iter().copied()).zip(fixities);
    let exports = exports.map(|((name, id), fixity)| (name, id, fixity));
    let exports = exports.collect::<Vec<_>>();
    let results = declared_since(env, before, &module, &exports);
    crate::modules::install_library_unit(env, &module, &exports, results)
        .map_err(at(Check::Companion))?;
    for ((export, shape), root) in companion.exports.into_iter().zip(shapes).zip(roots) {
        libraries
            .functions
            .insert(root, (export.native_name, shape));
    }
    libraries.dependencies.insert(module, hex(&companion.hash));
    libraries.archives.push(archive);
    Ok(())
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
struct Companion {
    package_identity: StableSymbol,
    core_semantic_hash: u64,
    exports: Vec<CompanionExport>,
    archive_digest: [u8; 32],
    runtime_support_abi: String,
    target_abi: [u8; 32],
    imports: Vec<String>,
    hash: [u8; 32],
}

struct CompanionExport {
    symbol: StableSymbol,
    /// The spelled types, the answer's last.
    shape: Vec<String>,
    native_name: String,
    saved_export_digest: [u8; 32],
    fixity: Fixity,
}

impl CompanionExport {
    /// The stable symbol is the package, then the module path or nothing, then the
    /// name of the declaration.
    fn name(&self, module: &str) -> Result<String, String> {
        let refused = || format!("{} is no declaration of {module}", self.symbol);
        let [package, path @ .., name] = &self.symbol.components[..] else {
            return Err(refused());
        };
        let own = path.is_empty() || path.iter().map(String::as_str).eq(module.split('.'));
        if self.symbol.namespace != SymbolNamespace::Declaration || package != module || !own {
            return Err(refused());
        }
        Ok(name.clone())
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

impl Companion {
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
        let exports = read_ascending(cursor, "exports", |cursor| {
            let symbol = decode_stable_symbol(cursor)?;
            let arguments = cursor.read_count()?;
            let shape = (0..=arguments).map(|_| cursor.read_str());
            let shape = shape.collect::<Result<Vec<_>, _>>()?;
            let export = CompanionExport {
                shape,
                native_name: cursor.read_str()?,
                saved_export_digest: read_digest(cursor)?,
                fixity: read_fixity(cursor)?,
                symbol,
            };
            Ok((canonical_symbol_bytes(&export.symbol), export))
        })?;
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
        if Sha256::digest(&octets[..fields])[..] != hash {
            return Err("its fields do not have its companion_hash".into());
        }
        Ok(Self {
            package_identity,
            core_semantic_hash,
            exports,
            archive_digest,
            runtime_support_abi,
            target_abi,
            imports,
            hash,
        })
    }

    /// The name of the provider's package is the path by which a program imports it,
    /// and stands in the names of the files.
    fn module(&self) -> Result<String, String> {
        match &self.package_identity.components[..] {
            [module]
                if self.package_identity.namespace == SymbolNamespace::Module
                    && module.split('.').all(|part| !part.is_empty())
                    && !module.contains(['/', '\0']) =>
            {
                Ok(module.clone())
            }
            _ => Err(format!("{} is no module path", self.package_identity)),
        }
    }
}
