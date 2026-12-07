#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::checked_core::{
    canonical_decl_bytes, emit_checked_core_package, CheckedCoreArtifactInputs, CheckedCorePackage,
    CheckedCorePackageHeader, CheckedCoreSemanticInputs, ConstructorMetadata, DataMetadata,
    LowerabilityStatus, StableSymbol, StableSymbolTable, SymbolNamespace,
};
use ken_elaborator::compiler_driver::{
    compile_ken_package_sources, prepare_native_target_sources, CompilerManifest, CompilerSource,
    CompilerTargetKind, TargetSelector,
};
use ken_elaborator::erasure::{erase_checked_core_package_for_target, ErasureError};
use ken_elaborator::omega_erasure::OmegaErasurePlan;
use ken_elaborator::{ElabEnv, ElabError};
use ken_interp::eval::{eval, EvalStore, EvalVal};
use ken_kernel::{Decl, GlobalId, Level, Term};
use ken_runtime::{
    evaluate_runtime_ir_expr, RuntimeDeclarationKind, RuntimeExpr, RuntimeGroundValue,
    RuntimeIrSeedEnvironment, RuntimeObservation, RuntimeProgram,
};

const NESTED_LIFT_NAT_THREE_SOURCE: &str = "data Bag (a : Type) : Type where { \
      Empty : Bag a ; One : a -> Bag a ; Join : Bag a -> Bag a -> Bag a \
    }\n\
    data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)\n\
    fn liftAdd (x : Nat) (y : Nat) : Nat = match x { \
      Zero |-> y ; Suc x2 |-> Suc (liftAdd x2 y) \
    }\n\
    fn liftSize (r : LiftRose) : Nat = match r { \
      LiftLeaf |-> Suc Zero ; \
      LiftNode b |-> Suc (match b { \
        Empty |-> Zero ; \
        One x |-> liftSize x ; \
        Join xs ys |-> liftAdd (recursive result for xs) \
                              (recursive result for ys) \
      }) \
    }\n\
    const liftSizeResult : Nat = liftSize \
      (LiftNode (Join LiftRose \
        (One LiftRose LiftLeaf) \
        (One LiftRose (LiftNode (Empty LiftRose)))))\n\
    const liftSizeDeepResult : Nat = liftSize \
      (LiftNode (Join LiftRose \
        (Join LiftRose \
          (Join LiftRose \
            (One LiftRose LiftLeaf) \
            (One LiftRose LiftLeaf)) \
          (Empty LiftRose)) \
        (Empty LiftRose)))";

fn decl_symbol(package: &str, name: &str) -> StableSymbol {
    StableSymbol::declaration(package, &[], name)
}

fn header(package: &str) -> CheckedCorePackageHeader {
    CheckedCorePackageHeader::v0(
        "ken-elaborator:data-match-lowering-test",
        "ken-kernel:test",
        "docs/program/wp/NC14-data-match-lowering.md",
        "spec/40-runtime/46-checked-core-package.md:test",
        StableSymbol::new(SymbolNamespace::Module, vec![package.to_string()]),
    )
}

fn table_many(entries: &[(GlobalId, StableSymbol)]) -> StableSymbolTable {
    let mut table = StableSymbolTable::new();
    for (id, symbol) in entries {
        table.insert_global(*id, symbol.clone());
    }
    table
}

fn lowered_body(program: &ken_runtime::RuntimeProgram, symbol: &StableSymbol) -> RuntimeExpr {
    let declaration = program
        .declarations
        .iter()
        .find(|declaration| declaration.symbol == symbol.to_string())
        .expect("lowered declaration exists");
    let RuntimeDeclarationKind::Transparent { body } = &declaration.kind else {
        panic!("expected transparent runtime declaration, got {declaration:?}");
    };
    body.clone()
}

fn runtime_observation_for_source(
    package_name: &str,
    target_name: &str,
    source: &str,
) -> RuntimeObservation {
    let target = decl_symbol(package_name, target_name);
    let out = compile_ken_package_sources(
        &CompilerManifest::new(package_name, Vec::new()),
        vec![CompilerSource::new("src/main.ken", source)],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(
                SymbolNamespace::Module,
                vec![package_name.to_string()],
            ),
            symbol: target.clone(),
            kind: CompilerTargetKind::Executable,
        },
    )
    .expect("source emits checked-core package and selected closure");
    let closure = out.closures.first().expect("selected target closure");
    let program =
        erase_checked_core_package_for_target(&out.package, closure.reachable_declarations.iter())
            .expect("source-derived data/match target lowers");
    let body = lowered_body(&program, &target);
    evaluate_runtime_ir_expr(&body, &RuntimeIrSeedEnvironment::empty())
        .expect("generated runtime IR evaluates")
}

fn interpreter_bool_for_source(source: &str, target_name: &str) -> bool {
    let mut env = ElabEnv::new().expect("prelude env");
    env.elaborate_file(source).expect("source elaborates");
    let target = env.globals[target_name];
    let body = match env.env.lookup(target) {
        Some(Decl::Transparent { body, .. }) => body.clone(),
        other => panic!("expected transparent target, got {:?}", other.map(|_| ())),
    };
    let mut store = EvalStore::new();
    match eval(&[], &body, &env.env, &mut store) {
        EvalVal::Ctor { id, args, .. } if id == env.globals["True"] && args.is_empty() => true,
        EvalVal::Ctor { id, args, .. } if id == env.globals["False"] && args.is_empty() => false,
        other => panic!("expected interpreter Bool constructor, got {other:?}"),
    }
}

fn assert_runtime_bool(observation: RuntimeObservation, expected: bool) {
    let expected_name = if expected { "::True" } else { "::False" };
    match observation {
        RuntimeObservation::Returned(RuntimeGroundValue::Constructor { constructor, args }) => {
            assert!(
                constructor.ends_with(expected_name),
                "expected runtime Bool constructor ending in {expected_name}, got {constructor}"
            );
            assert!(
                args.is_empty(),
                "Bool constructor must not carry runtime args"
            );
        }
        other => panic!("expected runtime Bool constructor observation, got {other:?}"),
    }
}

