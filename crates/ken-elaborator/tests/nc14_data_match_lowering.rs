#[path = "support/catalog_roots.rs"]
mod catalog_roots;

use std::collections::{BTreeMap, BTreeSet};

use ken_elaborator::checked_core::{
    canonical_decl_bytes, emit_checked_core_package, CheckedCoreArtifactInputs, CheckedCorePackage,
    CheckedCorePackageHeader, CheckedCoreSemanticInputs, ConstructorMetadata, DataMetadata,
    LowerabilityStatus, StableSymbol, StableSymbolTable, SymbolNamespace,
};
use ken_elaborator::compiler_driver::{
    compile_ken_package_sources, compile_native_program_sources, prepare_native_target_sources,
    CompilerManifest, CompilerSource, CompilerTargetKind, TargetSelector,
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
    let mut store = EvalStore::for_prelude(&env.prelude_env);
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
    let mut env = ElabEnv::new().expect("prelude env");
    env.elaborate_file(source).expect("source elaborates");
    let target = env.globals[target_name];
    let body = match env.env.lookup(target) {
        Some(Decl::Transparent { body, .. }) => body.clone(),
        other => panic!("expected transparent target, got {:?}", other.map(|_| ())),
    };
    let mut store = EvalStore::for_prelude(&env.prelude_env);
    let value = eval(&[], &body, &env.env, &mut store);
    let ids = ken_interp::eval::CheckedNatIds::from_prelude(&env.prelude_env);
    usize::try_from(ids.count(&value).expect("ground Nat")).expect("Nat fits usize")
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

fn assert_nested_checked_pipeline_nat(
    package_name: &str,
    target_name: &str,
    source: &str,
    expected: usize,
    expected_declarations: &[&str],
) -> RuntimeProgram {
    let program = nested_checked_runtime_program_for_source(package_name, target_name, source);
    assert_declaration_set(&program, package_name, expected_declarations);
    assert_eq!(interpreter_nat_for_source(source, target_name), expected);
    program
}

fn assert_declaration_set(program: &RuntimeProgram, package_name: &str, expected: &[&str]) {
    // Durable invariant: checked erasure retains the selected declaration
    // closure, independently of whether it can be emitted as native code.
    let declarations = program
        .declarations
        .iter()
        .map(|declaration| declaration.symbol.clone())
        .collect::<BTreeSet<_>>();
    let expected_declarations = expected
        .iter()
        .map(|name| decl_symbol(package_name, name).to_string())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        declarations, expected_declarations,
        "the checked-erasure declaration set changed"
    );
}

// Production `ken native-build` process parity, not a seating witness: the independently interpreted
// Nat and the packaged process's exit code agree. A closed result can reduce
// during preparation; neither the exit code nor the declaration set implies
// that native lowering entered a lifted-host slot.
fn assert_nested_packaged_nat_parity(
    package: &str,
    target: &str,
    source: &str,
    expected: usize,
    declarations: &[&str],
) {
    assert_nested_checked_pipeline_nat(package, target, source, expected, declarations);
    // Distinguish 0 through 4 from any other Nat, and avoid exit statuses
    // reserved for successful completion or native traps.
    let process_source = format!(
        r#"program capabilities FS FullAccess
import Capability.Process.Exit (host_pure)
fn code (n : Nat) : UInt8 =
  match n {{
    Zero |-> (10 : UInt8);
    Suc a |-> match a {{
      Zero |-> (11 : UInt8);
      Suc b |-> match b {{
        Zero |-> (12 : UInt8);
        Suc c |-> match c {{
          Zero |-> (13 : UInt8);
          Suc d |-> match d {{ Zero |-> (14 : UInt8); Suc _e |-> (15 : UInt8) }}
        }}
      }}
    }}
  }}
{source}
proc main (_input : ProcessInput) (_caps : ProgramCaps FullAccess)
  : HostIO FullAccess ExitCode visits [FS] =
  host_pure FullAccess ExitCode (ExitCode.Failure (code {target}))
"#
    );
    let output_dir = tempfile::tempdir().expect("private native package output directory");
    let catalog = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/packages");
    let build = compile_native_program_sources(
        "native-program",
        vec![CompilerSource::new("src/main.ken", process_source).with_roots(vec![catalog])],
        output_dir.path(),
        ken_runtime::boundary_resource_profile::starter_smoke_profile(),
    )
    .unwrap_or_else(|error| panic!("{target}: production package-object build failed: {error}"));
    let output = std::process::Command::new(build.artifact.executable_path)
        .output()
        .expect("run the linked native artifact");
    assert_eq!(
        output.status.code(),
        Some(10 + expected as i32),
        "{target}: {output:?}"
    );
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{target}: {output:?}"
    );
}

