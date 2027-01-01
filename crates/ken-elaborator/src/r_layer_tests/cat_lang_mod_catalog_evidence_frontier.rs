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

include!("../../tests/support/catalog_private/cat_lang_mod_catalog_evidence_frontier.rs");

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

/// Direct imports, prelude-floor identities, and grants to this package home
/// also bring their checked types and bodies. Those dependencies are not
/// additional source prerequisites of the importing unit. An inductive type
/// also brings the evidence families that the kernel generated with it, and
/// their constructors. They have no name, and the declaration of the type does
/// not mention them, so they are read from the kernel's own record of the type
/// and not recognized by their form.
fn explained_identity_closure(env: &ElabEnv, seed: BTreeSet<GlobalId>) -> BTreeSet<GlobalId> {
    let mut reached = seed;
    let mut pending = reached.iter().copied().collect::<Vec<_>>();
    while let Some(identity) = pending.pop() {
        let mut dependencies = BTreeSet::new();
        if let Some(declaration) = env.env.lookup(identity) {
            collect_decl_globals(declaration, &mut dependencies);
        }
        for family in env.env.all_supports_for(identity) {
            dependencies.insert(*family);
            if let Some(family) = env.env.inductive(*family) {
                dependencies.extend(family.constructors.iter().map(|ctor| ctor.id));
            }
        }
        for dependency in dependencies {
            if reached.insert(dependency) {
                pending.push(dependency);
            }
        }
    }
    reached
}

fn exact_public_target_identity(env: &ElabEnv, target: &str) -> Option<GlobalId> {
    env.globals.get(target).copied().or_else(|| {
        let surface_name = target.rsplit('.').next()?;
        env.globals.get(surface_name).copied()
    })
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
            || base_support.contains_constructor(&env, identity)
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
/// identities, and by the evidence families that the kernel generated with an
/// explained type. A written identity needs a direct explanation. THE GAP: this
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
/// MEASURED: two data types with a parameter, for each of which the kernel
/// records generated evidence families without a name. The closure from the one
/// type holds its families with their constructors, and none of the other type,
/// which it does not reach. CLAIMED: an imported type explains its generated
/// families, and a family of a type that the unit does not reach stays
/// unexplained. THE GAP: which pages use such a family is measured by the four
/// parts above.
#[test]
fn a_type_explains_only_its_own_generated_families() {
    let mut env = ElabEnv::new().expect("base environment");
    env.elaborate_file("data Near a = MkNear a | Far Nat\ndata Other a = MkOther a\n")
        .expect("both types are admitted");
    let named: BTreeSet<_> = env.globals.values().copied().collect();
    let reached = explained_identity_closure(&env, BTreeSet::from([env.globals["Near"]]));
    for (host, is_reached) in [("Near", true), ("Other", false)] {
        let families = env.env.all_supports_for(env.globals[host]);
        assert!(!families.is_empty(), "the kernel generates one for {host}");
        for id in families {
            let family = env.env.inductive(*id).expect("a family");
            assert!(!family.constructors.is_empty());
            for id in family.constructors.iter().map(|ctor| ctor.id).chain([*id]) {
                assert!(!named.contains(&id), "{host}: {id:?} has no name");
                assert_eq!(reached.contains(&id), is_reached, "{host}: {id:?}");
            }
        }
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