fn assert_runtime_and_interpreter_bool_agree(package_name: &str, target_name: &str, source: &str) {
    let interpreter = interpreter_bool_for_source(source, target_name);
    let runtime = runtime_observation_for_source(package_name, target_name, source);
    assert_runtime_bool(runtime, interpreter);
}

fn interpreter_nat_for_source(source: &str, target_name: &str) -> usize {
    fn count(value: EvalVal, zero: GlobalId, suc: GlobalId) -> usize {
        match value {
            EvalVal::Ctor { id, args, .. } if id == zero && args.is_empty() => 0,
            EvalVal::Ctor { id, args, .. } if id == suc && args.len() == 1 => {
                1 + count(args[0].clone(), zero, suc)
            }
            other => panic!("expected interpreter Nat constructor, got {other:?}"),
        }
    }

    let mut env = ElabEnv::new().expect("prelude env");
    env.elaborate_file(source).expect("source elaborates");
    let target = env.globals[target_name];
    let body = match env.env.lookup(target) {
        Some(Decl::Transparent { body, .. }) => body.clone(),
        other => panic!("expected transparent target, got {:?}", other.map(|_| ())),
    };
    let mut store = EvalStore::new();
    count(
        eval(&[], &body, &env.env, &mut store),
        env.globals["Zero"],
        env.globals["Suc"],
    )
}

fn nested_checked_runtime_program_for_source(
    package_name: &str,
    target_name: &str,
    source: &str,
) -> RuntimeProgram {
    let target = decl_symbol(package_name, target_name);
    prepare_native_target_sources(
        &CompilerManifest::new(package_name, Vec::new()),
        vec![CompilerSource::new("src/main.ken", source)],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(
                SymbolNamespace::Module,
                vec![package_name.to_string()],
            ),
            symbol: target,
            kind: CompilerTargetKind::Executable,
        },
    )
    .expect("recursive source emits a checked plan-bearing target")
    .runtime_program()
    .clone()
}

fn nested_unplanned_runtime_program_for_source(
    package_name: &str,
    target_name: &str,
    source: &str,
) -> RuntimeProgram {
    let target = decl_symbol(package_name, target_name);
    let out = compile_ken_package_sources(
        &CompilerManifest::new(package_name, Vec::new()),
        vec![CompilerSource::new("src/main.ken", source)],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(
                SymbolNamespace::Module,
                vec![package_name.to_string()],
            ),
            symbol: target,
            kind: CompilerTargetKind::Executable,
        },
    )
    .expect("recursive source emits checked core");
    let closure = out.closures.first().expect("selected target closure");
    erase_checked_core_package_for_target(&out.package, closure.reachable_declarations.iter())
        .expect("the unplanned control erases")
}

fn assert_nested_checked_pipeline_nat(
    package_name: &str,
    target_name: &str,
    source: &str,
    expected: usize,
    expected_declarations: &[&str],
) -> RuntimeProgram {
    let program = nested_checked_runtime_program_for_source(package_name, target_name, source);
    let target = decl_symbol(package_name, target_name);
    let target_symbol = target.to_string();
    // MEASURED: the exact RuntimeProgram declaration set produced by checked
    // erasure. CLAIMED: the selected target is in that population. THE GAP:
    // this durable checked/interpreter invariant does not claim native
    // realization; the D2 transition stop has its own control below.
    let declarations = program
        .declarations
        .iter()
        .map(|declaration| declaration.symbol.clone())
        .collect::<BTreeSet<_>>();
    let expected_declarations = expected_declarations
        .iter()
        .map(|name| decl_symbol(package_name, name).to_string())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        declarations, expected_declarations,
        "the checked-erasure declaration set changed"
    );
    assert!(
        declarations.contains(&target_symbol),
        "the erased declaration set must contain the selected \
         {target_name} declaration; erased input: {declarations:?}"
    );
    assert_eq!(interpreter_nat_for_source(source, target_name), expected);

    program
}