#[test]
fn liftrose_checked_slots_are_seated_in_their_host() {
    // The slot/call inventory is a checked transport invariant. MEASURED: the
    // object of that program is emitted, and the packaged one ends with the
    // interpreter's number. THE GAP: the tree is known while compiling; trees
    // from input are in `ken-cli`'s `rt_native_fold_over_a_runtime_tree`.
    use ken_runtime::CheckedComputationalIHSlotTarget::{LiftedHost, SameFrame};

    let package = "nested_inductive_native_stop_pkg";
    let target = "liftSizeResult";
    let mut program = assert_nested_checked_pipeline_nat(
        package,
        target,
        NESTED_LIFT_NAT_THREE_SOURCE,
        3,
        &["liftAdd", "liftSize", target],
    );
    let plan_symbol = StableSymbol::new(
        SymbolNamespace::Metadata,
        vec![
            package.to_string(),
            "OrientedSubcontinuationPlanV1".to_string(),
        ],
    );
    let plan = ken_runtime::OrientedSubcontinuationPlanV1::decode(
        &program.erased_core.metadata.checked_core.metadata[&plan_symbol.to_string()],
    )
    .expect("checked target carries a valid oriented plan");
    let owner = decl_symbol(package, "liftSize").to_string();
    let bag = decl_symbol(package, "Bag");
    let one = StableSymbol::constructor(&bag, "One").to_string();
    let join = StableSymbol::constructor(&bag, "Join").to_string();
    let slots: Vec<_> = plan
        .computational_ih_slots
        .iter()
        .map(|slot| {
            assert_eq!(slot.declaration, owner);
            assert_eq!(slot.runtime_marker_locations.len(), 1);
            (
                slot.slot_template_id,
                slot.constructor.as_str(),
                slot.recursive_position,
                &slot.target,
            )
        })
        .collect();
    assert_eq!(
        slots,
        [
            (
                0,
                one.as_str(),
                0,
                &LiftedHost {
                    owner: owner.clone(),
                    host_match_ordinal: 0,
                    child: 0,
                }
            ),
            (1, join.as_str(), 0, &SameFrame),
            (2, join.as_str(), 1, &SameFrame),
        ]
    );
    let calls: Vec<_> = plan
        .computational_ih_calls
        .iter()
        .map(|call| {
            assert_eq!(call.declaration, owner);
            assert_eq!(call.runtime_marker_locations.len(), 1);
            (call.call_template_id, call.slot_template_id, call.arity)
        })
        .collect();
    assert_eq!(calls, [(0, 0, 0), (1, 1, 0), (2, 2, 0)]);
    let example = nested_nat_example(&program, package, target);
    emit_example_object(&mut program, example, "ken_nested_lifted_slot_object")
        .unwrap_or_else(|error| panic!("{target}: {error:?}"));
}

const IN_FLIGHT_RECURSOR_REFUSAL: &str =
    "a computational recursor closure names an in-flight activation, not a transferable value";

#[test]
fn checked_ih_plain_erasure_reaches_in_flight_recursor_refusal() {
    // D4 transition sentinel. This unplanned twin reaches transfer admission,
    // not the ABI observation of a program with its checked frames.
    let package = "nested_inductive_native_unplanned_control_pkg";
    let target = "liftSizeResult";
    let program =
        nested_unplanned_runtime_program_for_source(package, target, NESTED_LIFT_NAT_THREE_SOURCE);
    assert_declaration_set(&program, package, &["liftAdd", "liftSize", target]);
    assert_nested_object_refusal(
        program,
        package,
        target,
        "ComputationalMatch",
        IN_FLIGHT_RECURSOR_REFUSAL,
    );
}

fn nested_unplanned_runtime_program_for_source(
    package: &str,
    target: &str,
    source: &str,
) -> RuntimeProgram {
    let out = compile_ken_package_sources(
        &CompilerManifest::new(package, Vec::new()),
        vec![CompilerSource::new("src/main.ken", source)],
        TargetSelector::StableSymbol {
            package_identity: StableSymbol::new(SymbolNamespace::Module, vec![package.to_string()]),
            symbol: decl_symbol(package, target),
            kind: CompilerTargetKind::Executable,
        },
    )
    .expect("recursive source emits checked core");
    let closure = out.closures.first().expect("selected target closure");
    erase_checked_core_package_for_target(&out.package, closure.reachable_declarations.iter())
        .expect("selected twin erases without a native plan")
}

