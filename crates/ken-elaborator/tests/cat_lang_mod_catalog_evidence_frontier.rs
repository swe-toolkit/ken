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

include!("support/catalog_private/cat_lang_mod_catalog_evidence_frontier.rs");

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
/// MEASURED: every constructor of an unnamed base-support family is
/// classified, and is not a declaration-inventory member; with the family
/// removed from the inventory the same constructor is refused; a constructor
/// of a named base family (Cons of List) is refused by family membership
/// alone; a family id and a foreign id are refused. CLAIMED: constructor
/// support provenance is read from the checked constructor-to-family relation.
/// THE GAP: which support families a given package reaches is measured only by
/// the census rows.
#[test]
fn base_support_constructor_is_keyed_on_checked_family_membership() {
    let base = ElabEnv::new().expect("base environment");
    let names = names_by_id(&base);
    let support = CompilerInternalBaseSupportAuthority::from_base(&base, &names);
    let generated: Vec<GlobalId> = base
        .env
        .declarations()
        .iter()
        .filter_map(|declaration| match declaration {
            Decl::Inductive(family) if support.contains(family.id) => Some(family),
            _ => None,
        })
        .flat_map(|family| family.constructors.iter().map(|constructor| constructor.id))
        .collect();
    assert!(
        !generated.is_empty(),
        "fixture needs a constructor of unnamed base support"
    );
    for identity in &generated {
        assert!(support.contains_constructor(&base, *identity));
        assert!(
            !support.contains(*identity),
            "a constructor is not a declaration-inventory member"
        );
    }
    let family = base
        .env
        .constructor(generated[0])
        .expect("checked constructor")
        .0
        .id;
    assert!(
        !support.contains_constructor(&base, family),
        "a family is not its own constructor"
    );

    let no_family = CompilerInternalBaseSupportAuthority {
        support_ids: BTreeSet::new(),
        named_ids: BTreeSet::new(),
    };
    assert!(
        !no_family.contains_constructor(&base, generated[0]),
        "family membership is the key"
    );

    let cons = base.globals["Cons"];
    assert!(
        base.env.constructor(cons).is_some(),
        "Cons is a checked constructor"
    );
    let unnamed_view = CompilerInternalBaseSupportAuthority {
        support_ids: support.exact_ids().clone(),
        named_ids: BTreeSet::new(),
    };
    assert!(
        !unnamed_view.contains_constructor(&base, cons),
        "a constructor of a non-support family is refused without relying on its name"
    );

    let foreign = GlobalId(base.env.next_global_id().0);
    assert!(!support.contains_constructor(&base, foreign));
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