#[test]
fn liftrose_synthetic_witness_closes_owner_two_required_joins() {
    // Promise classes: the plan assertions are normative compatibility vectors
    // over compiler-owned checked identities. Native emission and the forwarding
    // observations are durable invariants; linked result parity is independently
    // exercised by `rt_nested_ih_native_realization`.
    //
    // MEASURED: the real checked target carries one oriented frame, two slots,
    // two call templates, and Runtime markers bound to each. Native lowering
    // enters both pending markers, realizes their exact authority, forwards the
    // recursive backedge before occurrence entry, and emits a verified object.
    // CLAIMED: checked nested-IH authority and the recursor protocol survive the
    // dual-emission realization without a selector refusal.
    // THE GAP: this test proves emission and exact protocol observations, while
    // the linked-artifact test proves the resulting Nat value.
    let package_name = "nested_inductive_native_stop_pkg";
    let target_name = "liftSizeResult";
    let expected = 3;
    let mut program = assert_nested_checked_pipeline_nat(
        package_name,
        target_name,
        NESTED_LIFT_NAT_THREE_SOURCE,
        expected,
        &["liftAdd", "liftSize", "liftSizeResult"],
    );

    let oriented_plan_symbol = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec![
            package_name.to_string(),
            "OrientedSubcontinuationPlanV1".to_string(),
        ],
    )
    .to_string();
    let oriented_plan = ken_runtime::OrientedSubcontinuationPlanV1::decode(
        program
            .erased_core
            .metadata
            .checked_core
            .metadata
            .get(&oriented_plan_symbol)
            .expect("the checked target must carry its compiler-derived oriented plan"),
    )
    .expect("the checked target's oriented plan validates");
    assert_eq!(oriented_plan.frames.len(), 1);
    let slots = oriented_plan
        .computational_ih_slots
        .iter()
        .map(|slot| {
            assert_eq!(slot.runtime_marker_locations.len(), 1);
            (
                slot.slot_template_id,
                slot.checked_match_ordinal,
                slot.recursive_position,
                slot.method_binder_ordinal,
                slot.frame_template_id,
                slot.segment_site_id,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(slots, vec![(0, 0, 2, 0, 0, 0), (1, 0, 3, 1, 0, 0)]);
    let calls = oriented_plan
        .computational_ih_calls
        .iter()
        .map(|call| {
            assert_eq!(call.runtime_marker_locations.len(), 1);
            (
                call.call_template_id,
                call.slot_template_id,
                call.arity,
                call.parent_frame_template_id,
                call.parent_segment_site_id,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        calls,
        vec![(0, 0, 0, Some(0), Some(0)), (1, 1, 0, Some(0), Some(0))]
    );

    let target = decl_symbol(package_name, target_name);
    let target_body = lowered_body(&program, &target);
    let example = ken_runtime::RuntimeExample {
        name: format!("{package_name}-{target_name}-native-emission"),
        checked_core_shape: "nested-inductive recursive Nat result".to_string(),
        ir: target_body,
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: StableSymbol::constructor(
                &decl_symbol(package_name, "Nat"),
                if expected == 0 { "Zero" } else { "Suc" },
            )
            .to_string(),
            args: Vec::new(),
        }),
    };
    program.examples = vec![example.clone()];
    let runtime = runtime_ir_report_for_example(
        &program,
        &example,
        "realized-backedge source-continuation frontier",
    );
    let scalar_merge_scope = ken_runtime::dasm_c2_scalar_merge_observation_scope();
    let realization_scope = ken_runtime::checked_ih_realization_observation_scope();
    let native = ken_runtime::emit_runtime_ir_object_with_cranelift(
        &program,
        &runtime,
        &ken_runtime::NativeSeedEnvironment::empty(
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        ),
        "ken_nested_ih_backedge_forward_frontier",
    );
    let observations = realization_scope.finish();
    let scalar_merge_arrivals = scalar_merge_scope.finish();
    let artifact =
        native.expect("nested checked IH emits after per-emission join and closure ownership");
    // This is the runnable real-checked-source replacement for the carried
    // RT-BODY-OCCURRENCE-PROVENANCE control. The old disposable projection's
    // owner 2 / four-join coordinates predated the realized recursor partition;
    // the current plan's exact per-emission population is the authority.
    //
    // MEASURED: all seven generated emissions close with required == consumed,
    // worker 6 alone owns join 44, join 50 is shared with F, and worker 5 owns
    // no join. Every sibling emission closes in the same attempt.
    // CLAIMED: join obligations and their exact disposition are keyed by the
    // generated emission rather than charged globally to a source owner.
    // THE GAP: this records successful closeout sets; the native/interpreter
    // test independently proves that the closed artifact executes to Nat 3.
    let join_closeouts = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::EmissionJoinCloseout {
                function,
                body_origin,
                required,
                consumed,
                dispositioned,
            } => Some((
                *function,
                *body_origin,
                required.clone(),
                consumed.clone(),
                dispositioned.clone(),
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        join_closeouts,
        vec![
            (0, 10, vec![10], vec![10], vec![]),
            (1, 101, vec![101], vec![101], vec![]),
            (2, 22, vec![16, 22], vec![16, 22], vec![]),
            (
                3,
                82,
                vec![30, 33, 36, 50, 72, 73],
                vec![30, 33, 36, 50, 72, 73],
                vec![],
            ),
            (4, 91, vec![91], vec![91], vec![]),
            (5, 61, vec![], vec![], vec![]),
            (6, 50, vec![44, 50], vec![44, 50], vec![]),
        ],
        "each generated emission must close exactly its own join population: \
         {observations:#?}"
    );

    // Promise class: normative compatibility vector over compiler-issued source
    // identities, plus a durable lifetime/ownership invariant.
    // MEASURED: the two escaping result closures each transfer through a
    // distinct InvocationAggregate. PFI5's body-50 environment contains the ten
    // exact source captures, all as carried words copied by value.
    // CLAIMED: the retained body-61 emission owns its own frame-independent
    // activation-arena environment and does not borrow PFI4's environment.
    // THE GAP: ActivationOwned is durable across generated PFI returns, not
    // beyond the surrounding native invocation; no stronger lifetime is claimed.
    let boundary_environments = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::BoundaryClosureTransfer {
                owner,
                seat,
                body_origin,
                capture_origins,
                capture_phases,
                record: _,
                allocation,
                lifetime,
            } => Some((
                owner.clone(),
                *seat,
                *body_origin,
                capture_origins.clone(),
                capture_phases.clone(),
                *allocation,
                *lifetime,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        boundary_environments,
        vec![
            (
                "Predeclared(PredeclaredFunctionId(4))".to_string(),
                85,
                82,
                vec![84, 83],
                vec!["Carried", "Carried"],
                "InvocationAggregate",
                "ActivationOwned",
            ),
            (
                "Predeclared(PredeclaredFunctionId(5))".to_string(),
                61,
                50,
                vec![60, 59, 58, 57, 56, 55, 54, 53, 52, 51],
                vec!["Carried"; 10],
                "InvocationAggregate",
                "ActivationOwned",
            ),
        ],
        "each escaping closure must use its own emission-owned by-value \
         environment: {observations:#?}"
    );
    let environment_records = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::BoundaryClosureTransfer {
                record,
                ..
            } => Some(*record),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        environment_records.len(),
        2,
        "the two emissions must not alias one environment record"
    );
    assert!(
        scalar_merge_arrivals.is_empty(),
        "the parent-frontier refusal remains before the existing scalar-merge in-edge: \
         {scalar_merge_arrivals:#?}"
    );
    let pending = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::PendingMarker {
                call_template_id,
                kind,
                ..
            } => Some((*call_template_id, *kind)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        pending,
        vec![
            (
                0,
                ken_runtime::CheckedComputationalIHInvocationKind::OrdinaryApplication,
            ),
            (
                1,
                ken_runtime::CheckedComputationalIHInvocationKind::OrdinaryApplication,
            ),
        ],
        "each exact checked application must mint one pending marker before realization: \
         {observations:#?}"
    );
    let realized = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::RealizedInvocation {
                call_template_id,
                slot_template_id,
                parent_frame_template_id,
                parent_segment_site_id,
                frame_count,
                slot_count,
                call_count,
            } => Some((
                *call_template_id,
                *slot_template_id,
                *parent_frame_template_id,
                *parent_segment_site_id,
                *frame_count,
                *slot_count,
                *call_count,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        realized,
        vec![(0, 0, 0, 0, 1, 2, 2), (1, 1, 0, 0, 1, 2, 2)],
        "the pending marker must resolve the exact call, slot, parent, and complete plan: \
         {observations:#?}"
    );
    // MEASURED: the exact forwarded RoutedAnswer keeps its incoming route,
    // role, and next continuation, while no occurrence-entry attempt sees the
    // RecursiveBackedge operand.
    // CLAIMED: this is propagation rather than a new value or an occurrence-plan
    // consumption. THE GAP: linked execution is checked by the independent
    // native/interpreter parity test.
    let forwards = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::SourceMatchBackedgeForward {
                route_kind,
                role_kind,
                continuation_kinds,
            } => Some((*route_kind, *role_kind, continuation_kinds.clone())),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        forwards,
        vec![("DirectScrutinee", "Scrutinee", vec!["TerminalResumeOuter"],)],
        "the ordinary Match must preserve the exact route, role, and next continuation it \
         received: {observations:#?}"
    );
    let entered_backedges = observations
        .iter()
        .filter_map(|event| {
            match event {
            ken_runtime::CheckedIhRealizationObservation::SourceMatchOccurrencePlanEntryAttempt {
                operand_kind,
            } if *operand_kind == "RecursiveBackedge" => Some(*operand_kind),
            _ => None,
        }
        })
        .collect::<Vec<_>>();
    assert!(
        entered_backedges.is_empty(),
        "the RecursiveBackedge forward must happen before ordinary-Match occurrence entry: \
         {observations:#?}"
    );
    let match_refusals = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::MatchRefusal { site, operand_kind } => {
                Some((*site, *operand_kind))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        match_refusals,
        Vec::<(ken_runtime::CheckedIhMatchRefusalSite, &'static str)>::new(),
        "the realized RecursiveBackedge must leave the source Match seat without a refusal: \
         {observations:#?}"
    );
    assert!(artifact.verifier_passed);
    assert_eq!(
        artifact.entry_symbol,
        "ken_nested_ih_backedge_forward_frontier"
    );
}

#[test]
fn checked_ih_abi_and_match_refusal_site_are_discriminated_before_authority() {
    // Promise class: normative compatibility vector. The selected static case
    // contributes one matched field followed by two captures; their positions
    // are the declared unit-call ABI, not an incidental vector length.
    //
    // The unplanned twin is deliberate: D4's vector is constructed before the
    // authority stop, and the same-seat negative keeps the source-machine
    // refusal live after the planned twin forwards its RecursiveBackedge.
    let package_name = "nested_inductive_native_unplanned_control_pkg";
    let target_name = "liftSizeResult";
    let expected = 3;
    let mut program = nested_unplanned_runtime_program_for_source(
        package_name,
        target_name,
        NESTED_LIFT_NAT_THREE_SOURCE,
    );
    let target = decl_symbol(package_name, target_name);
    let example = ken_runtime::RuntimeExample {
        name: "checked-ih-unplanned-abi-control".to_string(),
        checked_core_shape: "unplanned nested-inductive control".to_string(),
        ir: lowered_body(&program, &target),
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: StableSymbol::constructor(
                &decl_symbol(package_name, "Nat"),
                if expected == 0 { "Zero" } else { "Suc" },
            )
            .to_string(),
            args: Vec::new(),
        }),
    };
    program.examples = vec![example.clone()];
    let runtime = runtime_ir_report_for_example(&program, &example, "checked-IH D4/D5 control");
    let scope = ken_runtime::checked_ih_realization_observation_scope();
    let native = ken_runtime::emit_runtime_ir_object_with_cranelift(
        &program,
        &runtime,
        &ken_runtime::NativeSeedEnvironment::empty(
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        ),
        "ken_checked_ih_unplanned_control",
    );
    let observations = scope.finish();
    let abi = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::StaticMatchCaseCallAbi {
                matched_field_count,
                capture_count,
                matched_field_prefix_in_source_order,
            } => Some((
                *matched_field_count,
                *capture_count,
                *matched_field_prefix_in_source_order,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        abi,
        vec![(1, 2, true), (1, 2, true)],
        "D4 observes both non-degenerate constructions and pins matched fields before captures: \
         {observations:#?}"
    );
    let refusals = observations
        .iter()
        .filter_map(|event| match event {
            ken_runtime::CheckedIhRealizationObservation::MatchRefusal { site, operand_kind } => {
                Some((*site, *operand_kind))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        refusals,
        vec![(
            ken_runtime::CheckedIhMatchRefusalSite::SourceMachineSelector,
            "ComputationalRecursorClosure",
        )],
        "D5 must identify the source-machine emitter and its unrealized capsule: \
         {observations:#?}"
    );
    assert!(matches!(
        native,
        Err(ken_runtime::CraneliftBackendError::Unsupported(refusal))
            if refusal.construct == "Match"
                && refusal.reason == "scrutinee is not a constructor value"
    ));
}

#[test]
fn option_match_payload_binding_lowers_and_matches_interpreter() {
    let source = "const target : Bool = \
        match Some Bool True { None |-> False ; Some x |-> x }";

    assert_runtime_and_interpreter_bool_agree("nc14_option_pkg", "target", source);
}

#[test]
fn result_match_payload_binding_lowers_and_matches_interpreter() {
    let source = "const target : Bool = \
        match Ok Unit Bool True { Err e |-> False ; Ok x |-> x }";

    assert_runtime_and_interpreter_bool_agree("nc14_result_pkg", "target", source);
}

#[test]
fn user_data_two_payload_binders_preserve_de_bruijn_order() {
    let source = "data PairBool = PairBoolMk Bool Bool\n\
        const target : Bool = \
        match PairBoolMk True False { PairBoolMk x y |-> x }";

    assert_runtime_and_interpreter_bool_agree("nc14_pair_pkg", "target", source);
}

#[test]
fn nested_recursive_bag_rose_elaborates_checks_erases_and_interprets_at_nat_three() {
    // Promise class: durable invariant. The surface selector consumes both
    // recursive Join results through elaboration, final kernel checking,
    // checked-artifact erasure, and interpreter evaluation. Native realization
    // is intentionally outside this durable assertion.
    assert_nested_checked_pipeline_nat(
        "nested_inductive_pkg",
        "liftSizeResult",
        NESTED_LIFT_NAT_THREE_SOURCE,
        3,
        &["liftAdd", "liftSize", "liftSizeResult"],
    );
}

fn scalar_merge_observations_for_program(
    program: &mut RuntimeProgram,
    example: ken_runtime::RuntimeExample,
    entry_symbol: &str,
) -> Vec<ken_runtime::DasmC2ScalarMergeObservation> {
    program.examples = vec![example.clone()];
    let runtime =
        runtime_ir_report_for_example(program, &example, "RT-DYNAMIC-ARM-SCALAR-MERGE c2 control");
    let scope = ken_runtime::dasm_c2_scalar_merge_observation_scope();
    let _later_native_result = ken_runtime::emit_runtime_ir_object_with_cranelift(
        program,
        &runtime,
        &ken_runtime::NativeSeedEnvironment::empty(
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        ),
        entry_symbol,
    );
    scope.finish()
}

fn runtime_ir_report_for_example(
    program: &RuntimeProgram,
    example: &ken_runtime::RuntimeExample,
    evidence_source: &str,
) -> ken_runtime::RuntimeIrRunReport {
    let artifact = ken_runtime::RuntimeArtifactIdentity {
        package_identity: program.package_identity.clone(),
        core_semantic_hash: program.core_semantic_hash,
        artifact_hash: program.artifact_hash,
    };
    let target = ken_runtime::RuntimeIrTargetIdentity::from_example(&example);
    let unavailable = |reason: &str| ken_runtime::RuntimeIrEvidenceFact::Unavailable {
        reason: reason.to_string(),
    };
    ken_runtime::RuntimeIrRunReport {
        evaluator: ken_runtime::RuntimeIrEvaluator::DirectRuntimeIrEvaluatorV1,
        target: target.clone(),
        artifact: artifact.clone(),
        observation: ken_runtime::RuntimeIrObservation {
            artifact,
            target: target.clone(),
            observation: example.observation.clone(),
            evidence_source: evidence_source.to_string(),
        },
        evidence: ken_runtime::RuntimeIrRunEvidence {
            package_identity: program.package_identity.clone(),
            core_semantic_hash: program.core_semantic_hash,
            runtime_artifact_hash: program.artifact_hash,
            target_example: target.example.clone(),
            checked_core_shape: target.checked_core_shape.clone(),
            evidence_sources: BTreeMap::new(),
            unavailable: BTreeSet::new(),
        },
        trust: ken_runtime::RuntimeIrTrustReport {
            tier: ken_runtime::RuntimeIrTrustTier::RuntimeIrObservation,
            evaluator: unavailable("the control supplies a comparison input"),
            interpreter_oracle: unavailable("reported separately by the caller"),
            native_backend: unavailable("measured by the native-emission attempt"),
            object_artifact: unavailable("measured by the native-emission attempt"),
            linker: unavailable("outside this emission-only control"),
            source_level_proof: unavailable("outside this runtime control"),
        },
    }
}

#[test]
fn d5_native_scalar_merge_admits_checked_structural_nat() {
    // Promise class: durable invariant. The package-backed D5 source has one
    // Nat-valued carried Match arm. Its exact checked constructor authority
    // must fold that operand to StructuralNat before the scalar merge; later
    // native stages are deliberately outside this assertion.
    let package = "nested_inductive_pkg";
    let target_name = "liftSize";
    let source = "data Bag (a : Type) : Type where { \
          Empty : Bag a ; One : a -> Bag a ; Join : a -> a -> Bag a \
        }\n\
        data LiftRose = LiftLeaf | LiftNode (Bag LiftRose)\n\
        fn liftAdd (x : Nat) (y : Nat) : Nat = match x { \
          Zero |-> y ; Suc x2 |-> Suc (liftAdd x2 y) \
        }\n\
        fn liftSize (r : LiftRose) : Nat = match r { \
          LiftLeaf |-> Suc Zero ; \
          LiftNode b |-> match b { \
            Empty |-> Suc Zero ; \
            One x |-> Suc (liftSize x) ; \
            Join x y |-> Suc (liftAdd (liftSize x) (liftSize y)) \
          } \
        }\n\
        const liftSizeResult : Nat = liftSize \
          (LiftNode (Join LiftRose LiftLeaf (LiftNode (Empty LiftRose))))";
    let mut program = nested_checked_runtime_program_for_source(package, target_name, source);
    let rose = decl_symbol(package, "LiftRose");
    let bag = decl_symbol(package, "Bag");
    let leaf = RuntimeExpr::Construct {
        constructor: StableSymbol::constructor(&rose, "LiftLeaf").to_string(),
        args: Vec::new(),
    };
    let empty = RuntimeExpr::Construct {
        constructor: StableSymbol::constructor(&bag, "Empty").to_string(),
        args: Vec::new(),
    };
    let sample = RuntimeExpr::Construct {
        constructor: StableSymbol::constructor(&rose, "LiftNode").to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: StableSymbol::constructor(&bag, "Join").to_string(),
            args: vec![
                leaf,
                RuntimeExpr::Construct {
                    constructor: StableSymbol::constructor(&rose, "LiftNode").to_string(),
                    args: vec![empty],
                },
            ],
        }],
    };
    let ir = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::DeclarationRef {
            symbol: decl_symbol(package, target_name).to_string(),
        }),
        args: vec![sample],
    };
    program.declarations.retain(|declaration| {
        declaration.symbol == decl_symbol(package, "liftAdd").to_string()
            || declaration.symbol == decl_symbol(package, "liftSize").to_string()
    });
    let example = ken_runtime::RuntimeExample {
        name: "dasm-c2-structural-nat".to_string(),
        checked_core_shape: "nested-inductive-nat-three".to_string(),
        ir,
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: format!("ctor:{package}::Nat::Suc"),
            args: vec![],
        }),
    };
    let observations =
        scalar_merge_observations_for_program(&mut program, example, "ken_dasm_c2_structural_nat");
    let d5_arrivals = observations
        .iter()
        .filter(|observation| {
            observation.construct == "a carried `Match` arm"
                && observation.operand_kind == "StructuralNat"
        })
        .collect::<Vec<_>>();
    assert_eq!(
        d5_arrivals.len(),
        1,
        "the real D5 fixture has one Nat-valued carried Match arm: {observations:#?}"
    );
    assert!(
        d5_arrivals[0].admitted,
        "the exact StructuralNat operand must be admitted at the scalar merge"
    );
    assert_eq!(
        d5_arrivals[0].constructor, None,
        "StructuralNat must not retain an unfolded constructor identity"
    );
    let nat_zero = StableSymbol::constructor(&decl_symbol(package, "Nat"), "Zero").to_string();
    let nat_suc = StableSymbol::constructor(&decl_symbol(package, "Nat"), "Suc").to_string();
    assert!(
        observations.iter().all(|observation| {
            observation.constructor.as_deref() != Some(nat_zero.as_str())
                && observation.constructor.as_deref() != Some(nat_suc.as_str())
        }),
        "checked Nat must not reach the scalar merge as an unfolded constructor: {observations:#?}"
    );
}