fn nested_nat_example(
    program: &RuntimeProgram,
    package: &str,
    target: &str,
) -> ken_runtime::RuntimeExample {
    ken_runtime::RuntimeExample {
        name: target.to_string(),
        checked_core_shape: "nested-inductive Nat result".to_string(),
        ir: lowered_body(program, &decl_symbol(package, target)),
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: format!("ctor:{package}::Nat::Suc"),
            args: vec![RuntimeGroundValue::Constructor {
                constructor: format!("ctor:{package}::Nat::Zero"),
                args: Vec::new(),
            }],
        }),
    }
}

fn assert_nested_object_refusal(
    mut program: RuntimeProgram,
    package: &str,
    target: &str,
    construct: &str,
    reason: &str,
) {
    let example = nested_nat_example(&program, package, target);
    let result = emit_example_object(&mut program, example, "ken_nested_ih_object_control");
    assert_object_refusal(result, target, construct, reason);
}

fn assert_object_refusal(
    result: Result<ken_runtime::CraneliftObjectArtifact, ken_runtime::CraneliftBackendError>,
    target: &str,
    construct: &str,
    reason: &str,
) {
    match result {
        Err(ken_runtime::CraneliftBackendError::Unsupported(refusal)) => {
            assert_eq!(
                (refusal.construct, refusal.reason.as_str()),
                (construct, reason)
            );
        }
        Err(other) => panic!("{target}: unexpected object-emission error: {other:?}"),
        Ok(_) => panic!("{target}: emitted an object past {construct}: {reason}"),
    }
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
    assert_nested_packaged_nat_parity(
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
    let scope = ken_runtime::dasm_c2_scalar_merge_observation_scope();
    let _later_native_result = emit_example_object(program, example, entry_symbol);
    scope.finish()
}

fn emit_example_object(
    program: &mut RuntimeProgram,
    example: ken_runtime::RuntimeExample,
    entry_symbol: &str,
) -> Result<ken_runtime::CraneliftObjectArtifact, ken_runtime::CraneliftBackendError> {
    let runtime = runtime_ir_report_for_example(program, &example, "package-backed object control");
    program.examples = vec![example];
    ken_runtime::emit_runtime_ir_object_with_cranelift(
        program,
        &runtime,
        &ken_runtime::NativeSeedEnvironment::empty(
            ken_runtime::boundary_resource_profile::starter_smoke_profile(),
        ),
        entry_symbol,
    )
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

const NESTED_D5_SOURCE: &str = "data Bag (a : Type) : Type where { \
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

#[test]
fn d5_checked_structural_nat_fixture_is_emitted() {
    // Durable invariant. MEASURED: the checked D5 input emits an object. THE GAP:
    // the object is not run here; `ken-cli`'s `rt_native_fold_over_a_runtime_tree`
    // runs the same functions on trees from input.
    let package = "nested_inductive_pkg";
    let target_name = "liftSize";
    let mut program =
        nested_checked_runtime_program_for_source(package, target_name, NESTED_D5_SOURCE);
    assert_declaration_set(&program, package, &["liftAdd", target_name]);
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
    let example = ken_runtime::RuntimeExample {
        name: "dasm-c2-structural-nat".to_string(),
        checked_core_shape: "nested-inductive-nat-three".to_string(),
        ir,
        observation: RuntimeObservation::Returned(RuntimeGroundValue::Constructor {
            constructor: format!("ctor:{package}::Nat::Suc"),
            args: vec![],
        }),
    };
    emit_example_object(&mut program, example, "ken_dasm_c2_structural_nat")
        .unwrap_or_else(|error| panic!("{target_name}: {error:?}"));
}

#[test]
fn checked_nat_carried_arm_admits_structural_nat() {
    // Promise class: durable invariant. Together with the Peanoish twin,
    // this pins checked Nat identity, not constructor shape, as authority.
    let package = "dasm_c2_nat_pkg";
    let source = "data Switch = Hit | Miss\n\
        fn target (switch : Switch) : Nat = match switch { \
          Hit |-> Suc Zero ; Miss |-> Zero \
        }";
    let mut program = nested_checked_runtime_program_for_source(package, "target", source);
    program
        .declarations
        .retain(|declaration| declaration.symbol == decl_symbol(package, "target").to_string());
    let switch = decl_symbol(package, "Switch");
    let nat = decl_symbol(package, "Nat");
    let nat_zero = StableSymbol::constructor(&nat, "Zero").to_string();
    let nat_suc = StableSymbol::constructor(&nat, "Suc").to_string();
    let example = ken_runtime::RuntimeExample {
        name: "dasm-c2-checked-nat".to_string(),
        checked_core_shape: "checked Nat in a carried Match arm".to_string(),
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
            constructor: nat_suc.clone(),
            args: Vec::new(),
        }),
    };
    let observations =
        scalar_merge_observations_for_program(&mut program, example, "ken_dasm_c2_checked_nat");
    let arrivals = observations
        .iter()
        .filter(|observation| {
            observation.construct == "a carried `Match` arm"
                && observation.operand_kind == "StructuralNat"
        })
        .collect::<Vec<_>>();
    // Both arms, Hit -> Suc Zero and Miss -> Zero, reach this merge once.
    assert_eq!(arrivals.len(), 2, "checked Nat carried arms: {observations:#?}");
    assert!(
        arrivals.iter().all(|arrival| arrival.admitted && arrival.constructor.is_none()),
        "every checked-Nat carried arm must be admitted as StructuralNat without a retained \
         constructor identity: {observations:#?}"
    );
    assert!(
        observations.iter().all(|observation| {
            observation.constructor.as_deref() != Some(nat_zero.as_str())
                && observation.constructor.as_deref() != Some(nat_suc.as_str())
        }),
        "checked Nat must not reach the scalar merge as an unfolded constructor: {observations:#?}"
    );
}

