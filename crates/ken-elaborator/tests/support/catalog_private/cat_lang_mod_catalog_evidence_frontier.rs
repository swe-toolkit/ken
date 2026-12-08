// Shared test helpers for the in-crate and integration rows.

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

fn defining_module(name: &str, modules_longest_first: &[String]) -> Option<String> {
    modules_longest_first
        .iter()
        .find(|module| name.starts_with(&format!("{module}.")))
        .cloned()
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

    /// A constructor of an unnamed base-support family, itself lacking a
    /// public base name, is base support by its family's provenance. Read
    /// from the checked constructor-to-family relation, never a name or a
    /// numeric range.
    fn contains_constructor(&self, env: &ElabEnv, identity: GlobalId) -> bool {
        !self.named_ids.contains(&identity)
            && env
                .env
                .constructor(identity)
                .is_some_and(|(family, _)| self.support_ids.contains(&family.id))
    }

    fn exact_ids(&self) -> &BTreeSet<GlobalId> {
        &self.support_ids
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