#[test]
fn peano_shaped_user_data_remains_an_exact_constructor() {
    // Promise class: durable invariant. Exact checked Nat identity, not a
    // nullary-plus-unary recursive shape, is what licenses StructuralNat.
    let package = "dasm_c2_user_data_pkg";
    let source = "data Peanoish = PZero | PSuc Peanoish\n\
        data Switch = Hit | Miss\n\
        fn target (switch : Switch) : Peanoish = match switch { \
          Hit |-> PSuc PZero ; Miss |-> PZero \
        }";
    let mut program = nested_checked_runtime_program_for_source(package, "target", source);
    program
        .declarations
        .retain(|declaration| declaration.symbol == decl_symbol(package, "target").to_string());
    let switch = decl_symbol(package, "Switch");
    let peanoish = decl_symbol(package, "Peanoish");
    let psuc = StableSymbol::constructor(&peanoish, "PSuc").to_string();
    let example = ken_runtime::RuntimeExample {
        name: "dasm-c2-user-data-boundary".to_string(),
        checked_core_shape: "Peano-shaped user Data remains nominal".to_string(),
        ir: RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::DeclarationRef {
                symbol: decl_symbol(package, "target").to_string(),
            }),
            args: vec![RuntimeExpr::Construct {
                constructor: StableSymbol::constructor(&switch, "Hit").to_string(),
                args: Vec::new(),
            }],
        },
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: psuc.clone(),
            args: Vec::new(),
        }),
    };
    let observations =
        scalar_merge_observations_for_program(&mut program, example, "ken_dasm_c2_user_data");
    let psuc_arrivals = observations
        .iter()
        .filter(|observation| observation.constructor.as_deref() == Some(psuc.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        psuc_arrivals.len(),
        1,
        "the selected unary user constructor must reach the real merge seat once: {observations:#?}"
    );
    assert_eq!(psuc_arrivals[0].operand_kind, "Constructor");
    assert!(
        !psuc_arrivals[0].admitted,
        "Peano shape alone must not enter the StructuralNat admission"
    );
}