/// What the scalar merge saw of a choice between two values of a user type with the
/// shape of `Nat`, whose arms are `hit` and `miss`.
fn merges_of_peanoish(
    package: &str,
    hit: &str,
    miss: &str,
) -> Vec<ken_runtime::DasmC2ScalarMergeObservation> {
    let source = format!(
        "data Peanoish = PZero | PSuc Peanoish\n\
        data Held = MkHeld Peanoish\n\
        data Switch = Hit | Miss\n\
        fn target (switch : Switch) : Peanoish = match switch {{ \
          Hit |-> {hit} ; Miss |-> {miss} \
        }}"
    );
    let mut program = nested_checked_runtime_program_for_source(package, "target", &source);
    program
        .declarations
        .retain(|declaration| declaration.symbol == decl_symbol(package, "target").to_string());
    let switch = decl_symbol(package, "Switch");
    let peanoish = decl_symbol(package, "Peanoish");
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
            constructor: StableSymbol::constructor(&peanoish, "PSuc").to_string(),
            args: Vec::new(),
        }),
    };
    scalar_merge_observations_for_program(&mut program, example, "ken_dasm_c2_user_data")
}

/// Exact checked `Nat` identity, not a nullary-plus-unary recursive shape, is what
/// licenses `StructuralNat`. The row has two promises about a choice between
/// `PSuc PZero` and `PZero`, of a user type with `Nat`'s shape.
///
/// **Promise class: transition sentinel,** for the first choice, whose values are taken
/// out of a field. MEASURED: `PSuc` arrives at the scalar merge once, as a constructor,
/// and is refused. CLAIMED: the refusal is reached, so the second promise is not kept
/// by a merge that sees nothing. It retires when the planner foresees that a value taken
/// out of a field needs a word: then nothing arrives, no program is worse for it, and
/// this choice has to be replaced by one that the planner does not foresee. Only this
/// row reads the observation of `PSuc`; the checked `Nat` above has its own.
///
/// **Promise class: durable invariant,** for both choices. MEASURED: nothing that
/// arrives from them has the number form or is admitted. CLAIMED: a user type with
/// `Nat`'s shape never gets that form, whatever the planner foresees. THE GAP: the
/// written-out choice is foreseen already, so nothing of it arrives, and no program is
/// run here.
#[test]
fn peano_shaped_user_data_remains_an_exact_constructor() {
    let package = "dasm_c2_user_data_pkg";
    let from_a_field =
        |value: &str| format!("(match MkHeld ({value}) {{ MkHeld kept |-> kept }})");
    let observations =
        merges_of_peanoish(package, &from_a_field("PSuc PZero"), &from_a_field("PZero"));
    let psuc =
        StableSymbol::constructor(&decl_symbol(package, "Peanoish"), "PSuc").to_string();
    let psuc_arrivals = observations
        .iter()
        .filter(|observation| observation.constructor.as_deref() == Some(psuc.as_str()))
        .collect::<Vec<_>>();
    // The sentinel.
    assert_eq!(
        psuc_arrivals.len(),
        1,
        "the unary user constructor must reach the real merge seat once: {observations:#?}"
    );
    assert_eq!(psuc_arrivals[0].operand_kind, "Constructor");
    assert!(
        !psuc_arrivals[0].admitted,
        "Peano shape alone must not enter the StructuralNat admission"
    );

    // The invariant.
    let written_out = merges_of_peanoish(package, "PSuc PZero", "PZero");
    for observation in observations.iter().chain(&written_out) {
        assert!(
            observation.operand_kind != "StructuralNat" && !observation.admitted,
            "a user type got a number form: {observation:#?}"
        );
    }
}

