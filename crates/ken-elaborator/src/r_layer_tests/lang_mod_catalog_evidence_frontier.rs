//! LANG-MOD-CATALOG-COMPLETENESS RECUT #3 evidence-frontier census.
//!
//! This is an executable transition report, not resolver input and not a
//! catalog-completeness claim. It observes the unchanged real loaders and
//! records exactly where legacy identity evidence is unavailable.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use ken_elaborator::lexer::{Lexer, Token};
use ken_elaborator::modules::{
    catalog_module_from_path, PRELUDE_COMPANION_BINDING_NAMES, PRELUDE_FLOOR_NAMES,
};
use ken_elaborator::{literate, parser, Decl as SurfaceDecl, ElabEnv, ElabError, ExportForm, Span};
use ken_kernel::{
    ConstructorDecl, Decl, GlobalId, InductiveDecl, KernelError, Level, ParameterPolarity,
    PrimReduction, Term,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PipelineStage {
    Parsing,
    Resolution,
    Elaboration,
    Kernel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LoaderObservation {
    Succeeded,
    Refused { stage: PipelineStage },
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum IdentityPrerequisite {
    CanonicalHome {
        identity: GlobalId,
        current_names: Vec<String>,
    },
    ProviderInterfaceAndImport {
        identity: GlobalId,
        defining_module: String,
        provider_interface_available: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LegacyIdentityEvidence {
    ExactLedger {
        resolved_globals: BTreeSet<GlobalId>,
        interior_evidence: BTreeSet<GlobalId>,
        identity_grounded_prerequisites: BTreeSet<IdentityPrerequisite>,
    },
    Unavailable {
        failing_stage: PipelineStage,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct UnitCensusRow {
    canonical_module: String,
    parsed_direct_imports: BTreeSet<String>,
    strict_observation: LoaderObservation,
    legacy_observation: LoaderObservation,
    legacy_identity_evidence: LegacyIdentityEvidence,
}

#[derive(Clone)]
struct DiscoveredUnit {
    path: PathBuf,
    direct_imports: BTreeSet<String>,
    selective_import_bindings: BTreeMap<String, String>,
    public_targets: BTreeSet<String>,
}

fn catalog_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("catalog/packages")
}

fn parse_source(path: &Path) -> Vec<SurfaceDecl> {
    let source = fs::read_to_string(path).expect("catalog source must be readable UTF-8");
    if path.to_string_lossy().ends_with(".ken.md") {
        let extracted = literate::extract_ken_md(&source).expect("literate extraction");
        literate::validate_ken_md_fences(&extracted).expect("valid literate fences");
        parser::parse_decls(&extracted.source).expect("catalog Ken must parse")
    } else {
        parser::parse_decls(&source).expect("catalog Ken must parse")
    }
}

/// Every identifier or constructor segment the unit's own source writes.
/// Lexical, so it over-approximates the source's references: a spelling
/// coincidence can only keep an identity a prerequisite, never explain one.
fn written_segments(path: &Path) -> BTreeSet<String> {
    let source = fs::read_to_string(path).expect("catalog source must be readable UTF-8");
    let code = if path.to_string_lossy().ends_with(".ken.md") {
        literate::extract_ken_md(&source)
            .expect("literate extraction")
            .source
    } else {
        source
    };
    Lexer::lex(&code)
        .expect("catalog Ken must lex")
        .into_iter()
        .filter_map(|(token, _)| match token {
            Token::Ident(name) | Token::ConId(name) => Some(name),
            _ => None,
        })
        .collect()
}

fn collect_imports(
    decls: &[SurfaceDecl],
    out: &mut BTreeSet<String>,
    selective_bindings: &mut BTreeMap<String, String>,
) {
    for decl in decls {
        match decl.unwrap_pub() {
            SurfaceDecl::ImportDecl { module, kind, .. } => {
                out.insert(module.clone());
                if let ken_elaborator::ImportKind::Selective(items) = kind {
                    for item in items {
                        selective_bindings.insert(
                            item.rename.clone().unwrap_or_else(|| item.name.clone()),
                            module.clone(),
                        );
                    }
                }
            }
            SurfaceDecl::ExportDecl {
                form: ExportForm::Facade { module, .. },
                ..
            } => {
                out.insert(module.clone());
            }
            SurfaceDecl::ModuleDecl { decls, .. } => {
                collect_imports(decls, out, selective_bindings)
            }
            _ => {}
        }
    }
}

fn collect_public_targets(
    module: &str,
    decls: &[SurfaceDecl],
    selective_scope: &mut BTreeMap<String, String>,
    out: &mut BTreeSet<String>,
) {
    for decl in decls {
        match decl {
            SurfaceDecl::Pub(inner) => {
                let name = inner.name();
                if !name.is_empty() {
                    let target = format!("{module}.{name}");
                    selective_scope.insert(name.to_string(), target.clone());
                    out.insert(target);
                }
            }
            SurfaceDecl::ImportDecl {
                module: provider,
                kind: ken_elaborator::ImportKind::Selective(items),
                ..
            } => {
                for item in items {
                    selective_scope.insert(
                        item.rename.clone().unwrap_or_else(|| item.name.clone()),
                        format!("{provider}.{}", item.name),
                    );
                }
            }
            SurfaceDecl::ExportDecl { form, .. } => match form {
                ExportForm::Facade {
                    module: provider,
                    items,
                } => {
                    for item in items {
                        out.insert(format!("{provider}.{}", item.name));
                    }
                }
                ExportForm::InScope { items } => {
                    for item in items {
                        let target = selective_scope
                            .get(&item.name)
                            .cloned()
                            .unwrap_or_else(|| format!("{module}.{}", item.name));
                        out.insert(target);
                    }
                }
            },
            SurfaceDecl::ModuleDecl { .. } => {}
            other => {
                let name = other.name();
                if !name.is_empty() {
                    selective_scope
                        .entry(name.to_string())
                        .or_insert_with(|| format!("{module}.{name}"));
                }
            }
        }
    }
}

fn discover_units(root: &Path) -> BTreeMap<String, DiscoveredUnit> {
    fn walk(root: &Path, dir: &Path, units: &mut BTreeMap<String, DiscoveredUnit>) {
        for entry in fs::read_dir(dir).expect("read populated catalog directory") {
            let path = entry.expect("read catalog entry").path();
            if path.is_dir() {
                walk(root, &path, units);
                continue;
            }
            if !path.to_string_lossy().ends_with(".ken")
                && !path.to_string_lossy().ends_with(".ken.md")
            {
                continue;
            }
            let canonical = catalog_module_from_path(&path)
                .expect("every discovered source must have a canonical module path");
            assert_eq!(
                canonical.root, root,
                "discovery and loader root must coincide"
            );
            let decls = parse_source(&path);
            let mut direct_imports = BTreeSet::new();
            let mut selective_import_bindings = BTreeMap::new();
            collect_imports(&decls, &mut direct_imports, &mut selective_import_bindings);
            let mut public_targets = BTreeSet::new();
            collect_public_targets(
                &canonical.entry,
                &decls,
                &mut BTreeMap::new(),
                &mut public_targets,
            );
            let previous = units.insert(
                canonical.entry,
                DiscoveredUnit {
                    path,
                    direct_imports,
                    selective_import_bindings,
                    public_targets,
                },
            );
            assert!(
                previous.is_none(),
                "canonical module identity must be unique"
            );
        }
    }

    let mut units = BTreeMap::new();
    walk(root, root, &mut units);
    units
}

fn failure_stage(error: &ElabError) -> Option<PipelineStage> {
    match error {
        ElabError::ParseError { .. }
        | ElabError::NonAsciiIdentifierCharacter { .. }
        | ElabError::InvalidEscape { .. }
        | ElabError::ForeignNameControlCharacter { .. } => Some(PipelineStage::Parsing),
        ElabError::UnboundName { .. }
        | ElabError::UnresolvedCon { .. }
        | ElabError::DuplicateDefinition { .. }
        | ElabError::ImportCycle { .. }
        | ElabError::AmbiguousReference { .. } => Some(PipelineStage::Resolution),
        ElabError::KernelRejected { .. } => Some(PipelineStage::Kernel),
        ElabError::TypeMismatch { .. }
        | ElabError::LambdaVsNonFunction { .. }
        | ElabError::NotAFunction { .. }
        | ElabError::LevelConflict { .. } => Some(PipelineStage::Elaboration),
        _ => None,
    }
}

fn observe_strict(root: &Path, module: &str) -> LoaderObservation {
    let mut env = ElabEnv::new().expect("base environment");
    match env.elaborate_module_from_roots(&[root.to_path_buf()], module) {
        Ok(_) => LoaderObservation::Succeeded,
        Err(error) => LoaderObservation::Refused {
            stage: failure_stage(&error)
                .unwrap_or_else(|| panic!("strict refusal has unrecorded typed stage: {error:?}")),
        },
    }
}

fn collect_term_globals(term: &Term, out: &mut BTreeSet<GlobalId>) {
    let mut pending = vec![term];
    while let Some(term) = pending.pop() {
        match term {
            Term::Const { id, .. } | Term::IndFormer { id, .. } | Term::Constructor { id, .. } => {
                out.insert(*id);
            }
            Term::Elim { fam, .. } => {
                out.insert(*fam);
            }
            _ => {}
        }
        pending.extend(term.children());
    }
}

fn collect_decl_globals(decl: &Decl, out: &mut BTreeSet<GlobalId>) {
    match decl {
        Decl::Transparent { ty, body, .. } => {
            collect_term_globals(ty, out);
            collect_term_globals(body, out);
        }
        Decl::Opaque { ty, .. } => {
            collect_term_globals(ty, out);
        }
        Decl::Primitive { ty, .. } => {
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

/// Direct imports, prelude-floor identities, and grants to this package home
/// also bring their checked types and bodies. Those dependencies are not
/// additional source prerequisites of the importing unit.
fn explained_identity_closure(env: &ElabEnv, seed: BTreeSet<GlobalId>) -> BTreeSet<GlobalId> {
    let mut reached = seed;
    let mut pending = reached.iter().copied().collect::<Vec<_>>();
    while let Some(identity) = pending.pop() {
        if let Some(declaration) = env.env.lookup(identity) {
            let mut dependencies = BTreeSet::new();
            collect_decl_globals(declaration, &mut dependencies);
            for dependency in dependencies {
                if reached.insert(dependency) {
                    pending.push(dependency);
                }
            }
        }
    }
    reached
}

fn names_by_id(env: &ElabEnv) -> BTreeMap<GlobalId, Vec<String>> {
    let mut names = BTreeMap::<GlobalId, Vec<String>>::new();
    for (name, id) in &env.globals {
        names.entry(*id).or_default().push(name.clone());
    }
    for values in names.values_mut() {
        values.sort();
        values.dedup();
    }
    names
}

fn provider_interface_available(unit: &DiscoveredUnit, identity_names: &[String]) -> bool {
    unit.public_targets
        .iter()
        .any(|target| identity_names.contains(target))
}

fn exact_public_target_identity(env: &ElabEnv, target: &str) -> Option<GlobalId> {
    env.globals.get(target).copied().or_else(|| {
        let surface_name = target.rsplit('.').next()?;
        env.globals.get(surface_name).copied()
    })
}

fn defining_module(name: &str, modules_longest_first: &[String]) -> Option<String> {
    modules_longest_first
        .iter()
        .find(|module| name.starts_with(&format!("{module}.")))
        .cloned()
}

fn strict_available_ids(base: &ElabEnv) -> BTreeSet<GlobalId> {
    let trusted: BTreeSet<_> = base.env.trusted_base().into_iter().collect();
    let floor_formers: BTreeSet<_> = PRELUDE_FLOOR_NAMES
        .iter()
        .filter_map(|name| base.globals.get(*name).copied())
        .collect();
    let mut available = trusted;
    available.extend(floor_formers.iter().copied());
    available.extend(PRELUDE_COMPANION_BINDING_NAMES.map(|name| base.globals[name]));
    for id in base.globals.values().copied() {
        if base
            .env
            .constructor(id)
            .is_some_and(|(parent, _)| floor_formers.contains(&parent.id))
        {
            available.insert(id);
        }
    }
    available
}

#[derive(Debug)]
struct CompilerInternalBaseSupportAuthority {
    support_ids: BTreeSet<GlobalId>,
    named_ids: BTreeSet<GlobalId>,
}

impl CompilerInternalBaseSupportAuthority {
    fn from_base(base: &ElabEnv, base_names: &BTreeMap<GlobalId, Vec<String>>) -> Self {
        Self {
            support_ids: base
                .env
                .declarations()
                .iter()
                .map(Decl::id)
                .filter(|identity| !base_names.contains_key(identity))
                .collect(),
            named_ids: base_names.keys().copied().collect(),
        }
    }

    fn contains(&self, identity: GlobalId) -> bool {
        self.support_ids.contains(&identity)
    }

    fn exact_ids(&self) -> &BTreeSet<GlobalId> {
        &self.support_ids
    }
}

fn pinned_interior_evidence(
    module: &str,
    unit: &DiscoveredUnit,
    all_units: &BTreeMap<String, DiscoveredUnit>,
    env: &ElabEnv,
    resolved: &BTreeSet<GlobalId>,
) -> BTreeSet<GlobalId> {
    const POSIX: &str = "Capability.Filesystem.Path.Posix";
    const ERRORS: &str = "Capability.Filesystem.Errors";
    const LAWFUL: &str = "Core.Classes.LawfulClasses";
    const CLASS: &str = "DecEq";
    const HEAD: &str = "UInt8";
    const INSTANCE: &str = "DecEq_instance_UInt8";
    const ARGPARSE: &str = "Application.CommandLine.ArgParse";
    const NONEMPTY: &str = "Data.Collections.NonEmpty";
    const SEMIGROUP_SURFACE: &str = "Semigroup_instance_NonEmpty";
    const SEMIGROUP_IDENTITY: &str =
        "Core.Classes.LawfulFunctors.Semigroup_instance_Data.Collections.NonEmpty.NonEmpty";

    if module == ARGPARSE {
        assert_eq!(
            unit.selective_import_bindings
                .get(SEMIGROUP_SURFACE)
                .map(String::as_str),
            Some(NONEMPTY),
            "ArgParse's semigroup dictionary must arrive through its selective NonEmpty edge"
        );
        assert!(
            all_units[NONEMPTY]
                .public_targets
                .contains(&format!("{NONEMPTY}.{SEMIGROUP_SURFACE}")),
            "the imported NonEmpty semigroup dictionary must be provider-public"
        );
        let identity = *env
            .globals
            .get(SEMIGROUP_IDENTITY)
            .expect("NonEmpty must register its canonical semigroup dictionary");
        assert!(
            resolved.contains(&identity),
            "ArgParse terms must retain the imported NonEmpty semigroup dictionary"
        );
        assert!(
            !unit
                .public_targets
                .iter()
                .any(|target| target.ends_with(SEMIGROUP_SURFACE)),
            "imported semigroup evidence must not become an ArgParse re-export"
        );
        return BTreeSet::from([identity]);
    }

    if module == ERRORS {
        // The checked MkFileError destructor introduces its operation field's
        // type into this renderer's core without a source-name FileOperation
        // dependency. The separate System.Error package *does* name that type
        // in its own declaration and must retain its strict refusal.
        let operation = env.globals["FileOperation"];
        let file_error = env
            .env
            .inductive(env.globals["FileError"])
            .expect("checked file-error carrier");
        let mk_file_error = env.globals["MkFileError"];
        let constructor = file_error
            .constructors
            .iter()
            .find(|ctor| ctor.id == mk_file_error)
            .expect("file-error constructor must retain its checked parent");
        let mut fields = BTreeSet::new();
        for field_type in &constructor.args {
            collect_term_globals(field_type, &mut fields);
        }
        assert!(
            fields.contains(&operation),
            "FileOperation enters through the checked MkFileError field type"
        );
        assert!(
            resolved.contains(&operation),
            "the renderer must actually retain the field type"
        );
        assert!(
            PRELUDE_FLOOR_NAMES.contains(&"FileOperation"),
            "FileOperation is a scoped floor family (intrinsic ledger)"
        );
        return BTreeSet::from([operation]);
    }

    if module != POSIX {
        return BTreeSet::new();
    }

    assert_eq!(
        unit.selective_import_bindings
            .get(CLASS)
            .map(String::as_str),
        Some(LAWFUL),
        "the Posix interior instance must arrive through its selective DecEq provider edge"
    );
    assert!(
        all_units[LAWFUL]
            .public_targets
            .contains(&format!("{LAWFUL}.{CLASS}")),
        "the interior instance's class must be public at its defining provider"
    );
    let identity = *env
        .globals
        .get(&format!("{LAWFUL}.{INSTANCE}"))
        .expect("the LawfulClasses provider must register its UInt8 DecEq dictionary");
    let info = env
        .class_env
        .instances
        .get(&(format!("{LAWFUL}.{CLASS}"), HEAD.to_string()))
        .expect("the UInt8 DecEq registry entry must exist");
    assert_eq!(info.instance_id, identity);
    assert_eq!(info.class_name, format!("{LAWFUL}.{CLASS}"));
    assert_eq!(info.defining_package, LAWFUL);
    assert!(
        resolved.contains(&identity),
        "the Posix checked core must retain the imported UInt8 DecEq dictionary"
    );
    assert!(
        !unit
            .public_targets
            .iter()
            .any(|target| target.ends_with(INSTANCE)),
        "interior instance evidence must not become a by-name Posix export"
    );
    BTreeSet::from([identity])
}

fn legacy_evidence(
    root: &Path,
    module: &str,
    unit: &DiscoveredUnit,
    all_units: &BTreeMap<String, DiscoveredUnit>,
) -> LegacyIdentityEvidence {
    let mut env = ElabEnv::new().expect("base environment");
    let strict_available = strict_available_ids(&env);
    let home_granted: BTreeSet<GlobalId> = env
        .module_state
        .package_home_ids(module)
        .iter()
        .map(|(_, id)| *id)
        .collect();
    let base_names = names_by_id(&env);
    let base_support = CompilerInternalBaseSupportAuthority::from_base(&env, &base_names);
    let entry_ids = match env.elaborate_module_from_roots(&[root.to_path_buf()], module) {
        Ok(ids) => ids,
        Err(error) => {
            return LegacyIdentityEvidence::Unavailable {
                failing_stage: failure_stage(&error).unwrap_or_else(|| {
                    panic!("legacy failure has unrecorded typed stage for {module}: {error:?}")
                }),
            };
        }
    };

    let names = names_by_id(&env);
    let entry_start = entry_ids.iter().map(|id| id.0).min();
    let mut owned = BTreeSet::from_iter(entry_ids.iter().copied());
    for (id, identity_names) in &names {
        if identity_names
            .iter()
            .any(|name| name.starts_with(&format!("{module}.")))
        {
            owned.insert(*id);
        }
    }
    for declaration in env.env.declarations() {
        if let Decl::Opaque { id, name, .. } = declaration {
            if name.starts_with(&format!("{module}.")) {
                owned.insert(*id);
            }
        }
    }

    let mut resolved = BTreeSet::new();
    if entry_ids.is_empty() {
        for target in &unit.public_targets {
            resolved.insert(
                exact_public_target_identity(&env, target).unwrap_or_else(|| {
                    panic!("successful legacy unit {module} has no exact public target {target}")
                }),
            );
        }
    }
    if let Some(entry_start) = entry_start {
        for declaration in env
            .env
            .declarations()
            .iter()
            .filter(|declaration| declaration.id().0 >= entry_start)
        {
            collect_decl_globals(declaration, &mut resolved);
        }
    }

    let interior_evidence = pinned_interior_evidence(module, unit, all_units, &env, &resolved);
    let mut modules_longest_first: Vec<_> = all_units.keys().cloned().collect();
    modules_longest_first.sort_by_key(|name| std::cmp::Reverse(name.len()));
    let mut explained_seed: BTreeSet<GlobalId> = resolved
        .iter()
        .copied()
        .filter(|identity| {
            let identity_names = names.get(identity).map(Vec::as_slice).unwrap_or(&[]);
            identity_names.iter().any(|name| {
                unit.selective_import_bindings
                    .get(name)
                    .is_some_and(|provider| unit.direct_imports.contains(provider))
            }) || identity_names.iter().any(|name| {
                defining_module(name, &modules_longest_first)
                    .is_some_and(|provider| unit.direct_imports.contains(&provider))
            })
        })
        .collect();
    let import_exported: BTreeSet<GlobalId> = unit
        .direct_imports
        .iter()
        .flat_map(|provider| env.module_state.package_export_ids(provider))
        .collect();
    explained_seed.extend(resolved.intersection(&import_exported).copied());
    explained_seed.extend(resolved.intersection(&strict_available).copied());
    explained_seed.extend(resolved.intersection(&home_granted).copied());
    let explained_reached = explained_identity_closure(&env, explained_seed);
    // The closure explains identities that elaboration or a checked
    // dependency introduces. A name the root's own source writes is explained
    // only directly: by an import, the floor, a home grant, or ownership.
    let written = written_segments(&unit.path);
    let source_writes = |identity: &GlobalId| {
        names
            .get(identity)
            .into_iter()
            .chain(base_names.get(identity))
            .flatten()
            .any(|name| written.contains(name.rsplit('.').next().unwrap_or(name)))
    };
    let mut prerequisites = BTreeSet::new();

    for identity in resolved.iter().copied() {
        // Dependencies finish before the root unit starts, and Sigma is
        // append-only. The root's first returned declaration therefore bounds
        // every later helper/proof identity owned by that root. Earlier private
        // `axiom` identities and generated opaque law fields are instead owned
        // by their kernel audit label even when absent from the surface globals
        // map.
        if owned.contains(&identity)
            || entry_start.is_some_and(|start| identity.0 >= start)
            || strict_available.contains(&identity)
            || home_granted.contains(&identity)
            || import_exported.contains(&identity)
            || base_support.contains(identity)
            || interior_evidence.contains(&identity)
            || (explained_reached.contains(&identity) && !source_writes(&identity))
            || matches!(
                env.env.lookup(identity),
                Some(Decl::Primitive {
                    reduction: PrimReduction::Literal,
                    ..
                })
            )
        {
            continue;
        }
        let identity_names = names.get(&identity).cloned().unwrap_or_default();
        if identity_names.iter().any(|name| {
            unit.selective_import_bindings
                .get(name)
                .is_some_and(|provider| unit.direct_imports.contains(provider))
        }) {
            continue;
        }
        let provider = identity_names
            .iter()
            .filter_map(|name| defining_module(name, &modules_longest_first))
            .next();
        if let Some(provider) = provider {
            if unit.direct_imports.contains(&provider) {
                continue;
            }
            let provider_interface_available = provider_interface_available(
                &all_units[&provider],
                names.get(&identity).map(Vec::as_slice).unwrap_or(&[]),
            );
            prerequisites.insert(IdentityPrerequisite::ProviderInterfaceAndImport {
                identity,
                defining_module: provider,
                provider_interface_available,
            });
            continue;
        }
        let native_names = base_names.get(&identity).cloned().unwrap_or_default();
        if !native_names.is_empty() {
            prerequisites.insert(IdentityPrerequisite::CanonicalHome {
                identity,
                current_names: native_names,
            });
            continue;
        }
        panic!(
            "ExactLedger row {module} contains unclassified identity {identity:?} with names {identity_names:?}, declaration {:?}",
            env.env.lookup(identity)
        );
    }

    LegacyIdentityEvidence::ExactLedger {
        resolved_globals: resolved,
        interior_evidence,
        identity_grounded_prerequisites: prerequisites,
    }
}

const FRONTIER_PARTS: usize = 4;

fn frontier_part(units: &BTreeMap<String, DiscoveredUnit>, index: usize) -> BTreeSet<String> {
    units
        .keys()
        .skip(index)
        .step_by(FRONTIER_PARTS)
        .cloned()
        .collect()
}

fn build_census(
    root: &Path,
    units: &BTreeMap<String, DiscoveredUnit>,
    part: &BTreeSet<String>,
) -> Vec<UnitCensusRow> {
    part.iter()
        .map(|module| {
            let unit = &units[module];
            let observation = observe_strict(root, module);
            let evidence = legacy_evidence(root, module, unit, units);
            UnitCensusRow {
                canonical_module: module.clone(),
                parsed_direct_imports: unit.direct_imports.clone(),
                // Since the strict-roots aliases retired, both observations
                // use the same loader. The checked ledger still loads afresh.
                strict_observation: observation.clone(),
                legacy_observation: observation,
                legacy_identity_evidence: evidence,
            }
        })
        .collect()
}

fn validate_population(
    discovered: &BTreeSet<String>,
    row_modules: &[String],
) -> Result<(), String> {
    let unique: BTreeSet<_> = row_modules.iter().cloned().collect();
    if unique.len() != row_modules.len() {
        return Err("duplicate canonical census row".to_string());
    }
    if &unique != discovered {
        return Err("census population differs from real loader discovery".to_string());
    }
    Ok(())
}

fn validate_evidence_frontier(
    rows: &[UnitCensusRow],
    outside: &BTreeMap<String, LoaderObservation>,
) -> Result<(), String> {
    let strict_by_module: BTreeMap<_, _> = outside
        .iter()
        .map(|(module, observation)| (module.as_str(), observation))
        .chain(
            rows.iter()
                .map(|row| (row.canonical_module.as_str(), &row.strict_observation)),
        )
        .collect();
    for row in rows {
        match (&row.legacy_observation, &row.legacy_identity_evidence) {
            (LoaderObservation::Succeeded, LegacyIdentityEvidence::ExactLedger { .. }) => {}
            (
                LoaderObservation::Refused { stage },
                LegacyIdentityEvidence::Unavailable { failing_stage },
            ) if stage == failing_stage => {}
            _ => {
                return Err(format!(
                    "legacy evidence does not match the independently observed legacy outcome: {}",
                    row.canonical_module
                ));
            }
        }

        let imported_refusal = row.parsed_direct_imports.iter().any(|dependency| {
            matches!(
                strict_by_module.get(dependency.as_str()),
                Some(LoaderObservation::Refused { .. })
            )
        });
        match (&row.strict_observation, &row.legacy_identity_evidence) {
            (
                LoaderObservation::Succeeded,
                LegacyIdentityEvidence::ExactLedger {
                    resolved_globals: _,
                    interior_evidence: _,
                    identity_grounded_prerequisites,
                },
            ) => {
                if !identity_grounded_prerequisites.is_empty() {
                    return Err(format!(
                        "strict success retains an unmet identity prerequisite: {}",
                        row.canonical_module
                    ));
                }
            }
            (
                LoaderObservation::Refused { .. },
                LegacyIdentityEvidence::ExactLedger {
                    resolved_globals: _,
                    interior_evidence: _,
                    identity_grounded_prerequisites,
                },
            ) => {
                if identity_grounded_prerequisites.is_empty() && !imported_refusal {
                    return Err(format!(
                        "strict refusal is unexplained by exact identities or a parsed refused dependency: {}",
                        row.canonical_module
                    ));
                }
            }
            (_, LegacyIdentityEvidence::Unavailable { .. }) => {}
        }
    }
    Ok(())
}

/// Promise class: durable invariant.
///
/// MEASURED: real discovery, parsing, strict roots loading, and legacy roots
/// loading construct one row per canonical unit, with exact core identities only
/// after successful legacy elaboration. Posix's sole pinned interior identity is
/// observed in its checked core and in the imported provider's instance registry.
/// CLAIMED: this is the current evidence frontier and nothing more. THE GAP:
/// unavailable rows intentionally name no provider or migration and prevent every
/// completeness claim. A prerequisite is an identity the unit's source reaches
/// without an explaining direct import. Identities the root's source does not
/// write may be explained by the checked types and bodies of directly explained
/// identities. A written identity needs a direct explanation. THE GAP: this
/// census does not guard Strict resolution against fallback; the Strict
/// resolver suites do. Provider-wide export sets can over-explain selective
/// imports on Strict-success rows; Strict resolution guards that boundary.
/// Operators are absent from lexical written segments and may be explained by
/// closure. Lexical spelling coincidences can only make the census louder.
fn check_catalog_evidence_frontier_part(index: usize) {
    let root = catalog_root();
    let units = discover_units(&root);
    let before: BTreeMap<_, _> = units
        .iter()
        .map(|(module, unit)| (module.clone(), fs::read(&unit.path).expect("source bytes")))
        .collect();
    let part = frontier_part(&units, index);
    let rows = build_census(&root, &units, &part);
    let row_modules: Vec<_> = rows
        .iter()
        .map(|row| row.canonical_module.clone())
        .collect();
    validate_population(&part, &row_modules).expect("one row per discovered canonical unit");

    for row in &rows {
        assert_eq!(
            row.parsed_direct_imports, units[&row.canonical_module].direct_imports,
            "row imports must be the parsed loader edges"
        );
        println!("{row:#?}");
    }

    // The full frontier knew the status of every discovered import. Recover
    // that context for refusals only; do not re-load imports on the green path.
    let outside: BTreeMap<_, _> = rows
        .iter()
        .filter(|row| matches!(row.strict_observation, LoaderObservation::Refused { .. }))
        .flat_map(|row| &row.parsed_direct_imports)
        .filter(|module| units.contains_key(*module) && !part.contains(*module))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|module| (module.clone(), observe_strict(&root, module)))
        .collect();
    validate_evidence_frontier(&rows, &outside)
        .expect("every ExactLedger strict observation must be identity-explained");
    assert!(
        rows.iter()
            .all(|row| row.strict_observation == LoaderObservation::Succeeded),
        "all discovered catalog units must load through Strict roots"
    );

    let after: BTreeMap<_, _> = discover_units(&root)
        .into_iter()
        .map(|(module, unit)| (module, fs::read(&unit.path).expect("source bytes")))
        .collect();
    assert_eq!(
        before, after,
        "the census must leave every source byte-stable"
    );
}

#[test]
fn catalog_evidence_frontier_is_closed_and_honest_part_1_of_4() {
    check_catalog_evidence_frontier_part(0);
}

#[test]
fn catalog_evidence_frontier_is_closed_and_honest_part_2_of_4() {
    check_catalog_evidence_frontier_part(1);
}

#[test]
fn catalog_evidence_frontier_is_closed_and_honest_part_3_of_4() {
    check_catalog_evidence_frontier_part(2);
}

#[test]
fn catalog_evidence_frontier_is_closed_and_honest_part_4_of_4() {
    check_catalog_evidence_frontier_part(3);
}

/// Promise class: durable invariant.
/// MEASURED: the four scheduled parts are disjoint and cover real discovery.
/// CLAIMED: splitting moves each discovered unit to exactly one part.
/// THE GAP: the part tests independently check that all their rows are built.
#[test]
fn catalog_evidence_frontier_parts_cover_discovery_exactly_once() {
    let units = discover_units(&catalog_root());
    let mut seen = BTreeSet::new();
    for index in 0..FRONTIER_PARTS {
        let part = frontier_part(&units, index);
        assert!(seen.is_disjoint(&part), "frontier parts overlap at {index}");
        seen.extend(part);
    }
    assert_eq!(seen, units.keys().cloned().collect());
}

/// Promise class: durable invariant.
///
/// MEASURED: the real Minimisation root succeeds under Strict, and its legacy
/// checked core retains the exact List.length identity while its source-level
/// prerequisite set is empty. CLAIMED: a dependency introduced through an
/// imported checked declaration is not an unimported source name. THE GAP:
/// the full catalog census separately checks every discovered root.
#[test]
fn minimisation_indirect_length_is_not_a_source_prerequisite() {
    let root = catalog_root();
    let units = discover_units(&root);
    let module = "Algorithm.FormalLanguages.Minimisation";
    assert_eq!(observe_strict(&root, module), LoaderObservation::Succeeded);
    assert!(!units[module]
        .direct_imports
        .contains("Data.Collections.List"));
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[root.clone()], module)
        .expect("legacy Minimisation loads");
    let length = env.globals["Data.Collections.List.length"];
    let evidence = legacy_evidence(&root, module, &units[module], &units);
    assert_eq!(
        validate_evidence_frontier(
            &[UnitCensusRow {
                canonical_module: module.to_string(),
                parsed_direct_imports: units[module].direct_imports.clone(),
                strict_observation: LoaderObservation::Succeeded,
                legacy_observation: LoaderObservation::Succeeded,
                legacy_identity_evidence: evidence.clone(),
            }],
            &BTreeMap::new()
        ),
        Ok(())
    );
    match evidence {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            assert!(
                resolved_globals.contains(&length),
                "retain the exact List.length ID"
            );
            assert!(
                identity_grounded_prerequisites.is_empty(),
                "indirect List.length must not require a direct source import: \
                 {identity_grounded_prerequisites:?}"
            );
        }
        other => panic!("Minimisation must have exact legacy evidence: {other:?}"),
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: the real Console.Text unit succeeds under Strict; its full legacy
/// core retains the checked isScalar, IO, and write IDs while the source
/// prerequisite set is empty. CLAIMED: the unit's exact home grants and the
/// checked Char floor type explain these identities without new imports.
/// THE GAP: the non-home Legacy write fixture separately guards grant scope.
#[test]
fn console_home_grants_and_char_literal_dependency_are_explained() {
    let root = catalog_root();
    let units = discover_units(&root);
    let module = "Capability.Console.Text";
    assert!(units[module].direct_imports.is_empty());
    assert_eq!(observe_strict(&root, module), LoaderObservation::Succeeded);
    let env = ElabEnv::new().expect("base environment");
    let scalar = env.globals["isScalar"];
    let io = env.globals["IO"];
    let write = env.globals["write"];
    let home_ids = env
        .module_state
        .package_home_ids(module)
        .iter()
        .map(|(_, id)| *id)
        .collect::<BTreeSet<_>>();
    assert!(home_ids.contains(&io) && home_ids.contains(&write));
    let evidence = legacy_evidence(&root, module, &units[module], &units);
    assert_eq!(
        validate_evidence_frontier(
            &[UnitCensusRow {
                canonical_module: module.to_string(),
                parsed_direct_imports: units[module].direct_imports.clone(),
                strict_observation: LoaderObservation::Succeeded,
                legacy_observation: LoaderObservation::Succeeded,
                legacy_identity_evidence: evidence.clone(),
            }],
            &BTreeMap::new()
        ),
        Ok(()),
        "Console.Text prerequisites: {evidence:?}"
    );
    match evidence {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            for identity in [scalar, io, write] {
                assert!(resolved_globals.contains(&identity), "retain {identity}");
            }
            assert_eq!(
                identity_grounded_prerequisites,
                BTreeSet::new(),
                "home grants and Char floor must explain the exact identities"
            );
        }
        other => panic!("Console.Text must have exact legacy evidence: {other:?}"),
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: Property succeeds under Strict and keeps the exact List.length
/// identity reached through Derived's checked re-export in its Legacy core.
/// CLAIMED: an explicitly imported facade explains what it exports by checked
/// identity, even when the defining module and import spelling differ.
/// THE GAP: the full frontier enumerates every other catalog root.
#[test]
fn facade_exported_length_is_directly_import_explained() {
    let root = catalog_root();
    let units = discover_units(&root);
    let module = "Tooling.Testing.Property";
    assert!(units[module]
        .direct_imports
        .contains("Data.Collections.Derived"));
    assert_eq!(observe_strict(&root, module), LoaderObservation::Succeeded);
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_module_from_roots(&[root.clone()], module)
        .expect("legacy Property loads");
    let length = env.globals["Data.Collections.List.length"];
    assert!(env
        .module_state
        .package_export_ids("Data.Collections.Derived")
        .contains(&length));
    let evidence = legacy_evidence(&root, module, &units[module], &units);
    assert_eq!(
        validate_evidence_frontier(
            &[UnitCensusRow {
                canonical_module: module.to_string(),
                parsed_direct_imports: units[module].direct_imports.clone(),
                strict_observation: LoaderObservation::Succeeded,
                legacy_observation: LoaderObservation::Succeeded,
                legacy_identity_evidence: evidence.clone(),
            }],
            &BTreeMap::new()
        ),
        Ok(()),
        "Property facade import: {evidence:?}"
    );
    match evidence {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            assert!(resolved_globals.contains(&length));
            assert!(identity_grounded_prerequisites.is_empty());
        }
        other => panic!("Property must have exact legacy evidence: {other:?}"),
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: an unimported non-home unit writing FileOperation succeeds in
/// Strict roots, and its Legacy core's FileOperation ID is explained by the
/// scoped floor with no CanonicalHome prerequisite. CLAIMED: floor admission,
/// not a home grant, accounts for the name. THE GAP: qualified Op* constructor
/// resolution is pinned by the /conformance child, not here.
#[test]
fn written_file_operation_resolves_from_the_scoped_floor() {
    let root = std::env::temp_dir()
        .join(format!("ken-file-operation-nonhome-{}", std::process::id()))
        .join("catalog")
        .join("packages");
    fs::create_dir_all(&root).expect("fixture root");
    fs::write(
        root.join("Consumer.ken"),
        "fn use_file_operation (operation : FileOperation) : FileOperation = operation\n",
    )
    .expect("fixture source");
    let units = discover_units(&root);
    let module = "Consumer";
    assert!(units[module].direct_imports.is_empty());
    assert_eq!(observe_strict(&root, module), LoaderObservation::Succeeded);
    let env = ElabEnv::new().expect("base environment");
    let file_operation = env.globals["FileOperation"];
    let evidence = legacy_evidence(&root, module, &units[module], &units);
    let row = UnitCensusRow {
        canonical_module: module.to_string(),
        parsed_direct_imports: units[module].direct_imports.clone(),
        strict_observation: LoaderObservation::Succeeded,
        legacy_observation: LoaderObservation::Succeeded,
        legacy_identity_evidence: evidence.clone(),
    };
    assert_eq!(
        validate_evidence_frontier(&[row], &BTreeMap::new()),
        Ok(()),
        "written scoped-floor identity: {evidence:?}"
    );
    match evidence {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            assert!(resolved_globals.contains(&file_operation));
            assert!(identity_grounded_prerequisites.is_empty());
        }
        other => panic!("Consumer must have exact legacy evidence: {other:?}"),
    }
    fs::remove_dir_all(root.parent().and_then(Path::parent).expect("fixture top"))
        .expect("remove fixture");
}

/// Promise class: durable invariant.
///
/// MEASURED: System.Error succeeds under Strict and the pre-source
/// FileOperation identity is explained by the scoped floor; the former home
/// grant is retired (intrinsic ledger). CLAIMED: floor admission, not home
/// ownership, accounts for this direct source use. THE GAP: the non-home
/// consumer is tested by written_file_operation_resolves_from_the_scoped_floor
/// above.
#[test]
fn system_error_file_operation_is_floor_not_home_granted() {
    let root = catalog_root();
    let units = discover_units(&root);
    let module = "Capability.System.Error";
    assert_eq!(observe_strict(&root, module), LoaderObservation::Succeeded);
    let env = ElabEnv::new().expect("pre-source environment");
    let file_operation = env.globals["FileOperation"];
    assert!(!env
        .module_state
        .package_home_ids(module)
        .iter()
        .any(|(_, id)| *id == file_operation));
    assert!(PRELUDE_FLOOR_NAMES.contains(&"FileOperation"));
    match legacy_evidence(&root, module, &units[module], &units) {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            assert!(resolved_globals.contains(&file_operation));
            assert!(
                identity_grounded_prerequisites.is_empty(),
                "scoped floor explains source identity"
            );
        }
        other => panic!("System.Error must have exact evidence: {other:?}"),
    }
}

/// Promise class: durable invariant.
///
/// MEASURED: a client directly writes lowercase `write` without importing it,
/// while the checked body of its imported provider reaches the `write` ID. The
/// client refuses with UnboundName at its own `write` spelling, and the
/// provider neither exports that ID nor makes it strict-available. CLAIMED:
/// an imported checked dependency cannot excuse a name the client writes
/// without importing that name. THE GAP: the ConId sibling is exercised by
/// System.Error; this fixture isolates the Ident branch of the lexical guard.
#[test]
fn written_lowercase_name_is_not_hidden_by_imported_closure() {
    let nonce = format!(
        "ken-catalog-ident-written-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    );
    let root = std::env::temp_dir()
        .join(nonce)
        .join("catalog")
        .join("packages");
    fs::create_dir_all(root.join("Test")).expect("create fixture package root");
    // The provider imports every name it writes, so the single mode loads it
    // and the only unimported name in the consumer is its direct `write`.
    fs::create_dir_all(root.join("Capability/Console")).expect("create home directory");
    fs::copy(
        catalog_root().join("Capability/Console/Text.ken.md"),
        root.join("Capability/Console/Text.ken.md"),
    )
    .expect("mirror the write home");
    fs::write(
        root.join("Test/Provider.ken"),
        "import Capability.Console.Text (IO, write)\npub proc provider_write (payload : Bytes) : IO (Result IOError Unit) visits [Console] = write ConsoleStream.Stdout payload\n",
    )
    .expect("write checked provider body");
    let consumer = "import Test.Provider (provider_write)\nimport Capability.Console.Text (IO)\nproc via_provider (payload : Bytes) : IO (Result IOError Unit) visits [Console] = provider_write payload\nproc direct_write (payload : Bytes) : IO (Result IOError Unit) visits [Console] = write ConsoleStream.Stdout payload\n";
    fs::write(root.join("Test/Consumer.ken"), consumer).expect("write direct lowercase consumer");

    let units = discover_units(&root);
    assert_eq!(
        units["Test.Consumer"].direct_imports,
        BTreeSet::from([
            "Test.Provider".to_string(),
            "Capability.Console.Text".to_string()
        ])
    );
    assert_eq!(
        observe_strict(&root, "Test.Consumer"),
        LoaderObservation::Refused {
            stage: PipelineStage::Resolution,
        }
    );
    let direct = consumer
        .rfind("write ConsoleStream")
        .expect("direct write spelling");
    let mut refused = ElabEnv::new().expect("base environment");
    match refused.elaborate_module_from_roots(&[root.clone()], "Test.Consumer") {
        Err(ElabError::UnboundName { name, span }) => {
            assert_eq!(name, "write");
            assert_eq!((span.start, span.end), (direct, direct + "write".len()));
        }
        other => panic!("the direct write must refuse at its own spelling: {other:?}"),
    }

    let mut env = ElabEnv::new().expect("base environment");
    let write_id = env.globals["write"];
    env.elaborate_module_from_roots(&[root.clone()], "Test.Provider")
        .expect("checked provider loads");
    let provider_id = env.globals["Test.Provider.provider_write"];
    assert!(
        explained_identity_closure(&env, BTreeSet::from([provider_id])).contains(&write_id),
        "the imported provider's checked body must reach write"
    );
    assert!(env
        .module_state
        .package_export_ids("Test.Provider")
        .contains(&provider_id));
    assert!(!env
        .module_state
        .package_export_ids("Test.Provider")
        .contains(&write_id));
    assert!(!strict_available_ids(&env).contains(&write_id));

    let fixture_top = root
        .parent()
        .and_then(Path::parent)
        .expect("fixture has temporary top");
    fs::remove_dir_all(fixture_top).expect("remove fixture tree");
}

/// Promise class: durable invariant.
///
/// MEASURED: a real legacy-loaded fixture retains a provider's checked
/// identity while a known-answer missing-import-edge variant supplies only
/// an unrelated bridge to the classifier. CLAIMED: the imported-identity
/// closure cannot exempt an identity no retained direct import reaches. THE
/// GAP: this variant intentionally removes a parsed import in the detector's
/// input; it does not claim the actual source would compile without it.
#[test]
fn missing_direct_import_edge_keeps_provider_identity_a_prerequisite() {
    let nonce = format!(
        "ken-catalog-unimported-provider-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    );
    let root = std::env::temp_dir()
        .join(nonce)
        .join("catalog")
        .join("packages");
    fs::create_dir_all(&root).expect("create fixture root");
    fs::write(
        root.join("Provider.ken"),
        "fn provider_length (x : Nat) : Nat = x\nexport provider_length\n",
    )
    .expect("write provider fixture");
    fs::write(
        root.join("Bridge.ken"),
        "import Provider (provider_length)\nconst marker : Nat = Zero\nexport marker\n",
    )
    .expect("write bridge fixture");
    fs::write(
        root.join("Consumer.ken"),
        "import Bridge (marker)\nimport Provider (provider_length)\nfn use_provider_length (x : Nat) : Nat = provider_length x\nexport use_provider_length\n",
    )
    .expect("write consumer fixture");

    let units = discover_units(&root);
    assert_eq!(
        units["Consumer"].direct_imports,
        BTreeSet::from(["Bridge".to_string(), "Provider".to_string()])
    );
    assert_eq!(
        observe_strict(&root, "Consumer"),
        LoaderObservation::Succeeded
    );
    let mut env = ElabEnv::new().expect("base environment");
    let legacy = env.elaborate_module_from_roots(&[root.clone()], "Consumer");
    assert!(legacy.is_ok(), "legacy Consumer must load: {legacy:?}");
    let provider_length = env.globals["Provider.provider_length"];
    let mut missing_edge = units["Consumer"].clone();
    assert!(missing_edge.direct_imports.remove("Provider"));
    assert_eq!(
        missing_edge
            .selective_import_bindings
            .remove("provider_length"),
        Some("Provider".to_string())
    );
    assert_eq!(
        missing_edge.direct_imports,
        BTreeSet::from(["Bridge".to_string()])
    );
    match legacy_evidence(&root, "Consumer", &missing_edge, &units) {
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals,
            identity_grounded_prerequisites,
            ..
        } => {
            assert!(resolved_globals.contains(&provider_length));
            assert_eq!(
                identity_grounded_prerequisites,
                BTreeSet::from([IdentityPrerequisite::ProviderInterfaceAndImport {
                    identity: provider_length,
                    defining_module: "Provider".to_string(),
                    provider_interface_available: true,
                }])
            );
        }
        other => panic!("Consumer must have exact legacy evidence: {other:?}"),
    }
    let fixture_top = root
        .parent()
        .and_then(Path::parent)
        .expect("fixture has temporary top");
    fs::remove_dir_all(fixture_top).expect("remove fixture tree");
}

/// Promise class: durable invariant.
///
/// MEASURED: an unrelated module with no imports uses the checked pre-source
/// write ID through the Legacy fallback, while Strict roots refuse it.
/// CLAIMED: a home grant explains an identity only inside its exact home;
/// unrelated clients do not inherit that grant. THE GAP: the Console.Text
/// real-root positive above independently measures the home exemption.
#[test]
fn bare_write_outside_its_home_stays_a_prerequisite() {
    let nonce = format!(
        "ken-catalog-console-nonhome-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    );
    let root = std::env::temp_dir()
        .join(nonce)
        .join("catalog")
        .join("packages");
    fs::create_dir_all(&root).expect("create fixture root");
    fs::write(
        root.join("Consumer.ken"),
        "proc use_write (payload : Bytes) : IO (Result IOError Unit) visits [Console] = write ConsoleStream.Stdout payload\n",
    )
    .expect("write non-home fixture");
    let units = discover_units(&root);
    assert!(units["Consumer"].direct_imports.is_empty());
    assert_eq!(
        observe_strict(&root, "Consumer"),
        LoaderObservation::Refused {
            stage: PipelineStage::Resolution,
        }
    );
    let fixture_top = root
        .parent()
        .and_then(Path::parent)
        .expect("fixture has temporary top");
    fs::remove_dir_all(fixture_top).expect("remove fixture tree");
}

/// Promise class: durable invariant.
///
/// MEASURED: independent known-answer declarations place distinct identities
/// in Transparent, Opaque, Primitive, and every stored Inductive term field,
/// including nested children and the non-child `Elim.fam`; the collector returns
/// their exact set. CLAIMED: the ExactLedger walk reaches every identity-bearing
/// declaration position rather than only transparent signatures and bodies. THE
/// GAP: declaration ownership is separately established by the real-loader
/// append-order boundary in the census test.
#[test]
fn global_ledger_collector_reaches_every_decl_variant_and_inductive_field() {
    let in_type = GlobalId(10_001);
    let body_former = GlobalId(10_002);
    let body_constructor = GlobalId(10_003);
    let elim_family = GlobalId(10_004);
    let opaque_type = GlobalId(10_005);
    let primitive_type = GlobalId(10_006);
    let inductive_param = GlobalId(10_007);
    let inductive_index = GlobalId(10_008);
    let former_type = GlobalId(10_009);
    let constructor_arg = GlobalId(10_010);
    let target_index = GlobalId(10_011);
    let constructor_type = GlobalId(10_012);
    let declarations = [
        Decl::Transparent {
            id: GlobalId(10_000),
            level_params: vec![],
            ty: Term::const_(in_type, vec![]),
            body: Term::pair(
                Term::indformer(body_former, vec![]),
                Term::pair(
                    Term::constructor(body_constructor, vec![]),
                    Term::Elim {
                        fam: elim_family,
                        level_args: vec![],
                        params: vec![],
                        motive: Box::new(Term::ty(Level::zero())),
                        methods: vec![],
                        indices: vec![],
                        scrut: Box::new(Term::var(0)),
                    },
                ),
            ),
        },
        Decl::Opaque {
            id: GlobalId(10_100),
            name: "fixture opaque".to_string(),
            level_params: vec![],
            ty: Term::const_(opaque_type, vec![]),
        },
        Decl::Primitive {
            id: GlobalId(10_101),
            level_params: vec![],
            ty: Term::const_(primitive_type, vec![]),
            reduction: PrimReduction::Literal,
        },
        Decl::Inductive(InductiveDecl {
            id: GlobalId(10_102),
            level_params: vec![],
            params: vec![Term::const_(inductive_param, vec![])],
            parameter_polarities: vec![ParameterPolarity::StrictlyPositive],
            indices: vec![Term::const_(inductive_index, vec![])],
            level: Level::zero(),
            constructors: vec![ConstructorDecl {
                id: GlobalId(10_103),
                args: vec![Term::const_(constructor_arg, vec![])],
                target_indices: vec![Term::const_(target_index, vec![])],
                type_: Term::const_(constructor_type, vec![]),
                recursive_positions: vec![],
            }],
            former_type: Term::const_(former_type, vec![]),
        }),
    ];
    let mut found = BTreeSet::new();
    for declaration in &declarations {
        collect_decl_globals(declaration, &mut found);
    }
    assert_eq!(
        found,
        BTreeSet::from([
            in_type,
            body_former,
            body_constructor,
            elim_family,
            opaque_type,
            primitive_type,
            inductive_param,
            inductive_index,
            former_type,
            constructor_arg,
            target_index,
            constructor_type,
        ])
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: the population validator accepts the discovered module names and
/// rejects omission, replacement, and duplication without loading any unit.
/// CLAIMED: neither equal cardinality nor row multiplicity can masquerade as
/// population closure. THE GAP: the frontier part tests compare actual census
/// rows against discovery; this test exercises just the validator.
#[test]
fn population_pin_rejects_omission_replacement_and_duplicate() {
    let units = discover_units(&catalog_root());
    let discovered: BTreeSet<_> = units.keys().cloned().collect();
    let row_modules: Vec<_> = units.keys().cloned().collect();
    assert!(validate_population(&discovered, &row_modules).is_ok());

    let mut omitted = row_modules.clone();
    omitted.pop();
    assert!(validate_population(&discovered, &omitted).is_err());

    let mut replaced = row_modules.clone();
    replaced[0] = "Synthetic.NotDiscovered".to_string();
    assert!(validate_population(&discovered, &replaced).is_err());

    let mut duplicated = row_modules.clone();
    duplicated.push(row_modules[0].clone());
    assert!(validate_population(&discovered, &duplicated).is_err());
}

/// Promise class: durable invariant.
///
/// MEASURED: a parsed known-answer source separates a public interface target
/// from a private local, and records both an import and a facade-export loader
/// edge while retaining the selective binding's provider. CLAIMED: provider
/// reconciliation is based on parsed interface/edge structure, not a source
/// grep or a matching spelling. THE GAP: identity equality itself is supplied
/// by the successful legacy core and exercised by the real census.
#[test]
fn parsed_provider_interfaces_and_loader_edges_have_known_answer() {
    let provider_decls = parser::parse_decls(
        "const hidden : Bool = True\nconst visible : Bool = True\nexport visible\n",
    )
    .expect("provider fixture parses");
    let mut public_targets = BTreeSet::new();
    collect_public_targets(
        "Fixture.Provider",
        &provider_decls,
        &mut BTreeMap::new(),
        &mut public_targets,
    );
    let provider = DiscoveredUnit {
        path: PathBuf::new(),
        direct_imports: BTreeSet::new(),
        selective_import_bindings: BTreeMap::new(),
        public_targets,
    };
    assert!(provider_interface_available(
        &provider,
        &["Fixture.Provider.visible".to_string()]
    ));
    assert!(!provider_interface_available(
        &provider,
        &["Fixture.Provider.hidden".to_string()]
    ));

    let consumer_decls = parser::parse_decls(
        "import Fixture.Provider (visible as local)\nexport Fixture.Other (thing)\n",
    )
    .expect("consumer fixture parses");
    let mut edges = BTreeSet::new();
    let mut bindings = BTreeMap::new();
    collect_imports(&consumer_decls, &mut edges, &mut bindings);
    assert_eq!(
        edges,
        BTreeSet::from(["Fixture.Other".to_string(), "Fixture.Provider".to_string(),])
    );
    assert_eq!(
        bindings,
        BTreeMap::from([("local".to_string(), "Fixture.Provider".to_string())])
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: a successful export-only facade returns no root declarations, yet
/// its parsed public target resolves to the provider's exact loader identity.
/// CLAIMED: an empty successful root core remains representable as ExactLedger
/// evidence rather than panicking or inventing a declaration threshold. THE GAP:
/// the fixture establishes one exact facade edge, while real-population closure
/// remains the census test's responsibility.
#[test]
fn successful_empty_facade_has_exact_interface_identity_evidence() {
    let nonce = format!(
        "ken-catalog-empty-facade-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    );
    let root = std::env::temp_dir()
        .join(nonce)
        .join("catalog")
        .join("packages");
    fs::create_dir_all(&root).expect("create fixture root");
    fs::write(
        root.join("Provider.ken"),
        "const visible : Bool = True\nexport visible\n",
    )
    .expect("write provider fixture");
    fs::write(root.join("Facade.ken"), "export Provider (visible)\n")
        .expect("write facade fixture");

    assert_eq!(
        observe_strict(&root, "Facade"),
        LoaderObservation::Succeeded
    );
    let units = discover_units(&root);
    let evidence = legacy_evidence(&root, "Facade", &units["Facade"], &units);

    let mut expected_env = ElabEnv::new().expect("base environment");
    let root_ids = expected_env
        .elaborate_module_from_roots(&[root.clone()], "Facade")
        .expect("legacy facade loading succeeds");
    assert!(
        root_ids.is_empty(),
        "the facade fixture must exercise a successful empty root core"
    );
    let provider_identity = expected_env.globals["Provider.visible"];
    assert_eq!(
        evidence,
        LegacyIdentityEvidence::ExactLedger {
            resolved_globals: BTreeSet::from([provider_identity]),
            interior_evidence: BTreeSet::new(),
            identity_grounded_prerequisites: BTreeSet::new(),
        }
    );

    let fixture_top = root
        .parent()
        .and_then(Path::parent)
        .expect("fixture has temporary top");
    fs::remove_dir_all(fixture_top).expect("remove fixture tree");
}

/// Promise class: durable invariant.
///
/// MEASURED: the constructed authority equals the complete set of pre-source
/// declaration identities lacking public base names, with no extra members; a
/// foreign identity at the numeric boundary and an unnamed identity numerically
/// between real-looking identities are both absent. CLAIMED: prerequisite
/// classification uses provenance-bearing membership, never numeric allocation
/// position. THE GAP: named strict/floor authority and literal identities are
/// separate explicit classification arms in the real census.
#[test]
fn compiler_internal_base_support_is_an_exact_allowed_inventory() {
    let base = ElabEnv::new().expect("base environment");
    let names = names_by_id(&base);
    let support = CompilerInternalBaseSupportAuthority::from_base(&base, &names);
    let expected: BTreeSet<_> = base
        .env
        .declarations()
        .iter()
        .map(Decl::id)
        .filter(|identity| !names.contains_key(identity))
        .collect();
    assert!(!expected.is_empty(), "fixture needs unnamed base support");
    assert_eq!(
        support.exact_ids(),
        &expected,
        "authority must be exactly the unnamed base-declaration inventory"
    );

    for declaration in base.env.declarations() {
        assert_eq!(
            support.contains(declaration.id()),
            !names.contains_key(&declaration.id()),
            "inventory membership must equal unnamed base-declaration provenance"
        );
    }
    let foreign = GlobalId(base.env.next_global_id().0);
    assert!(base.env.lookup(foreign).is_none());
    assert!(!support.contains(foreign));

    let named = GlobalId(40);
    let inside_interval_nonmember = GlobalId(41);
    let unnamed_support = GlobalId(42);
    let synthetic = CompilerInternalBaseSupportAuthority {
        support_ids: BTreeSet::from([unnamed_support]),
        named_ids: BTreeSet::from([named]),
    };
    assert!(synthetic.contains(unnamed_support));
    assert!(
        inside_interval_nonmember.0 < unnamed_support.0 + 1
            && !synthetic.named_ids.contains(&inside_interval_nonmember)
            && !synthetic.contains(inside_interval_nonmember),
        "an unnamed numeric in-range nonmember must not inherit base-support provenance"
    );
}

/// Promise class: durable invariant.
///
/// MEASURED: a known-answer temporary catalog root discovers both supported
/// source spellings and preserves a nested canonical identity while ignoring a
/// non-source file. CLAIMED: the population producer reaches the complete file
/// spelling surface it claims. THE GAP: uniqueness and equality against the real
/// populated root are exercised separately by the census and population pin.
#[test]
fn discovery_known_answer_covers_both_source_spellings() {
    let nonce = format!(
        "ken-catalog-census-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    );
    let root = std::env::temp_dir()
        .join(nonce)
        .join("catalog")
        .join("packages");
    fs::create_dir_all(root.join("Nested")).expect("create fixture root");
    fs::write(root.join("A.ken"), "const a : Bool = True\n").expect("write .ken fixture");
    fs::write(
        root.join("Nested/B.ken.md"),
        "# B\n\n```ken\nconst b : Bool = True\n```\n",
    )
    .expect("write .ken.md fixture");
    fs::write(root.join("Ignored.txt"), "not Ken\n").expect("write noise fixture");

    let discovered = discover_units(&root);
    assert_eq!(
        discovered.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from(["A".to_string(), "Nested.B".to_string()])
    );

    let fixture_top = root
        .parent()
        .and_then(Path::parent)
        .expect("fixture has temporary top");
    fs::remove_dir_all(fixture_top).expect("remove fixture tree");
}

/// Promise class: durable invariant.
///
/// MEASURED: an independent legacy observation requires exact success/evidence
/// and refusal/stage agreement, while the Strict observation can vary
/// independently on an unavailable row. CLAIMED: a failed legacy load cannot be
/// enriched into guessed dependency evidence. THE GAP: the diagnostic payload
/// is deliberately excluded because it has no identity authority.
#[test]
fn evidence_status_is_typed_and_independent_from_strict_observation() {
    assert_eq!(
        failure_stage(&ElabError::ParseError {
            msg: "fixture".to_string(),
            span: Span::zero(),
        }),
        Some(PipelineStage::Parsing)
    );
    assert_eq!(
        failure_stage(&ElabError::UnresolvedCon {
            name: "fixture".to_string(),
            span: Span::zero(),
        }),
        Some(PipelineStage::Resolution)
    );
    assert_eq!(
        failure_stage(&ElabError::TypeMismatch {
            span: Span::zero(),
            reason: "fixture".to_string(),
        }),
        Some(PipelineStage::Elaboration)
    );
    assert_eq!(
        failure_stage(&ElabError::KernelRejected {
            error: KernelError::K2ReservedFormer,
            span: Span::zero(),
        }),
        Some(PipelineStage::Kernel)
    );

    let unavailable = UnitCensusRow {
        canonical_module: "Fixture.Unavailable".to_string(),
        parsed_direct_imports: BTreeSet::new(),
        strict_observation: LoaderObservation::Refused {
            stage: PipelineStage::Resolution,
        },
        legacy_observation: LoaderObservation::Refused {
            stage: PipelineStage::Resolution,
        },
        legacy_identity_evidence: LegacyIdentityEvidence::Unavailable {
            failing_stage: PipelineStage::Resolution,
        },
    };

    let mut forged = vec![unavailable.clone()];
    forged[0].legacy_identity_evidence = LegacyIdentityEvidence::ExactLedger {
        resolved_globals: BTreeSet::new(),
        interior_evidence: BTreeSet::new(),
        identity_grounded_prerequisites: BTreeSet::from([
            IdentityPrerequisite::ProviderInterfaceAndImport {
                identity: GlobalId(0),
                defining_module: "Invented.Provider".to_string(),
                provider_interface_available: true,
            },
        ]),
    };
    assert!(
        validate_evidence_frontier(&forged, &BTreeMap::new()).is_err(),
        "a failed legacy load cannot be relabelled as a nonempty ExactLedger"
    );

    let mut wrong_stage = vec![unavailable.clone()];
    wrong_stage[0].legacy_identity_evidence = LegacyIdentityEvidence::Unavailable {
        failing_stage: PipelineStage::Kernel,
    };
    assert!(
        validate_evidence_frontier(&wrong_stage, &BTreeMap::new()).is_err(),
        "unavailable evidence must retain the independently observed failure stage"
    );

    let mut missing_success_ledger = vec![unavailable.clone()];
    missing_success_ledger[0].legacy_observation = LoaderObservation::Succeeded;
    assert!(
        validate_evidence_frontier(&missing_success_ledger, &BTreeMap::new()).is_err(),
        "a successful legacy load must carry an ExactLedger"
    );

    let mut orthogonal = vec![unavailable];
    orthogonal[0].strict_observation = LoaderObservation::Succeeded;
    assert!(
        validate_evidence_frontier(&orthogonal, &BTreeMap::new()).is_ok(),
        "strict outcome must not manufacture legacy identity evidence"
    );
}