#[test]
fn nested_recursive_bag_join_residual_folds_all_leaves_at_nat_three() {
    // Promise class: durable invariant. Three residual Join layers separate
    // the outer node from both leaves, so a finite unroll or depth snapshot
    // cannot obtain the expected result without consuming the generated fold.
    // Native realization is intentionally outside this durable assertion.
    assert_nested_checked_pipeline_nat(
        "nested_inductive_deep_pkg",
        "liftSizeDeepResult",
        NESTED_LIFT_NAT_THREE_SOURCE,
        3,
        &["liftAdd", "liftSize", "liftSizeDeepResult"],
    );
}

#[test]
fn nested_recursive_bag_dropped_join_fold_reaches_nat_one() {
    // Promise class: durable invariant and AC-4 discriminator. This mutation
    // preserves the recursive constructor and a well-typed lifted method, but
    // drops both residual results at the natural fold site. The same pipeline
    // then observes 1 rather than the named witnesses' required 3.
    let source = NESTED_LIFT_NAT_THREE_SOURCE.replacen(
        "Join xs ys |-> liftAdd (recursive result for xs) \
                              (recursive result for ys)",
        "Join xs ys |-> Zero",
        1,
    );
    assert_ne!(source, NESTED_LIFT_NAT_THREE_SOURCE);
    // Native realization is intentionally outside this durable assertion.
    assert_nested_checked_pipeline_nat(
        "nested_inductive_dropped_fold_pkg",
        "liftSizeResult",
        &source,
        1,
        &["liftSize", "liftSizeResult"],
    );
}