#[test]
fn nested_recursive_bag_join_residual_folds_all_leaves_at_nat_three() {
    // Promise class: durable invariant. Three residual Join layers separate
    // the outer node from both leaves, so a finite unroll or depth snapshot
    // cannot obtain the expected result without consuming the generated fold.
    assert_nested_packaged_nat_parity(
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
    // drops both residual results at the natural fold site. The interpreter
    // then observes 1 rather than the named witnesses' required 3.
    let source = NESTED_LIFT_NAT_THREE_SOURCE.replacen(
        "Join xs ys |-> liftAdd (recursive result for xs) \
                              (recursive result for ys)",
        "Join xs ys |-> Zero",
        1,
    );
    assert_ne!(source, NESTED_LIFT_NAT_THREE_SOURCE);
    assert_nested_packaged_nat_parity(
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
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
                    lowerability: LowerabilityStatus::Supported,
                },
                ConstructorMetadata {
                    symbol: true_ctor,
                    argument_count: 0,
                    target_index_count: 0,
                    recursive_positions: Vec::new(),
                    lifted_ih_positions: Vec::new(),
                    binder_ih_positions: Vec::new(),
                    support_evidence: Vec::new(),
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

/// `λ(p : sort). λ(z : p). match True { False ↦ z; True ↦ z }`, where the match states no
/// sort for its answer, as after the normalization of a native build.
fn answers_a_variable(package_name: &str, sort: Term) -> (CheckedCorePackage, StableSymbol) {
    let (mut package, target) = data_match_package(package_name);
    let (bool_ty, false_ctor, true_ctor) = bool_data_symbols(package_name);
    let table = table_many(&[
        (GlobalId(1), target.clone()),
        (GlobalId(10), bool_ty),
        (GlobalId(11), false_ctor),
        (GlobalId(12), true_ctor),
    ]);
    let matching = Term::Elim {
        fam: GlobalId(10),
        level_args: Vec::new(),
        params: Vec::new(),
        // Under its own binder, `p` is the third variable from the inside.
        motive: Box::new(Term::lam(
            Term::indformer(GlobalId(10), Vec::new()),
            Term::var(2),
        )),
        methods: vec![Term::var(0), Term::var(0)],
        indices: Vec::new(),
        scrut: Box::new(Term::constructor(GlobalId(12), Vec::new())),
    };
    let body = Term::lam(sort, Term::lam(Term::var(0), matching));
    replace_body(&mut package, &target, body, &table);
    (package, target)
}

/// Durable invariant (`14-inductive.md` §3: a match may answer a proof or data). MEASURED:
/// the lane of a match whose answer has a variable for its type. CLAIMED: a match on a proof
/// is not taken for a match on data. THE GAP: the package is written by hand, since no
/// `fn` of the source language answers a proof.
#[test]
fn a_match_that_answers_a_variable_is_data_only_where_the_variable_is_a_type() {
    let (package, target) = answers_a_variable("nc14_variable_type_pkg", Term::Type(Level::zero()));
    erase_checked_core_package_for_target(&package, [&target])
        .expect("a value of a type parameter is data");

    let (package, target) =
        answers_a_variable("nc14_variable_prop_pkg", Term::Omega(Level::zero()));
    assert_eq!(
        erasure_lane(&package, &target),
        "unreadable_match_motive_sort"
    );
}

/// Durable invariant, as above, for a variable that stands for no type: its binder has the
/// type `Bool`. No checked program has this match.
#[test]
fn a_match_that_answers_a_variable_of_no_sort_is_refused() {
    let no_sort = Term::indformer(GlobalId(10), Vec::new());
    let (package, target) = answers_a_variable("nc14_variable_no_sort_pkg", no_sort);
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