#[test]
fn nested_recursive_bag_type_result_rejects_induction_hypothesis_spelling() {
    // Promise class: durable invariant. The selected Nat result is
    // Type-classified, so the inverse Omega spelling must reject with the
    // exact classifier diagnostic and required surface spelling.
    let source = NESTED_LIFT_NAT_THREE_SOURCE.replacen(
        "recursive result for xs",
        "induction hypothesis for xs",
        1,
    );
    assert_ne!(source, NESTED_LIFT_NAT_THREE_SOURCE);

    let mut env = ElabEnv::new().expect("prelude env");
    assert!(matches!(
        env.elaborate_file(&source),
        Err(ElabError::RecursiveResultSortMismatch {
            required_spelling: "recursive result for",
            ..
        })
    ));
}

#[test]
fn nested_inductive_elaboration_preserves_trusted_base_set() {
    // Durable invariant (AC-K10): generated support families are checked
    // inductives, so nested admission cannot add or replace an unchecked
    // assumption in the declaration trust ledger.
    let mut env = ElabEnv::new().expect("prelude env");
    let before: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    env.elaborate_file(NESTED_LIFT_NAT_THREE_SOURCE)
        .expect("nested inductive source elaborates and admits");
    let after: BTreeSet<_> = env.env.trusted_base().into_iter().collect();
    assert_eq!(
        before, after,
        "nested support generation must preserve the exact trusted_base() set"
    );
}

#[test]
fn duplicate_nested_lift_arm_is_reachability_error() {
    // Durable invariant: the residual-All path consumes every source arm just
    // as the ordinary dependent-match path does. Keep the accepted fixture as
    // the positive side, and change only one duplicate-arm axis here.
    let source = NESTED_LIFT_NAT_THREE_SOURCE.replacen(
        "Empty |-> Zero ; ",
        "Empty |-> Zero ; Empty |-> Zero ; ",
        1,
    );
    assert_ne!(
        source, NESTED_LIFT_NAT_THREE_SOURCE,
        "duplicate-arm mutation must change the shared fixture"
    );

    let mut env = ElabEnv::new().expect("prelude env");
    match env.elaborate_file(&source) {
        Err(ElabError::ReachabilityError { .. }) => {}
        Ok(_) => panic!("duplicate nested lift arm was silently accepted"),
        Err(other) => panic!("expected ReachabilityError, got {other}"),
    }
}

#[test]
fn nested_dependent_motive_consumes_correlated_child_proofs() {
    let source = "data ProofBag (a : Type) : Type where { \
          ProofEmpty : ProofBag a ; ProofOne : a -> ProofBag a ; \
          ProofJoin : a -> a -> ProofBag a \
        }\n\
        data ProofRose = ProofLeaf | ProofNode (ProofBag ProofRose)\n\
        fn allGoodType (r : ProofRose) : Omega = match r { \
          ProofLeaf |-> Top ; \
          ProofNode b |-> match b { \
            ProofEmpty |-> Top ; \
            ProofOne x |-> allGoodType x ; \
            ProofJoin x y |-> And (allGoodType x) (allGoodType y) \
          } \
        }\n\
        theorem allGood (r : ProofRose) : allGoodType r = match r { \
          ProofLeaf |-> Proved ; \
          ProofNode b |-> match b { \
            ProofEmpty |-> Proved ; \
            ProofOne x |-> allGood x ; \
            ProofJoin x y |-> and_intro \
              (allGoodType x) (allGoodType y) (allGood x) (allGood y) \
          } \
        }";

    let mut env = ElabEnv::new().expect("prelude env");
    catalog_roots::load(&mut env, "Core.Logic.Conjunction");
    env.elaborate_file("import Core.Logic.Conjunction (And, and_intro)")
        .expect("select the checked propositional conjunction and introduction");
    env.elaborate_file(source)
        .expect("dependent nested lift proof elaborates");
}

fn bool_data_symbols(package: &str) -> (StableSymbol, StableSymbol, StableSymbol) {
    let bool_ty = decl_symbol(package, "Bool");
    let false_ctor = StableSymbol::constructor(&bool_ty, "False");
    let true_ctor = StableSymbol::constructor(&bool_ty, "True");
    (bool_ty, false_ctor, true_ctor)
}

fn constant_type_motive(scrut_ty: Term, ret_ty: Term) -> Term {
    Term::Ascript(
        Box::new(Term::lam(scrut_ty.clone(), ret_ty)),
        Box::new(Term::pi(scrut_ty, Term::ty(Level::zero()))),
    )
}

fn proof_only_motive(scrut_ty: Term) -> Term {
    Term::Ascript(
        Box::new(Term::lam(scrut_ty.clone(), Term::Omega(Level::zero()))),
        Box::new(Term::pi(scrut_ty, Term::Omega(Level::zero()))),
    )
}

fn data_match_package(package_name: &str) -> (CheckedCorePackage, StableSymbol) {
    let target = decl_symbol(package_name, "target");
    let target_id = GlobalId(1);
    let bool_id = GlobalId(10);
    let false_id = GlobalId(11);
    let true_id = GlobalId(12);
    let (bool_ty, false_ctor, true_ctor) = bool_data_symbols(package_name);
    let table = table_many(&[
        (target_id, target.clone()),
        (bool_id, bool_ty.clone()),
        (false_id, false_ctor.clone()),
        (true_id, true_ctor.clone()),
    ]);
    let scrut_ty = Term::IndFormer {
        id: bool_id,
        level_args: Vec::new(),
    };
    let body = Term::Elim {
        fam: bool_id,
        level_args: Vec::new(),
        params: Vec::new(),
        motive: Box::new(constant_type_motive(
            scrut_ty.clone(),
            Term::Type(Level::zero()),
        )),
        methods: vec![
            Term::Constructor {
                id: false_id,
                level_args: Vec::new(),
            },
            Term::Constructor {
                id: true_id,
                level_args: Vec::new(),
            },
        ],
        indices: Vec::new(),
        scrut: Box::new(Term::Constructor {
            id: true_id,
            level_args: Vec::new(),
        }),
    };
    let decl = Decl::Transparent {
        id: target_id,
        level_params: Vec::new(),
        ty: scrut_ty,
        body,
    };

    let mut semantic = CheckedCoreSemanticInputs::default();
    for symbol in [&target, &bool_ty, &false_ctor, &true_ctor] {
        semantic.symbols.insert(symbol.clone());
        semantic
            .lowerability
            .insert(symbol.clone(), LowerabilityStatus::Supported);
    }
    semantic
        .declarations
        .insert(target.clone(), canonical_decl_bytes(&decl, &table).unwrap());
    // Synthetic package-view refusal fixtures do not carry a typed GlobalEnv.
    // An explicit empty plan keeps their non-erasure failure lane reachable.
    semantic
        .omega_erasure_plans
        .insert(target.clone(), OmegaErasurePlan::default());
    semantic.data_metadata.insert(
        bool_ty.clone(),
        DataMetadata {
            parameter_count: 0,
            index_count: 0,
            constructors: vec![
                ConstructorMetadata {
                    symbol: false_ctor,
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: true_ctor,
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
            ],
            eliminator: LowerabilityStatus::Supported,
            lowerability: LowerabilityStatus::Supported,
        },
    );
    let package = emit_checked_core_package(
        header(package_name),
        CheckedCoreArtifactInputs {
            semantic,
            source_identity: BTreeMap::new(),
            annotations: BTreeMap::new(),
        },
    )
    .unwrap();
    (package, target)
}

fn replace_body(
    package: &mut CheckedCorePackage,
    target: &StableSymbol,
    body: Term,
    table: &StableSymbolTable,
) {
    let decl = Decl::Transparent {
        id: GlobalId(1),
        level_params: Vec::new(),
        ty: Term::Type(Level::zero()),
        body,
    };
    package
        .artifact
        .semantic
        .declarations
        .insert(target.clone(), canonical_decl_bytes(&decl, table).unwrap());
    let header = package.header.clone();
    let artifact = package.artifact.clone();
    *package = emit_checked_core_package(header, artifact).expect("package re-emits");
}

fn erasure_lane(package: &CheckedCorePackage, target: &StableSymbol) -> &'static str {
    let err = erase_checked_core_package_for_target(package, [target])
        .expect_err("package must reject before runtime program success");
    match err {
        ErasureError::ExpressionLowering { lane, .. } => lane,
        other => panic!("expected expression lowering error, got {other:?}"),
    }
}

#[test]
fn stale_constructor_identity_rejects_before_runtime_program_success() {
    let (mut package, target) = data_match_package("nc14_stale_ctor_pkg");
    let ghost = StableSymbol::constructor(&decl_symbol("nc14_stale_ctor_pkg", "Ghost"), "MadeUp");
    let table = table_many(&[(GlobalId(1), target.clone()), (GlobalId(99), ghost)]);
    replace_body(
        &mut package,
        &target,
        Term::Constructor {
            id: GlobalId(99),
            level_args: Vec::new(),
        },
        &table,
    );

    assert_eq!(
        erasure_lane(&package, &target),
        "stale_constructor_identity"
    );
}

#[test]
fn missing_match_branch_data_rejects_before_runtime_program_success() {
    let (mut package, target) = data_match_package("nc14_missing_branch_pkg");
    let (bool_ty, false_ctor, true_ctor) = bool_data_symbols("nc14_missing_branch_pkg");
    let table = table_many(&[
        (GlobalId(1), target.clone()),
        (GlobalId(10), bool_ty),
        (GlobalId(11), false_ctor),
        (GlobalId(12), true_ctor),
    ]);
    replace_body(
        &mut package,
        &target,
        Term::Elim {
            fam: GlobalId(10),
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(constant_type_motive(
                Term::IndFormer {
                    id: GlobalId(10),
                    level_args: Vec::new(),
                },
                Term::Type(Level::zero()),
            )),
            methods: vec![Term::Constructor {
                id: GlobalId(11),
                level_args: Vec::new(),
            }],
            indices: Vec::new(),
            scrut: Box::new(Term::Constructor {
                id: GlobalId(12),
                level_args: Vec::new(),
            }),
        },
        &table,
    );

    assert_eq!(erasure_lane(&package, &target), "missing_match_branch_data");
}

#[test]
fn unreadable_match_motive_sort_rejects_before_runtime_program_success() {
    let (mut package, target) = data_match_package("nc14_dependent_motive_pkg");
    let (bool_ty, _, _) = bool_data_symbols("nc14_dependent_motive_pkg");
    package
        .artifact
        .semantic
        .data_metadata
        .get_mut(&bool_ty)
        .unwrap()
        .index_count = 1;
    let header = package.header.clone();
    let artifact = package.artifact.clone();
    let package = emit_checked_core_package(header, artifact).expect("package re-emits");

    assert_eq!(
        erasure_lane(&package, &target),
        "unreadable_match_motive_sort"
    );
}

#[test]
fn unsupported_proof_only_match_rejects_before_runtime_program_success() {
    let (mut package, target) = data_match_package("nc14_proof_match_pkg");
    let (bool_ty, false_ctor, true_ctor) = bool_data_symbols("nc14_proof_match_pkg");
    let table = table_many(&[
        (GlobalId(1), target.clone()),
        (GlobalId(10), bool_ty),
        (GlobalId(11), false_ctor),
        (GlobalId(12), true_ctor),
    ]);
    replace_body(
        &mut package,
        &target,
        Term::Elim {
            fam: GlobalId(10),
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(proof_only_motive(Term::IndFormer {
                id: GlobalId(10),
                level_args: Vec::new(),
            })),
            methods: vec![
                Term::Constructor {
                    id: GlobalId(11),
                    level_args: Vec::new(),
                },
                Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                },
            ],
            indices: Vec::new(),
            scrut: Box::new(Term::Constructor {
                id: GlobalId(12),
                level_args: Vec::new(),
            }),
        },
        &table,
    );

    assert_eq!(
        erasure_lane(&package, &target),
        "unsupported_proof_only_match"
    );
}

#[test]
fn impossible_branch_misuse_rejects_before_runtime_program_success() {
    let (mut package, target) = data_match_package("nc14_impossible_branch_pkg");
    let (bool_ty, false_ctor, true_ctor) = bool_data_symbols("nc14_impossible_branch_pkg");
    let table = table_many(&[
        (GlobalId(1), target.clone()),
        (GlobalId(10), bool_ty),
        (GlobalId(11), false_ctor),
        (GlobalId(12), true_ctor),
    ]);
    replace_body(
        &mut package,
        &target,
        Term::Elim {
            fam: GlobalId(10),
            level_args: Vec::new(),
            params: Vec::new(),
            motive: Box::new(constant_type_motive(
                Term::IndFormer {
                    id: GlobalId(10),
                    level_args: Vec::new(),
                },
                Term::Type(Level::zero()),
            )),
            methods: vec![
                Term::Absurd(Box::new(Term::Type(Level::zero())), Box::new(Term::Var(0))),
                Term::Constructor {
                    id: GlobalId(12),
                    level_args: Vec::new(),
                },
            ],
            indices: Vec::new(),
            scrut: Box::new(Term::Constructor {
                id: GlobalId(12),
                level_args: Vec::new(),
            }),
        },
        &table,
    );

    assert_eq!(
        erasure_lane(&package, &target),
        "unjustified_impossible_branch"
    );
}
