//! Bounded-Nat, host-reply, IO, borrowed-ingress and native-int lowering
//! tests (RT-SPLIT §10.2 assigns these subjects to `effects`).

use crate::cranelift_backend::surface::LoweringCause;
use super::*;

// RT-SPLIT slice 7, rule 8: dependency declarations carried in for the moved
// px8n fixture closure. These are used ONLY by that closure, so they travel
// with it (AC-9's "what travels with a moving item"). Ruled test module, so a
// `use` is permitted here (AC-8 class 2).
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::default_libcall_names;

use crate::cranelift_backend::artifact::native_isa_for_lowering_tests as native_isa;

use super::constructors::{
    ac_c7_bind_arena, c2_compile_edge_with_arg, c2_run_edge_with_arg,
};

/// Exercise the checked-reply mint without involving any resource operation.
/// The fixture deliberately enters through `mint_validated_progress_nat`, so
/// tests cannot manufacture the compact carrier through a second constructor.
#[cfg(test)]
fn run_checked_bounded_nat_fixture(
    count: u64,
    request_start: u64,
    request_length: u64,
    effective_request: u64,
    // `Some` mirrors the `ReadSome` call site (a reply-carried span start
    // distinct from the request); `None` mirrors `Wrote` (no reply span —
    // `mint_validated_progress_nat` falls back to `request_start`).
    reply_start: Option<u64>,
    observation: BoundedNatFixtureObservation,
    mutation: BoundedNatLoweringMutation,
) -> Result<i64, CraneliftBackendError> {
    let mut module = new_jit_module()?;
    let mut signature = module.make_signature();
    signature
        .params
        .push(AbiParam::new(module.target_config().pointer_type()));
    signature.returns.push(AbiParam::new(types::I64));
    let func_id = module
        .declare_function("px8n_checked_bounded_nat", Linkage::Local, &signature)
        .map_err(|error| backend_module(LoweringCause::Backend, error.to_string()))?;
    let mut context = module.make_context();
    context.func =
        Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), signature);
    let seed_env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
    let mut compiler = Lowering {
        constant_texts: None,
        scalar_operand_refused: false,
        arms_with_suffix: Default::default(),
        forced_carrier_joins: Default::default(),
        refused_scalar_join: None,
        grafted_spine_builder: None,
        grafted_spine_graph: None,
        seed_env: &seed_env,
        declarations: BTreeMap::new(),
        static_transition_plan: inert_test_plan(),
        pending_vis_record_protocol: None,
        response_owner_settlements: BTreeMap::new(),
        response_bracket_exits: BTreeMap::new(),
        deferred_bracket_owner_closes: Vec::new(),
        worker_demand: Default::default(),
        bracket_view: BracketSettlementControlView::default(),
        bracket_clause_body: None,
        bracket_ledger: BracketSettlementLedger::default(),
        bracket_effect_claim: None,
        result_table: BTreeMap::new(),
        next_token: 0,
        next_recursor_frame_provenance: 0,
        next_recursor_producer_origin: 0,
        next_continuation_activation: 0,
        next_continuation_cursor: 0,
        next_invocation_return_boundary: 0,
        next_source_join: 0,
        next_source_predecessor: 0,
        live_source_continuations: 0,
        carried_suffix_origins: Vec::new(),
        source_control_root: None,
        active_oriented_semantic_regions: 0,
        active_carried_computational_eliminations: Vec::new(),
        lifted_hosts: Vec::new(),
        native_join_plan: None,
        consumed_join_sites: BTreeSet::new(),
        root_terminal_authority: None,
        active_join_site: None,
        oriented_subcontinuation_plan: None,
        consumed_subcontinuation_frames: BTreeSet::new(),
        checked_frame_events: None,
        checked_call_token_events: None,
        active_subcontinuation_frame: None,
        recursive_call_markers: Default::default(),
        pending_recursive_calls: Vec::new(),
        pending_computational_ih_call: None,
        active_recursive_invocations: Vec::new(),
        checked_callee_segment_selections: BTreeMap::new(),
        next_recursive_invocation_instance: 1,
        dynamic_splice_edges: BTreeMap::new(),
        next_dynamic_splice_edge: 1,
        assumptions: BTreeSet::new(),
        unsupported: Vec::new(),
        continuation_claims: None,
        lowered_construct_origins: BTreeSet::new(),
        fusion_compositions: None,
        static_worker_fields: Default::default(),
        fusion_claims: None,
        fused_consumer_authority: None,
        continuation_candidates: None,
        checked_call_ledger: None,
        defining_unit: None,
        body_instance: None,
        defining_emission_owner: None,
        emitting_function_owner: None,
        defining_function_id: None,
        transfer_helpers: Default::default(),
        tail_calls: Default::default(),
        aggregate_allocations: None,
        host_effect_seats: None,
        process_object: false,
        library_object: false,
        process_symbols: crate::NativeProcessSymbols::legacy_prelude(),
        binder_ih_fields: crate::CheckedBinderIhFields::default(),
        sealed_binder_field_trap: None,
        deferred_carried_self_resumption: None,
        // ⛔ `None` — a bare `Lowering` fixture emits into no module, so it has
        // no callable carrier refs. The `Carried` routes fail closed on this
        // rather than silently taking the `Specialized` path.
        native_int_mutation: NativeIntLoweringMutation::Exact,
        bounded_nat_mutation: mutation,
        function_local: FunctionLocalRefs {
            grafted_spine_scope: None,
            grafted_spine_calls: Vec::new(),
            grafted_spine_terminals: Vec::new(),
            grafted_spine_abort_returns: Vec::new(),
            grafted_spine_call_source: None,
            grafted_spine_call_kind: GraftedSpineEntryKind::Dispatch,
            defining_abi_operands: Vec::new(),
            continuation_entry_inputs: Vec::new(),
            defining_abi_slot_kinds: Vec::new(),
            context_calls: BTreeMap::new(),
            static_response_owner: None,
            pending_vis_frame: None,
            pending_vis_slot_stores: Vec::new(),
            pending_vis_copy_sites: Vec::new(),
            pending_vis_producer_sites: Vec::new(),
            driven_deferred_response_effect: None,
            worker_templates: BTreeMap::new(),
            generated_context_captures: None,
            checked_ih_generated_entry_access: None,
            generated_constructor_authorities: BTreeMap::new(),
            k_unit_answer_wraps: BTreeMap::new(),
            pending_call_result_obligations: Vec::new(),
            statically_unselected_roots: BTreeMap::new(),
            static_closeout_pending: false,
            lowered_construct_origins: BTreeSet::new(),
            statically_unselected_calls: BTreeSet::new(),
            unselected_calls_settled: false,
            seed_material: crate::cranelift_backend::lowering::seed_material::SeedMaterialRefs::none_for_tests(),
            constant_texts: None,
            host_dispatch: None,
            selected_call_issue: None,
            control_stack: None,
            carried_resume_wiring: Default::default(),
            scratch: Default::default(),
            record_region_capacity: None,
            selected_call_consume: None,
            text_nfc: None,
            host_dispatch_context: None,
            services_pointer: None,
            ownerless_boundary_arena: false,
            native_int_arena: None,
            boundary_arena: None,
            library_calls: Default::default(),
            native_int_binop: None,
            native_int_compare: None,
            native_int_intern: None,
            native_int_narrow: None,
            native_int_export: None,
            native_int_export_parts: None,
            native_int_resolve: None,
            native_int_tags: BTreeMap::new(),
            unit_calls: BTreeMap::new(),
            worker_calls: BTreeMap::new(),
            raw_worker_calls: BTreeMap::new(),
            capturing_worker_calls: BTreeMap::new(),
            continuation_calls: BTreeMap::new(),
            continuation_emissions: BTreeMap::new(),
            checked_ih_transport_emissions: Vec::new(),
            pending_composed_discharges: Vec::new(),
            verifies_recorded_discharges: false,
            pending_k_transfer_discharges: Vec::new(),
            carried_invocation_emissions: Vec::new(),
            k_transfer_discharges: BTreeMap::new(),
            composed_discharges: BTreeMap::new(),
            declaration_calls: BTreeMap::new(),
            trap_exit: None,
            terminal_result_origins: BTreeSet::new(),
            closed_joins: None,
            consumed_join_origins: BTreeSet::new(),
            dispositioned_join_origins: BTreeSet::new(),
            dead_arms: BTreeSet::new(),
            join_disposition_finalized: false,
            final_reachable_join_origins: BTreeSet::new(),
            materialized_join_blocks: BTreeMap::new(),
            emission_reachable_match_cases: BTreeMap::new(),
            boundary_carrier: None,
        },
    };
    let mut function_context = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut context.func, &mut function_context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let count = builder.ins().iconst(types::I64, count as i64);
        let request_start = builder.ins().iconst(types::I64, request_start as i64);
        let request_length = builder.ins().iconst(types::I64, request_length as i64);
        let effective_request = builder.ins().iconst(types::I64, effective_request as i64);
        let reply_start = reply_start.map(|start| builder.ins().iconst(types::I64, start as i64));
        let one = builder.ins().iconst(types::I64, 1);
        let success =
            builder
                .ins()
                .icmp_imm(cranelift_codegen::ir::condcodes::IntCC::Equal, one, 1);
        let (count, _predecessor, remaining) = Lowering::mint_validated_progress_nat(
            &mut builder,
            success,
            count,
            request_start,
            request_length,
            effective_request,
            reply_start,
        );
        let nat = match observation {
            BoundedNatFixtureObservation::OrdinaryCount
            | BoundedNatFixtureObservation::ComputationalCount => count,
            BoundedNatFixtureObservation::OrdinaryRemaining
            | BoundedNatFixtureObservation::RawRemainingScalar => remaining,
        };
        let default = RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "PX8-N exact structural Nat default".to_string(),
        };
        // BUDGET-EFF: `RawRemainingScalar` returns `nat`'s raw scalar
        // directly, bypassing the eliminator match below — the structural
        // zero/one/many buckets it produces can't distinguish a correct
        // capped-short `remaining` from one wrongly derived from the raw
        // (pre-clamp) length, since both are >= 2 and collapse to the same
        // bucket ("22"). Still enters solely through
        // `mint_validated_progress_nat`; no second constructor, just a
        // different tail on the one minted value.
        let value = if let BoundedNatFixtureObservation::RawRemainingScalar = observation {
            nat.value
        } else {
            let lowered = match observation {
                BoundedNatFixtureObservation::RawRemainingScalar => {
                    unreachable!("handled above, before eliminator lowering")
                }
                BoundedNatFixtureObservation::OrdinaryCount
                | BoundedNatFixtureObservation::OrdinaryRemaining => {
                    let cases = vec![
                        crate::RuntimeMatchCase {
                            constructor: compiler.process_symbols.nat_zero.clone(),
                            binders: 0,
                            body: RuntimeExpr::Value(RuntimeValue::Int((10).into())),
                        },
                        crate::RuntimeMatchCase {
                            constructor: compiler.process_symbols.nat_suc.clone(),
                            binders: 1,
                            body: RuntimeExpr::Match {
                                scrutinee: Box::new(RuntimeExpr::Var(0)),
                                cases: vec![
                                    crate::RuntimeMatchCase {
                                        constructor: compiler.process_symbols.nat_zero.clone(),
                                        binders: 0,
                                        body: RuntimeExpr::Value(RuntimeValue::Int((21).into())),
                                    },
                                    crate::RuntimeMatchCase {
                                        constructor: compiler.process_symbols.nat_suc.clone(),
                                        binders: 1,
                                        body: RuntimeExpr::Value(RuntimeValue::Int((22).into())),
                                    },
                                ],
                                default: default.clone(),
                                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                            },
                        },
                    ];
                    // Real origins: plan the match these cases belong to.
                    //
                    // ⚠ Leaked deliberately, and only in this fixture family: since
                    // B2A-S the plan **borrows** the term it planned, and these
                    // cases are built out of `compiler.process_symbols`, so the term
                    // cannot be declared before the `Lowering` that holds the plan.
                    // `'static` is the honest way out in a test; the alternative is
                    // reshaping the fixture whose shape is the thing under test.
                    let source_match: &'static RuntimeExpr =
                        Box::leak(Box::new(RuntimeExpr::Match {
                            scrutinee: Box::new(RuntimeExpr::Var(0)),
                            cases: cases.clone(),
                            default: default.clone(),
                            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                        }));
                    let (plan, match_origin) = planned_root_occurrence(source_match);
                    compiler.static_transition_plan = plan;
                    compiler.enter_source_occurrence_plan(match_origin)?;
                    compiler.lower_bounded_nat_match(
                        &mut builder,
                        nat,
                        false,
                        &cases,
                        &default,
                        compiler.test_parent(match_origin),
                        &[],
                    )?
                }
                BoundedNatFixtureObservation::ComputationalCount => {
                    let cases = vec![
                        crate::RuntimeComputationalMatchCase {
                            constructor: compiler.process_symbols.nat_zero.clone(),
                            argument_binders: 0,
                            recursive_positions: Vec::new(),
                            lifted_host_positions: Vec::new(),
                            body: RuntimeExpr::Value(RuntimeValue::Bool(false)),
                        },
                        crate::RuntimeComputationalMatchCase {
                            constructor: compiler.process_symbols.nat_suc.clone(),
                            argument_binders: 1,
                            recursive_positions: vec![0],
                            lifted_host_positions: Vec::new(),
                            body: RuntimeExpr::Match {
                                scrutinee: Box::new(RuntimeExpr::Var(1)),
                                cases: vec![
                                    crate::RuntimeMatchCase {
                                        constructor: compiler.process_symbols.nat_zero.clone(),
                                        binders: 0,
                                        body: RuntimeExpr::Value(RuntimeValue::Bool(false)),
                                    },
                                    crate::RuntimeMatchCase {
                                        constructor: compiler.process_symbols.nat_suc.clone(),
                                        binders: 1,
                                        body: RuntimeExpr::Match {
                                            scrutinee: Box::new(RuntimeExpr::Var(1)),
                                            cases: vec![
                                                crate::RuntimeMatchCase {
                                                    constructor: compiler
                                                        .process_symbols
                                                        .bool_false
                                                        .clone(),
                                                    binders: 0,
                                                    body: RuntimeExpr::Value(RuntimeValue::Bool(
                                                        true,
                                                    )),
                                                },
                                                crate::RuntimeMatchCase {
                                                    constructor: compiler
                                                        .process_symbols
                                                        .bool_true
                                                        .clone(),
                                                    binders: 0,
                                                    body: RuntimeExpr::Value(RuntimeValue::Bool(
                                                        false,
                                                    )),
                                                },
                                            ],
                                            default: default.clone(),
                                            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                                        },
                                    },
                                ],
                                default: default.clone(),
                                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                            },
                        },
                    ];
                    // Leaked for the same reason as the ordinary-match fixture above.
                    let source_match: &'static RuntimeExpr =
                        Box::leak(Box::new(RuntimeExpr::ComputationalMatch {
                            scrutinee: Box::new(RuntimeExpr::Var(0)),
                            cases: cases.clone(),
                            default: default.clone(),
                        }));
                    let (plan, match_origin) = planned_root_occurrence(source_match);
                    compiler.static_transition_plan = plan;
                    compiler.enter_source_occurrence_plan(match_origin)?;
                    let frames = [EliminatorFrame::Computational(
                        ComputationalEliminatorFrame {
                            cases: &cases,
                            default: &default,
                            env: &[],
                            static_origin: match_origin,
                            body_owner: compiler.test_body_owner(match_origin),
                            retained_scrutinee_index: None,
                            deferred_constructor_case: None,
                            provenance: compiler.mint_recursor_frame_provenance(),
                            checked_frame_id: None,
                            checked_invocation_id: None,
                            checked_invocation_source: None,
                            checked_invocation_depth: 0,
                            answer_route: SourceComputationalAnswerRoute::DirectScrutinee,
                        },
                    )];
                    compiler.lower_bounded_nat_computational(&mut builder, nat, false, &frames)?
                }
            };
            match lowered.specialized_at("this fixture's result")? {
                Lowered::Int { value, .. } => value,
                other => compiler.emit_result(&mut builder, other)?.0,
            }
        };
        builder.ins().return_(&[value]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    verify_cranelift_function(&context.func, module.isa())?;
    module
        .define_function(func_id, &mut context)
        .map_err(|error| backend_module(LoweringCause::Backend, error.to_string()))?;
    let trap_catalog = compiler.static_transition_plan.trap_catalog();
    let carrier_identity_catalog = compiler
        .static_transition_plan
        .carrier_identity_catalog()?;
    let compiled = CompiledModule::from_parts(
        module,
        func_id,
        Some(ResultDecoder::ProcessStatus),
        compiler.result_table,
        None,
        trap_catalog,
        carrier_identity_catalog,
        true,
        compiler.assumptions,
        compiler.unsupported,
    );
    compiled
        .run_with_profile(None, crate::boundary_resource_profile::starter_smoke_profile())
        .map(|(_, value)| value.expect("PX8-N fixture returns one scalar"))
}

#[test]
fn px8n_bounded_nat_observes_exact_zero_successor_and_recursive_order() {
    assert_eq!(
        run_checked_bounded_nat_fixture(
            3,
            7,
            3,
            3,
            Some(7),
            BoundedNatFixtureObservation::OrdinaryRemaining,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        10,
        "a zero remainder selects the structural Zero arm",
    );
    assert_eq!(
        run_checked_bounded_nat_fixture(
            3,
            7,
            5,
            5,
            Some(7),
            BoundedNatFixtureObservation::OrdinaryCount,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        22,
        "Suc exposes predecessor 2 as a second structural successor",
    );
    assert_eq!(
        run_checked_bounded_nat_fixture(
            3,
            7,
            5,
            5,
            Some(7),
            BoundedNatFixtureObservation::ComputationalCount,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        0,
        "the recursive Suc case consumes the ordered predecessor and retained IH",
    );
}

#[test]
fn px8n_bounded_nat_rejects_zero_over_bound_misaligned_and_wrapping_progress() {
    for (count, start, length, reply_start) in [
        (0, 7, 5, 7),
        (6, 7, 5, 7),
        (3, 7, 5, 8),
        (3, u64::MAX - 1, 5, u64::MAX - 1),
    ] {
        assert_eq!(
            run_checked_bounded_nat_fixture(
                count,
                start,
                length,
                length,
                Some(reply_start),
                BoundedNatFixtureObservation::OrdinaryCount,
                BoundedNatLoweringMutation::Exact,
            )
            .unwrap(),
            -1,
            "invalid checked-host progress returns before carrier mint observation",
        );
    }
}

#[test]
fn px8n_decrement_and_raw_scalar_mutations_fail_the_structural_oracle() {
    let run = |mutation| {
        run_checked_bounded_nat_fixture(
            3,
            7,
            5,
            5,
            Some(7),
            BoundedNatFixtureObservation::ComputationalCount,
            mutation,
        )
        .unwrap()
    };

    let exact = run(BoundedNatLoweringMutation::Exact);
    assert_eq!(exact, 0);
    assert_eq!(
        run(BoundedNatLoweringMutation::BrokenDecrement),
        -2,
        "the live production loop's test-only fuel guard detects nontermination",
    );
    assert_eq!(
            run(BoundedNatLoweringMutation::RawScalarPredecessor),
            1,
            "the live producer exposes the exact wrong result when its Suc binder receives the raw scalar",
        );
}

// BUDGET-EFF native half (Architect ruling `dec_1m6xdwjp2ttyn`,
// `docs/program/issues/BUDGET-EFF.md`). `remaining` must derive from the
// post-clamp `effective_request`, never the raw pre-clamp request length —
// `mint_validated_progress_nat` is the exact native reification seat the
// WP's AC-3 rewrite requires a test at. `RawRemainingScalar` reads the
// minted value's magnitude directly (see its doc comment above), because the
// structural zero/one/many buckets the other observations use cannot tell a
// correct capped-short `remaining` (2) from a raw-derived one (6) — both
// land in the same "many" bucket.
//
// capped-full ALONE would be green under the wrong shortcut
// `effective := count` (remaining 0 either way) — capped-short is the
// discriminating shape and is not optional.

#[test]
fn budget_eff_native_read_some_capped_full_and_short_reify_effective_not_raw_remaining() {
    assert_eq!(
        run_checked_bounded_nat_fixture(
            4,
            0,
            8,
            4,
            Some(0),
            BoundedNatFixtureObservation::RawRemainingScalar,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        0,
        "ReadSome capped-full: raw 8, effective 4, count 4 -> remaining 0",
    );
    assert_eq!(
        run_checked_bounded_nat_fixture(
            2,
            0,
            8,
            4,
            Some(0),
            BoundedNatFixtureObservation::RawRemainingScalar,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        2,
        "ReadSome capped-short: raw 8, effective 4, count 2 -> remaining 2 \
         (NOT 6 == raw 8 - count 2, the pre-fix defect this WP closes)",
    );
}

#[test]
fn budget_eff_native_wrote_capped_full_and_short_reify_effective_not_raw_remaining() {
    assert_eq!(
        run_checked_bounded_nat_fixture(
            4,
            0,
            8,
            4,
            None,
            BoundedNatFixtureObservation::RawRemainingScalar,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        0,
        "Wrote capped-full: raw 8, effective 4, count 4 -> remaining 0",
    );
    assert_eq!(
        run_checked_bounded_nat_fixture(
            2,
            0,
            8,
            4,
            None,
            BoundedNatFixtureObservation::RawRemainingScalar,
            BoundedNatLoweringMutation::Exact,
        )
        .unwrap(),
        2,
        "Wrote capped-short: raw 8, effective 4, count 2 -> remaining 2 \
         (NOT 6 == raw 8 - count 2, the pre-fix defect this WP closes)",
    );
}

#[test]
fn budget_eff_native_fails_closed_on_effective_zero_below_count_and_above_raw() {
    // Boundary constraint 3: `0 < count <= effective_request <= raw_length`.
    // Each row violates exactly one conjunct; `mint_validated_progress_nat`
    // must reject all three rather than mint a carrier.
    for (label, count, request_length, effective_request) in [
        ("effective_request == 0", 2, 8, 0),
        ("effective_request(3) < count(4)", 4, 8, 3),
        ("effective_request(9) > raw request_length(8)", 2, 8, 9),
    ] {
        assert_eq!(
            run_checked_bounded_nat_fixture(
                count,
                0,
                request_length,
                effective_request,
                Some(0),
                BoundedNatFixtureObservation::OrdinaryCount,
                BoundedNatLoweringMutation::Exact,
            )
            .unwrap(),
            -1,
            "{label} must fail closed, not mint a carrier",
        );
    }
}

fn run_borrowed_fixture(expr: &RuntimeExpr, root: &BorrowedFixtureValue) -> i64 {
    let compiled = compile_expr_into_module(
        new_jit_module().expect("JIT module"),
        "px4_borrowed_fixture",
        Linkage::Local,
        expr,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        None,
        Some(test_only_distinguished_root_join_plan()),
        None,
    )
    .expect("borrowed fixture lowers");
    let mut host_context = ();
    let invocation = RootIngressFixture {
        process_input: root,
        host_context: (&mut host_context as *mut ()).cast(),
        capability: 1_u64 << 32,
    };
    compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("borrowed fixture runs")
        .1
        .expect("borrowed fixture returns scalar")
}

thread_local! {
    static B2F_EXPECTED_HOST_CONTEXT: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
    static B2F_HOST_CONTEXT_OBSERVATION: std::cell::Cell<(usize, usize)> =
        const { std::cell::Cell::new((0, 0)) };
}

extern "C" fn b2f_host_context_probe(
    host_context: *const std::ffi::c_void,
    operation: i64,
    _request: *const std::ffi::c_void,
    _request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    let expected = B2F_EXPECTED_HOST_CONTEXT.with(std::cell::Cell::get);
    B2F_HOST_CONTEXT_OBSERVATION.with(|cell| {
        let (calls, mismatches) = cell.get();
        cell.set((
            calls + 1,
            mismatches + usize::from(host_context as usize != expected),
        ));
    });
    if host_context as usize != expected
        || operation != ken_host::HostOpV1::ConsoleWrite as i64
    {
        return -1;
    }
    let layout = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::ConsoleWrite)
        .expect("ConsoleWrite has a generated wire layout");
    // SAFETY: the generated caller supplies the target-C-sized reply record.
    unsafe {
        std::ptr::write_bytes(reply.cast::<u8>(), 0, layout.reply_size as usize);
        *(reply
            .cast::<u8>()
            .add(layout.reply_tag_offset as usize)
            .cast::<u64>()) = layout.reply_unit_tag;
    }
    0
}

fn b2f_context_fixture() -> RuntimeExpr {
    RuntimeExpr::Let {
        value: Box::new(console_write_effect()),
        body: Box::new(RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: Vec::new(),
                body: Box::new(RuntimeExpr::Let {
                    value: Box::new(console_write_effect()),
                    body: Box::new(RuntimeExpr::Construct {
                        constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                        args: Vec::new(),
                    }),
                }),
            }),
            args: Vec::new(),
        }),
    }
}

fn run_b2f_context_fixture(
    mutation: HostContextPropagationMutation,
) -> (i64, (usize, usize)) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_host_context_propagation_mutation(HostContextPropagationMutation::Exact);
            B2F_EXPECTED_HOST_CONTEXT.with(|cell| cell.set(0));
            B2F_HOST_CONTEXT_OBSERVATION.with(|cell| cell.set((0, 0)));
        }
    }
    let _reset = Reset;
    set_host_context_propagation_mutation(mutation);
    let isa = native_isa().expect("native ISA");
    let mut jit = JITBuilder::with_isa(isa, default_libcall_names());
    jit.symbol(
        "ken_host_dispatch_v1",
        b2f_host_context_probe as *const u8,
    );
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let expression = b2f_context_fixture();
    let compiled = compile_expr_into_module(
        JITModule::new(jit),
        "b2f_host_context_envelope",
        Linkage::Local,
        &expression,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )
    .expect("the context-propagation fixture compiles");
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut context = 0u64;
    let ingress = RootIngressFixture {
        process_input: &input,
        host_context: (&mut context as *mut u64).cast(),
        capability: 1_u64 << 32,
    };
    B2F_EXPECTED_HOST_CONTEXT.with(|cell| cell.set(ingress.host_context as usize));
    let result = compiled
        .run_with_profile(Some((&ingress as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("the context-propagation fixture runs")
        .1
        .expect("the process fixture returns a status");
    let observation = B2F_HOST_CONTEXT_OBSERVATION.with(std::cell::Cell::get);
    (result, observation)
}

#[test]
fn root_and_descendant_effects_share_only_the_direct_host_context() {
    let (status, exact) = run_b2f_context_fixture(HostContextPropagationMutation::Exact);
    assert_eq!(status, 0, "the descendant process answer must reach the root");
    assert_eq!(exact, (2, 0), "both host effects must see the direct context");

    for mutation in [
        HostContextPropagationMutation::ServicesPointer,
        HostContextPropagationMutation::NativeIntArena,
        HostContextPropagationMutation::BoundaryArena,
        HostContextPropagationMutation::Null,
        HostContextPropagationMutation::LaunchIngress,
    ] {
        let (_, (calls, mismatches)) = run_b2f_context_fixture(mutation);
        assert!(calls > 0, "{mutation:?} never reached the host assertion");
        assert!(
            mismatches > 0,
            "{mutation:?} did not perturb direct-context propagation"
        );
    }
}

fn b2f_process_pair_fixture() -> RuntimeExpr {
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(0), RuntimeExpr::Var(1)],
            params: Vec::new(),
            body: Box::new(RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![RuntimeMatchCase {
                    constructor: crate::PROCESS_INPUT_CONSTRUCTOR.to_string(),
                    binders: 3,
                    body: RuntimeExpr::Let {
                        value: Box::new(RuntimeExpr::Effect {
                            bracket_acquire: None,
                            family: "FS".to_string(),
                            operation: ken_host::HostOpV1::FsReadFile,
                            capability: Some(crate::RuntimeCapabilityUse {
                                identity: "b2f.process.capability".to_string(),
                                value: Box::new(RuntimeExpr::Var(4)),
                            }),
                            args: vec![RuntimeExpr::Value(RuntimeValue::Bytes(
                                b"b2f-process-pair".to_vec(),
                            ))],
                        }),
                        body: Box::new(RuntimeExpr::Construct {
                            constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                            args: Vec::new(),
                        }),
                    },
                }],
                default: RuntimeTrap {
                    code: RuntimeTrapCode::PatternMatchFailure,
                    message: "B2F process-pair capture default".to_string(),
                },
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            }),
        }),
        args: Vec::new(),
    }
}

/// The D2 witness differs from [`b2f_process_pair_fixture`] only in the path
/// operand's route. The inner closure receives the literal path through a unit
/// parameter, so `FsReadFile` sees it as a carried word while retaining the
/// real process capability through the closure capture.
fn b2f_carried_site_operand_fixture() -> RuntimeExpr {
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(0), RuntimeExpr::Var(1)],
            params: Vec::new(),
            body: Box::new(RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![RuntimeMatchCase {
                    constructor: crate::PROCESS_INPUT_CONSTRUCTOR.to_string(),
                    binders: 3,
                    body: RuntimeExpr::Let {
                        value: Box::new(RuntimeExpr::Call {
                            callee: Box::new(RuntimeExpr::LexicalClosure {
                                captures: vec![RuntimeExpr::Var(4)],
                                params: vec!["path".to_string()],
                                body: Box::new(RuntimeExpr::Effect {
                                    bracket_acquire: None,
                                    family: "FS".to_string(),
                                    operation: ken_host::HostOpV1::FsReadFile,
                                    capability: Some(crate::RuntimeCapabilityUse {
                                        identity: "b2f.process.capability".to_string(),
                                        value: Box::new(RuntimeExpr::Var(1)),
                                    }),
                                    args: vec![RuntimeExpr::Var(0)],
                                }),
                            }),
                            args: vec![RuntimeExpr::Value(RuntimeValue::Bytes(
                                b"b2f-carried-site-operand".to_vec(),
                            ))],
                        }),
                        body: Box::new(RuntimeExpr::Construct {
                            constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                            args: Vec::new(),
                        }),
                    },
                }],
                default: RuntimeTrap {
                    code: RuntimeTrapCode::PatternMatchFailure,
                    message: "B2F carried site-operand default".to_string(),
                },
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            }),
        }),
        args: Vec::new(),
    }
}

thread_local! {
    static B2F_PROCESS_PAIR_OBSERVATION: std::cell::Cell<(usize, u64)> =
        const { std::cell::Cell::new((0, 0)) };
}

extern "C" fn b2f_process_pair_probe(
    _host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    _request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    if operation != ken_host::HostOpV1::FsReadFile as i64
        || request.is_null()
        || reply.is_null()
    {
        return -1;
    }
    let layout = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::FsReadFile)
        .expect("FsReadFile has a generated wire layout");
    // SAFETY: the generated request has the layout selected above.
    let capability = unsafe {
        *(request
            .cast::<u8>()
            .add(layout.request_offsets[0] as usize)
            .cast::<u64>())
    };
    B2F_PROCESS_PAIR_OBSERVATION.with(|cell| {
        let (calls, _) = cell.get();
        cell.set((calls + 1, capability));
    });
    // SAFETY: the generated caller supplies the target-C-sized reply record.
    unsafe {
        std::ptr::write_bytes(reply.cast::<u8>(), 0, layout.reply_size as usize);
        *(reply
            .cast::<u8>()
            .add(layout.reply_tag_offset as usize)
            .cast::<u64>()) = layout.reply_bytes_tag;
    }
    0
}

fn compile_b2f_fixture(
    symbol: &str,
    expression: &RuntimeExpr,
) -> Result<CompiledModule<JITModule>, CraneliftBackendError> {
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let isa = native_isa().expect("native ISA");
    let mut jit = JITBuilder::with_isa(isa, default_libcall_names());
    jit.symbol(
        "ken_host_dispatch_v1",
        b2f_process_pair_probe as *const u8,
    );
    compile_expr_into_module(
        JITModule::new(jit),
        symbol,
        Linkage::Local,
        expression,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )
}

fn compile_b2f_process_pair_fixture() -> Result<CompiledModule<JITModule>, CraneliftBackendError> {
    compile_b2f_fixture("b2f_process_pair_slots", &b2f_process_pair_fixture())
}

fn compile_b2f_carried_site_operand_fixture(
) -> Result<CompiledModule<JITModule>, CraneliftBackendError> {
    compile_b2f_fixture(
        "b2f_carried_site_operand",
        &b2f_carried_site_operand_fixture(),
    )
}

thread_local! {
    static DIRECTORY_REPLY_PAYLOAD: std::cell::RefCell<(u64, Vec<u8>)> =
        const { std::cell::RefCell::new((0, Vec::new())) };
}

extern "C" fn directory_reply_probe(
    _host_context: *const std::ffi::c_void,
    operation: i64,
    _request: *const std::ffi::c_void,
    _request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    use ken_host::HostOpV1 as Op;
    let Some(op) = [Op::FsOpenDirectory, Op::FsReadDirectoryBatch]
        .into_iter()
        .find(|&op| operation == op as i64)
    else {
        return -1;
    };
    if reply.is_null() {
        return -1;
    }
    let layout = ken_host::host_effect_wire_layout_v1(op).expect("directory wire layout");
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, layout.reply_size as usize) };
    let store = |offset: u32, value: u64| unsafe {
        *reply.cast::<u8>().add(offset as usize).cast::<u64>() = value;
    };
    if op == Op::FsOpenDirectory {
        store(layout.reply_tag_offset, layout.reply_resource_tag);
        store(layout.reply_detail_offset, 11);
        return 0;
    }
    DIRECTORY_REPLY_PAYLOAD.with(|held| {
        let held = held.borrow();
        let (detail, payload) = &*held;
        store(layout.reply_detail_offset, *detail);
        unsafe {
            *(reply
                .cast::<u8>()
                .add(layout.reply_tag_offset as usize)
                .cast::<u64>()) = layout.reply_bytes_tag;
            *(reply
                .cast::<u8>()
                .add(layout.reply_bytes_data_offset as usize)
                .cast::<*const u8>()) = if payload.is_empty() { std::ptr::null() } else { payload.as_ptr() };
            *(reply
                .cast::<u8>()
                .add(layout.reply_bytes_len_offset as usize)
                .cast::<usize>()) = payload.len();
        }
    });
    0
}

fn directory_reply_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::FsOpenDirectory,
            capability: Some(crate::RuntimeCapabilityUse {
                identity: "directory.reply.capability".to_string(),
                value: Box::new(RuntimeExpr::Var(1)),
            }),
            args: vec![RuntimeExpr::Value(RuntimeValue::Bytes(
                b"directory".to_vec(),
            ))],
        }),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.result_ok.clone(),
            binders: 1,
            body: RuntimeExpr::Let {
                value: Box::new(RuntimeExpr::Effect {
                    bracket_acquire: None,
                    family: "FS".to_string(),
                    operation: ken_host::HostOpV1::FsReadDirectoryBatch,
                    capability: None,
                    args: vec![RuntimeExpr::Var(0)],
                }),
                body: Box::new(RuntimeExpr::Construct {
                    constructor: symbols.exit_success.clone(),
                    args: Vec::new(),
                }),
            },
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "directory probe must acquire a resource".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

fn compile_directory_reply_fixture(
) -> Result<CompiledModule<JITModule>, CraneliftBackendError> {
    let isa = native_isa().expect("native ISA");
    let mut jit = JITBuilder::with_isa(isa, default_libcall_names());
    jit.symbol(
        "ken_host_dispatch_v1",
        directory_reply_probe as *const u8,
    );
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    compile_expr_into_module(
        JITModule::new(jit),
        "abi_a3_directory_reply_decoder",
        Linkage::Local,
        &directory_reply_fixture(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )
}

fn run_directory_reply_fixture(detail: u64, payload: Vec<u8>) -> i64 {
    DIRECTORY_REPLY_PAYLOAD.with(|held| *held.borrow_mut() = (detail, payload));
    let compiled = compile_directory_reply_fixture()
        .expect("DirectoryEntries decoder fixture lowers");
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut context = 0u64;
    let ingress = RootIngressFixture {
        process_input: &input,
        host_context: (&mut context as *mut u64).cast(),
        capability: 1_u64 << 32,
    };
    compiled
        .run_with_profile(Some((&ingress as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("directory decoder fixture runs")
        .1
        .expect("directory decoder returns a status")
}

/// Promise class: durable fail-closed decoder invariant. The valid control
/// reaches one copied name/kind entry; every truncation, trailing byte,
/// over-count, or invalid closed kind fails before the result is published.
#[test]
fn directory_entries_decoder_is_bounded_and_consumes_the_whole_payload() {
    let valid = vec![
        1, 0, 0, 0, 0, 0, 0, 0,
        1, 0, 0, 0, 0, 0, 0, 0, b'a', 0,
    ];
    use ken_host::{DIRECTORY_BATCH_END_V1 as END, DIRECTORY_BATCH_ENTRIES_V1 as ENTRIES};
    assert_eq!(run_directory_reply_fixture(END, vec![]), 0);
    assert_eq!(run_directory_reply_fixture(END, valid.clone()), -1);
    assert_eq!(run_directory_reply_fixture(u64::MAX, vec![]), -1);
    assert_eq!(run_directory_reply_fixture(ENTRIES, vec![0; 8]), -1, "Entries must contain at least one entry");
    assert_eq!(run_directory_reply_fixture(ENTRIES, valid.clone()), 0);

    for end in [0, 7, 8, 16, 17] {
        assert_eq!(
            run_directory_reply_fixture(ENTRIES, valid[..end].to_vec()),
            -1,
            "payload truncation at {end} must fail closed"
        );
    }
    let mut trailing = valid.clone();
    trailing.push(0);
    assert_eq!(run_directory_reply_fixture(ENTRIES, trailing), -1);
    let with_kind = |tag: u8| {
        let mut payload = valid.clone();
        *payload.last_mut().unwrap() = tag;
        payload
    };
    for kind in ken_host::FsNodeKindV1::ALL {
        assert_eq!(run_directory_reply_fixture(ENTRIES, with_kind(kind.tag())), 0, "{kind:?}");
    }
    let unknown = ken_host::FsNodeKindV1::ALL.len() as u8;
    assert_eq!(run_directory_reply_fixture(ENTRIES, with_kind(unknown)), -1);
    let mut impossible_count = valid;
    impossible_count[0] = 2;
    assert_eq!(run_directory_reply_fixture(ENTRIES, impossible_count), -1);
    DIRECTORY_REPLY_PAYLOAD.with(|held| held.borrow_mut().1.clear());
}

/// Promise class: durable ownership-source invariant for each decoded name.
/// The mutation keeps the same response span and entry arity but presents that
/// span as a scalar; exact child reconciliation must reject it.
#[test]
fn directory_entry_name_is_a_governed_host_response_referent() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
        }
    }
    let _reset = Reset;
    set_effect_seat_dispatch_mutation(
        EffectSeatDispatchMutation::HostResponseAsScalar,
    );
    let error = match compile_directory_reply_fixture() {
        Ok(_) => panic!("a scalar inherited the response-name owner proof"),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("HostResponseReferent")
            && error.contains("different node"),
        "the refusal must come from exact response-name reconciliation: {error}"
    );
}

/// `RT-SITEOP-CARRIED-WITNESS` `AC-1`: the carried path is projected through
/// the emitted helper, but the source seat's authority cannot be lent to a
/// different lowered value.
#[test]
fn carried_site_operand_projection_preserves_the_exact_source_witness() {
    const SUBSTITUTION_ASSERTION: &str =
        "the source seat's authority must not admit a substituted site operand";

    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
        }
    }
    let _reset = Reset;

    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    compile_b2f_carried_site_operand_fixture()
        .expect("the exact carried site operand projects through the emitted helper");

    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::SubstituteSiteOperandValue);
    let substitution_red = std::panic::catch_unwind(|| {
        compile_b2f_carried_site_operand_fixture().expect(SUBSTITUTION_ASSERTION);
    })
    .expect_err("the substitution must make the exact-success assertion red");
    assert!(
        site_operand_substitution_hits() > 0,
        "the substitution mutation never reached the carried projection"
    );
    let message = substitution_red
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| substitution_red.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert!(
        message.contains(SUBSTITUTION_ASSERTION) && message.contains("the emitter built a Int"),
        "the substitution reached the wrong assertion or refusal: {message}"
    );

    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    compile_b2f_carried_site_operand_fixture()
        .expect("the exact carried projection compiles after the mutation clears");
}

const LAUNCH_INGRESS_CHILD_ENV: &str = "KEN_B2F_LAUNCH_INGRESS_CHILD";
const LAUNCH_INGRESS_EMITTED: &str = "b2f launch-ingress child: mutated program emitted";

/// The process-pair root ingress. The retained direct context is deliberately
/// opaque. It has enough addressable storage to make an accidental fixed-offset
/// load harmless, but it is not launch-ingress-shaped and contains no
/// source-pair value.
fn with_process_pair_ingress<R>(body: impl FnOnce(&RootIngressFixture) -> R) -> R {
    let fields = [
        BorrowedFixtureValue {
            kind: 2,
            tag: 2,
            data: std::ptr::null(),
            len: 0,
        },
        BorrowedFixtureValue {
            kind: 2,
            tag: 2,
            data: std::ptr::null(),
            len: 0,
        },
        BorrowedFixtureValue {
            kind: 1,
            tag: 0,
            data: std::ptr::null(),
            len: 0,
        },
    ];
    let process_input = BorrowedFixtureValue {
        kind: 2,
        tag: 1,
        data: fields.as_ptr().cast(),
        len: fields.len(),
    };
    let mut direct_context = DirectHostContextFixture {
        opaque: [std::ptr::null_mut(); 3],
    };
    let ingress = RootIngressFixture {
        process_input: &process_input,
        host_context: (&mut direct_context as *mut DirectHostContextFixture).cast(),
        capability: 1_u64 << 32,
    };
    body(&ingress)
}

/// Child half of the ReintroduceLaunchIngress control, run only by
/// `the_process_pair_reaches_a_retained_body_only_through_declared_slots`.
/// The mutation hands the callee a context word that points at an object of
/// another type, so what its native code then does is no part of any
/// contract. It runs here, in its own process, where a native fault cannot
/// abort the parent's other arms.
#[test]
fn launch_ingress_recovery_child() {
    if std::env::var_os(LAUNCH_INGRESS_CHILD_ENV).is_none() {
        return;
    }
    set_process_slot_mutation(ProcessSlotMutation::ReintroduceLaunchIngress);
    let compiled = compile_b2f_process_pair_fixture()
        .expect("the explicit launch-ingress recovery mutation still emits");
    println!("{LAUNCH_INGRESS_EMITTED}");
    std::io::Write::flush(&mut std::io::stdout()).expect("the child marker reaches the parent");
    let recovered = with_process_pair_ingress(|ingress| {
        compiled
            .run_with_profile(
                Some((ingress as *const RootIngressFixture).cast()),
                crate::boundary_resource_profile::starter_smoke_profile(),
            )
            .expect("the explicit launch-ingress recovery mutation runs")
            .1
            .expect("the explicit launch-ingress recovery mutation returns a status")
    });
    assert_ne!(
        recovered, 0,
        "reintroduced launch ingress recovered the capability-using process answer"
    );
    assert_eq!(
        B2F_PROCESS_PAIR_OBSERVATION.with(std::cell::Cell::get),
        (0, 0),
        "the invalid raw launch-ingress pair reached the host"
    );
}

#[test]
fn the_process_pair_reaches_a_retained_body_only_through_declared_slots() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_process_slot_mutation(ProcessSlotMutation::Exact);
            B2F_PROCESS_PAIR_OBSERVATION.with(|cell| cell.set((0, 0)));
        }
    }
    let _reset = Reset;

    for mutation in [
        ProcessSlotMutation::DeleteProcessInput,
        ProcessSlotMutation::DeleteCapability,
    ] {
        set_process_slot_mutation(mutation);
        let error = match compile_b2f_process_pair_fixture() {
            Ok(_) => panic!("deleting either declared root slot must refuse emission"),
            Err(error) => error,
        };
        assert!(
            error.to_string().contains("declared input"),
            "{mutation:?} failed for the wrong reason: {error}"
        );
    }

    set_process_slot_mutation(ProcessSlotMutation::Exact);
    let (exact, capability) = with_process_pair_ingress(|ingress| {
        let status = compile_b2f_process_pair_fixture()
            .expect("the exact declared pair compiles")
            .run_with_profile(
                Some((ingress as *const RootIngressFixture).cast()),
                crate::boundary_resource_profile::starter_smoke_profile(),
            )
            .expect("the exact declared pair runs")
            .1
            .expect("the exact declared pair returns a status");
        (status, ingress.capability)
    });
    assert_eq!(
        exact, 0,
        "the descendant process answer must reach the root"
    );
    let exact_observation = B2F_PROCESS_PAIR_OBSERVATION.with(std::cell::Cell::get);
    assert_eq!(exact_observation, (1, capability));

    set_process_slot_mutation(ProcessSlotMutation::AttemptFixedContextOffsets);
    let fixed_context_error = match compile_b2f_process_pair_fixture() {
        Ok(_) => panic!("the old fixed-context offset evasion was accepted"),
        Err(error) => error,
    };
    assert_eq!(
        fixed_context_error.to_string(),
        "Cranelift backend failure: module operation failed: fixed \
         host-dispatch context is not semantic process-pair storage"
    );

    // MEASURED: the positive control changes both ends of the route: the root
    // caller explicitly injects its launch-ingress pointer, and the callee
    // reloads the pair from that reintroduced pointer.
    // CLAIMED: process input and capability reach a unit only through declared
    // slots.
    // THE GAP: the retained host context is independently exercised above as
    // opaque storage; merely substituting offsets against it is not this
    // mutation and has no source-pair value to recover. The mutated program
    // runs in launch_ingress_recovery_child's process. A non-zero status with
    // the host unreached and a native memory fault after emission are both its
    // red. Which one occurs depends on the wrong object it reads and differs
    // between builds: PX10 B2's CI build faults, the local build refuses. It
    // is not an emitter property.
    let child = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "cranelift_backend::lowering::core::tests::effects::launch_ingress_recovery_child",
            "--nocapture",
        ])
        .env(LAUNCH_INGRESS_CHILD_ENV, "1")
        .output()
        .expect("isolated launch-ingress recovery child");
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(
        stdout.lines().any(|line| line == LAUNCH_INGRESS_EMITTED),
        "the launch-ingress mutation never reached native execution: {child:?}"
    );
    let refused = child.status.success() && stdout.contains("1 passed; 0 failed");
    // SIGBUS (7) and SIGSEGV (11) on Linux: a native memory fault after
    // emission. SIGABRT is Rust's own abort and is not accepted.
    #[cfg(unix)]
    let faulted = matches!(
        std::os::unix::process::ExitStatusExt::signal(&child.status),
        Some(7 | 11)
    );
    #[cfg(not(unix))]
    let faulted = false;
    assert!(
        refused || faulted,
        "the reintroduced launch-ingress mutation must red by refusal or native fault: {child:?}"
    );
}

#[test]
fn borrowed_ingress_malformed_metadata_fails_closed() {
    let malformed = BorrowedFixtureValue {
        kind: 99,
        tag: 1,
        data: std::ptr::null(),
        len: 3,
    };
    let expr = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![RuntimeMatchCase {
            constructor: crate::PROCESS_INPUT_CONSTRUCTOR.to_string(),
            binders: 3,
            body: RuntimeExpr::Value(RuntimeValue::Int((0).into())),
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "malformed process root".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    assert_eq!(run_borrowed_fixture(&expr, &malformed), -1);
    let null_fields = BorrowedFixtureValue {
        kind: 2,
        tag: 1,
        data: std::ptr::null(),
        len: 3,
    };
    assert_eq!(run_borrowed_fixture(&expr, &null_fields), -1);
    let wrong_arity = BorrowedFixtureValue {
        kind: 2,
        tag: 1,
        data: (&malformed as *const BorrowedFixtureValue).cast(),
        len: 2,
    };
    assert_eq!(run_borrowed_fixture(&expr, &wrong_arity), -1);
    assert!(crate::object_linker_packaging::process_starter_c_stub(&crate::boundary_resource_profile::starter_smoke_profile())
        .contains("ken native trap: malformed borrowed process input"));
}

#[test]
fn borrowed_ingress_bytes_at_preserves_safe_none_bounds() {
    let cwd = [0xff_u8];
    let fields = [
        BorrowedFixtureValue {
            kind: 2,
            tag: 2,
            data: std::ptr::null(),
            len: 0,
        },
        BorrowedFixtureValue {
            kind: 2,
            tag: 2,
            data: std::ptr::null(),
            len: 0,
        },
        BorrowedFixtureValue {
            kind: 1,
            tag: 0,
            data: cwd.as_ptr().cast(),
            len: cwd.len(),
        },
    ];
    let root = BorrowedFixtureValue {
        kind: 2,
        tag: 1,
        data: fields.as_ptr().cast(),
        len: 3,
    };
    let none = "ctor:fixture::Option::None";
    let some = "ctor:fixture::Option::Some";
    let expr = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![RuntimeMatchCase {
            constructor: crate::PROCESS_INPUT_CONSTRUCTOR.to_string(),
            binders: 3,
            body: RuntimeExpr::Construct {
                constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
                args: vec![RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::PrimitiveCall {
                        primitive: RuntimePrimitive {
                            symbol: "bytes_at".to_string(),
                            partiality: RuntimePartiality::SafeOption {
                                none: none.to_string(),
                                some: some.to_string(),
                                obligation: Some("obl:px4.bounds".to_string()),
                            },
                        },
                        args: vec![
                            RuntimeExpr::Var(2),
                            RuntimeExpr::Value(RuntimeValue::Int((99).into())),
                        ],
                    }),
                    cases: vec![
                        RuntimeMatchCase {
                            constructor: none.to_string(),
                            binders: 0,
                            // D8: make this predecessor a declared-unit result.
                            // The borrowed Option eliminator must consume the
                            // precomputed CarrierWord plan rather than forcing
                            // its historical two-native-word merge.
                            body: RuntimeExpr::Call {
                                callee: Box::new(RuntimeExpr::LexicalClosure {
                                    captures: Vec::new(),
                                    params: Vec::new(),
                                    body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(
                                        (7).into(),
                                    ))),
                                }),
                                args: Vec::new(),
                            },
                        },
                        RuntimeMatchCase {
                            constructor: some.to_string(),
                            binders: 1,
                            body: RuntimeExpr::Value(RuntimeValue::Int((9).into())),
                        },
                    ],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "invalid bytes_at option".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                }],
            },
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "invalid process input".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    assert_eq!(run_borrowed_fixture(&expr, &root), 7);
}

#[test]
fn dynamic_host_result_producer_missing_case_routes_to_default() {
    assert!(
        dynamic_host_result_producer_case(&[], "ctor:prelude::Result::Ok")
            .expect("missing case is a fail-closed default route")
            .is_none()
    );
    emit_process_entrypoint_object_with_cranelift(
        &host_result_computational_fixture(1, false, true),
        "ken_px7m_missing_case_default",
    )
    .expect("the absent dynamic arm lowers through the producer default trap");
}
#[test]
fn px8n_fs_write_at_arm_constructs_short_wrote_and_exact_no_progress() {
    let (short, fixture) = run_px8n_write_arm_fixture(PX8N_SHORT_WROTE);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(
        short, 3,
        "Wrote 1 of 4 exposes predecessor Zero and remaining structural Nat 3",
    );

    let (zero, fixture) = run_px8n_write_arm_fixture(PX8N_ZERO_WRITE);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(
        zero, 70,
        "zero write reaches exact ResourceError.NoProgress"
    );
}

/// Durable invariant (`PX8-ERRID-ALLOC`): native checked-value projection uses
/// generated wire identities, not the Ken declaration's constructor order.
#[test]
fn native_resource_error_projection_follows_the_generated_wire_tail() {
    let cases: &[(
        u64,
        fn(&crate::NativeProcessSymbols) -> RuntimeExpr,
        i64,
        &str,
    )] = &[
        (
            PX8_ERRPROJ_BUFFER_LIMIT,
            px8_buffer_limit_projection_fixture,
            75,
            "BufferLimit",
        ),
        (
            PX8_ERRPROJ_INVALID_OFFSET,
            px8_invalid_offset_projection_fixture,
            76,
            "InvalidOffset",
        ),
        (
            PX8_ERRPROJ_INVALID_BOUNDS,
            px8_invalid_bounds_projection_fixture,
            77,
            "InvalidBounds",
        ),
        (
            PX8_ERRPROJ_NO_PROGRESS,
            px8_no_progress_projection_fixture,
            78,
            "NoProgress",
        ),
        (
            PX8_ERRPROJ_ALLOCATION_FAILED,
            px8_allocation_failed_projection_fixture,
            79,
            "AllocationFailed",
        ),
    ];

    for &(scenario, expression, expected, name) in cases {
        let (actual, fixture) = run_px8n_arm_fixture(scenario, expression);
        assert_eq!(fixture.malformed_request, 0, "{name}: request/reply shape");
        assert_eq!(fixture.call_index, 1, "{name}: one real host dispatch");
        assert_eq!(
            actual, expected,
            "{name}: wire detail must project to its exact checked constructor"
        );
    }
}

/// Promise class: normative compatibility vector. MEASURED: a real native
/// host-call reply carrying generic I/O error code 11 selects exactly
/// `ResourceHostIO Revoked`, while neighboring code 10 is rejected by the same
/// checked match. CLAIMED: native projection shares the canonical revoked
/// identity without collapsing it to another I/O arm. THE GAP: provenance
/// admission is host-side and pinned independently; this test owns the
/// wire-to-checked-value projection only.
#[test]
fn native_resource_origin_projects_resource_host_io_revoked() {
    let (actual, fixture) = run_px8n_arm_fixture(
        ABI_REVOKE_D2_ERRPROJ_REVOKED,
        px9_resource_origin_revoked_projection_fixture,
    );
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 2);
    assert_eq!(actual, 80);

    let (neighbor, fixture) = run_px8n_arm_fixture(
        ABI_REVOKE_D2_ERRPROJ_REVOKED | PX8_ERRPROJ_NONZERO_PAYLOAD,
        px9_resource_origin_revoked_projection_fixture,
    );
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 2);
    assert_eq!(neighbor, -4, "Unsupported must not alias canonical Revoked");
}

#[test]
fn native_nullary_resource_error_set_rejects_payloads_and_unknown_identities() {
    let cases: &[(u64, fn(&crate::NativeProcessSymbols) -> RuntimeExpr, &str)] = &[
        (
            PX8_ERRPROJ_BUFFER_LIMIT,
            px8_buffer_limit_projection_fixture,
            "BufferLimit",
        ),
        (
            PX8_ERRPROJ_INVALID_OFFSET,
            px8_invalid_offset_projection_fixture,
            "InvalidOffset",
        ),
        (
            PX8_ERRPROJ_INVALID_BOUNDS,
            px8_invalid_bounds_projection_fixture,
            "InvalidBounds",
        ),
        (
            PX8_ERRPROJ_NO_PROGRESS,
            px8_no_progress_projection_fixture,
            "NoProgress",
        ),
        (
            PX8_ERRPROJ_ALLOCATION_FAILED,
            px8_allocation_failed_projection_fixture,
            "AllocationFailed",
        ),
    ];

    for &(scenario, expression, name) in cases {
        let (actual, fixture) =
            run_px8n_arm_fixture(scenario | PX8_ERRPROJ_NONZERO_PAYLOAD, expression);
        assert_eq!(fixture.malformed_request, 0, "{name}: request shape");
        assert_eq!(fixture.call_index, 1, "{name}: one real host dispatch");
        assert_eq!(
            actual, -1,
            "{name}: a generated nullary identity rejects nonzero payload"
        );
    }

    let (actual, fixture) = run_px8n_arm_fixture(
        PX8_ERRPROJ_UNKNOWN_IDENTITY,
        px8_buffer_limit_projection_fixture,
    );
    assert_eq!(
        fixture.malformed_request, 0,
        "unknown identity: request shape"
    );
    assert_eq!(
        fixture.call_index, 1,
        "unknown identity: one real host dispatch"
    );
    assert_eq!(
        actual, -1,
        "a nonmember wire identity must not enter the shared nullary arm"
    );
}

const ABI_S6_D5A_MAPPING_LIMIT: u64 = 0;
const ABI_S6_D5A_KIND_MISMATCH: u64 = 1;

fn abi_s6_mapping_allocate() -> RuntimeExpr {
    RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::MappingAllocate,
        capability: None,
        args: vec![
            RuntimeExpr::Value(RuntimeValue::Int(8.into())),
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::MappingProt::ReadOnly".to_string(),
                args: Vec::new(),
            },
        ],
    }
}

fn abi_s6_mapping_limit_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "ABI-S6 D5a MappingLimit projection default".to_string(),
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(abi_s6_mapping_allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.resource_mapping_limit.clone(),
                        binders: 0,
                        body: px8n_failure(
                            symbols,
                            RuntimeExpr::Value(RuntimeValue::Int(90.into())),
                        ),
                    }],
                    default: trap(),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(99.into()))),
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

fn abi_s6_mapping_kind_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "ABI-S6 D5a Mapping ResourceKind projection default".to_string(),
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(abi_s6_mapping_allocate()),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.result_err.clone(),
            binders: 1,
            body: RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![crate::RuntimeMatchCase {
                    constructor: symbols.resource_kind_mismatch.clone(),
                    binders: 2,
                    body: px8n_failure(
                        symbols,
                        RuntimeExpr::Value(RuntimeValue::Int(91.into())),
                    ),
                }],
                default: trap(),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

const PX11_SCRIPTED_RELEASE_FAILED: u64 = 256;

fn px11_release_kind_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX11 release kind projection".to_string(),
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(abi_s6_mapping_allocate()),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.result_err.clone(),
            binders: 1,
            body: RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![crate::RuntimeMatchCase {
                    constructor: symbols.resource_release_failed.clone(),
                    binders: 3,
                    body: RuntimeExpr::Match {
                        scrutinee: Box::new(RuntimeExpr::Var(0)),
                        cases: symbols.resource_kind_symbols.iter().enumerate().map(|(position, constructor)| {
                            crate::RuntimeMatchCase {
                                constructor: constructor.clone(),
                                binders: 0,
                                body: px8n_failure(symbols, RuntimeExpr::Value(
                                    RuntimeValue::Int((100 + position as i64).into()),
                                )),
                            }
                        }).collect(),
                        default: trap(),
                        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                    },
                }],
                default: trap(),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

/// Durable invariant. MEASURED: the native guard, aggregate plan and reifier
/// deliver each injected ReleaseFailed kind as its checked constructor.
/// CLAIMED: the native closed kind set admits every host member.
/// THE GAP: the host reply is scripted; this does not require a real failed close.
#[test]
fn px11_every_catalog_resource_kind_reifies_through_native_reply_validation() {
    for (position, (kind, tag)) in ken_host::resource_kind_population_v1().unwrap().into_iter().enumerate() {
        assert_eq!(run_abi_s6_d5a_reifier_fixture(PX11_SCRIPTED_RELEASE_FAILED + tag, px11_release_kind_fixture),
            100 + position as i64, "kind {kind:?} with wire tag {tag}");
    }
}

fn run_abi_s6_d5a_reifier_fixture(
    scenario: u64,
    expression: fn(&crate::NativeProcessSymbols) -> RuntimeExpr,
) -> i64 {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol(
        "ken_host_dispatch_v1",
        abi_s6_d5a_scripted_dispatch as *const u8,
    );
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "abi_s6_d5a_reifier",
        Linkage::Local,
        &expression(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan()),
        None,
    )
    .expect("ABI-S6 Mapping effect lowers");
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut scenario = scenario;
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut scenario as *mut u64).cast(),
        capability: 0,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("ABI-S6 reifier fixture runs");
    result.expect("fixture returns a scalar ExitCode payload")
}

extern "C" fn abi_s6_d5a_scripted_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    if operation != ken_host::HostOpV1::MappingAllocate as i64 {
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::MappingAllocate)
        .expect("native MappingAllocate layout");
    if request_size != i64::from(wire.request_size) {
        return -1;
    }
    let load = |offset: u32| unsafe {
        *(request.cast::<u8>().add(offset as usize).cast::<u64>())
    };
    if load(wire.request_offsets[0]) != 8 || load(wire.request_offsets[1]) != 0 {
        return -1;
    }
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    let store = |offset: u32, value: u64| unsafe {
        *(reply.cast::<u8>().add(offset as usize).cast::<u64>()) = value;
    };
    store(wire.reply_tag_offset, wire.reply_resource_error_tag);
    let scenario = unsafe { *host_context.cast::<u64>() };
    let kind_tag = |kind| wire.resource_kinds.iter().find(|(k, _)| *k == kind).unwrap().1;
    match scenario {
        ABI_S6_D5A_MAPPING_LIMIT => {
            store(wire.reply_detail_offset, wire.resource_error_mapping_limit);
        }
        ABI_S6_D5A_KIND_MISMATCH => {
            store(wire.reply_detail_offset, wire.resource_error_kind_mismatch);
            store(
                wire.reply_resource_error_expected_kind_offset,
                kind_tag(ken_host::ResourceKindV1::Mapping),
            );
            store(
                wire.reply_resource_error_actual_kind_offset,
                kind_tag(ken_host::ResourceKindV1::Buffer),
            );
        }
        code if code >= PX11_SCRIPTED_RELEASE_FAILED => {
            store(wire.reply_detail_offset, wire.resource_error_release_failed);
            store(wire.reply_resource_error_schema_offset, wire.resource_error_reply_schema);
            store(wire.reply_resource_error_kind_offset, code - PX11_SCRIPTED_RELEASE_FAILED);
            store(wire.reply_resource_error_identity_offset, 42);
            // Existing IOError wire known answer: NotFound.
            store(wire.reply_resource_error_io_offset, 0);
        }
        _ => return -1,
    }
    0
}

#[test]
fn abi_s6_d5a_mapping_limit_and_mapping_kind_reify_without_trapping() {
    assert_eq!(
        run_abi_s6_d5a_reifier_fixture(
            ABI_S6_D5A_MAPPING_LIMIT,
            abi_s6_mapping_limit_fixture,
        ),
        90
    );
    assert_eq!(
        run_abi_s6_d5a_reifier_fixture(
            ABI_S6_D5A_KIND_MISMATCH,
            abi_s6_mapping_kind_fixture,
        ),
        91
    );
}

fn abi_s6_mapping_view_sequence(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "ABI-S6 D5a mapping-view sequence default".to_string(),
    };
    let read = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::MappingReadView,
            capability: None,
            args: vec![
                RuntimeExpr::Var(1),
                RuntimeExpr::Value(RuntimeValue::Int(2.into())),
                RuntimeExpr::Value(RuntimeValue::Int(3.into())),
                RuntimeExpr::Var(1),
            ],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(82.into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(92.into()))),
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let write = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::MappingWriteView,
            capability: None,
            args: vec![
                RuntimeExpr::Var(0),
                RuntimeExpr::Value(RuntimeValue::Int(2.into())),
                RuntimeExpr::Value(RuntimeValue::Bytes(b"map".to_vec())),
                RuntimeExpr::Var(0),
            ],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(81.into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: read,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::MappingAllocate,
            capability: None,
            args: vec![
                RuntimeExpr::Value(RuntimeValue::Int(8.into())),
                RuntimeExpr::Construct {
                    constructor: "ctor:prelude::MappingProt::ReadWrite".to_string(),
                    args: Vec::new(),
                },
            ],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(80.into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: write,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

#[repr(C)]
struct AbiS6ViewFixture {
    call_index: u64,
    malformed: u64,
}

extern "C" fn abi_s6_d5a_view_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    let fixture = unsafe { &mut *host_context.cast_mut().cast::<AbiS6ViewFixture>() };
    let expected = match fixture.call_index {
        0 => ken_host::HostOpV1::MappingAllocate,
        1 => ken_host::HostOpV1::MappingWriteView,
        2 => ken_host::HostOpV1::MappingReadView,
        _ => return -1,
    };
    if operation != expected as i64 {
        fixture.malformed = 1;
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(expected).expect("native Mapping layout");
    if request_size != i64::from(wire.request_size) {
        fixture.malformed = 2;
        return -1;
    }
    let load = |offset: u32| unsafe {
        *(request.cast::<u8>().add(offset as usize).cast::<u64>())
    };
    let valid = match expected {
        ken_host::HostOpV1::MappingAllocate => {
            load(wire.request_offsets[0]) == 8 && load(wire.request_offsets[1]) == 1
        }
        ken_host::HostOpV1::MappingWriteView => {
            let pointer = load(wire.request_offsets[2]) as *const u8;
            let length = load(wire.request_offsets[3]) as usize;
            load(wire.request_offsets[0]) == 11
                && load(wire.request_offsets[1]) == 2
                && load(wire.request_offsets[4]) == 11
                && length == 3
                && unsafe { std::slice::from_raw_parts(pointer, length) } == b"map"
        }
        ken_host::HostOpV1::MappingReadView => {
            [
                load(wire.request_offsets[0]),
                load(wire.request_offsets[1]),
                load(wire.request_offsets[2]),
                load(wire.request_offsets[3]),
            ] == [11, 2, 3, 11]
        }
        _ => unreachable!(),
    };
    if !valid {
        fixture.malformed = 3;
        return -1;
    }
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    let store = |offset: u32, value: u64| unsafe {
        *(reply.cast::<u8>().add(offset as usize).cast::<u64>()) = value;
    };
    match expected {
        ken_host::HostOpV1::MappingAllocate => {
            store(wire.reply_tag_offset, wire.reply_resource_tag);
            store(wire.reply_detail_offset, 11);
        }
        ken_host::HostOpV1::MappingWriteView => {
            store(wire.reply_tag_offset, wire.reply_unit_tag);
        }
        ken_host::HostOpV1::MappingReadView => {
            store(wire.reply_tag_offset, wire.reply_bytes_tag);
            store(wire.reply_bytes_data_offset, b"map".as_ptr() as u64);
            store(wire.reply_bytes_len_offset, 3);
        }
        _ => unreachable!(),
    }
    fixture.call_index += 1;
    0
}

#[test]
fn abi_s6_d5a_all_anonymous_mapping_operations_lower_as_one_native_set() {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol(
        "ken_host_dispatch_v1",
        abi_s6_d5a_view_dispatch as *const u8,
    );
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "abi_s6_d5a_mapping_views",
        Linkage::Local,
        &abi_s6_mapping_view_sequence(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan()),
        None,
    )
    .expect("the atomic anonymous Mapping operation set lowers");
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut fixture = AbiS6ViewFixture {
        call_index: 0,
        malformed: 0,
    };
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut fixture as *mut AbiS6ViewFixture).cast(),
        capability: 0,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("the mapping operation sequence runs");
    assert_eq!(result, Some(92));
    assert_eq!(fixture.call_index, 3);
    assert_eq!(fixture.malformed, 0);
}

fn px8_dynamic_read_residual_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "dynamic read residual fixture default".to_string(),
    };
    let allocate = || RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::BufferAllocate,
        capability: None,
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
    };
    let read = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::FsReadAt,
        capability: None,
        args: vec![
            RuntimeExpr::Var(1),
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
            RuntimeExpr::Var(0),
            RuntimeExpr::Value(RuntimeValue::Int((7).into())),
            RuntimeExpr::Value(RuntimeValue::Int((4).into())),
        ],
    };
    let crossed_read = host_result_closure_match(read);
    let second = RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(
                    symbols,
                    RuntimeExpr::Value(RuntimeValue::Int((81).into())),
                ),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: crossed_read,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let body = RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(
                    symbols,
                    RuntimeExpr::Value(RuntimeValue::Int((80).into())),
                ),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: second,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: Vec::new(),
            body: Box::new(body),
        }),
        args: Vec::new(),
    }
}

/// Durable invariant. MEASURED: a valid `FsReadAt` host reply reaches the real
/// read-progress producer, whose test mutation changes only its discriminator
/// from the valid 0/1 domain to 2 before the HostResult crosses its generated
/// call; the production dynamic-constructor emitter returns the signed token for
/// the same plan's catalog identity. CLAIMED: `emit_carrier_dynamic_constructor`
/// no longer exposes its residual as bare `-3`, and `call_declared_unit_target`
/// forwards the token unchanged. THE GAP: the mutation changes the production
/// producer rather than injecting a post-validation `DynamicConstructorV1`;
/// linked-boundary tests separately pin catalog resolution and refusal.
#[test]
fn dynamic_host_result_residual_carries_the_planner_trap_identity() {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
        }
    }

    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let expression = px8_dynamic_read_residual_fixture(&symbols);
    let plan = plan_static_transition_graph_with_symbols(
        &expression,
        &BTreeMap::new(),
        &symbols,
        AbiRootIngress::Process,
        true,
    )
    .expect("the production host-effect fixture plans");
    let identity = plan
        .trap_identity(&malformed_dynamic_constructor_trap())
        .expect("the dynamic residual belongs to the plan's existing catalog")
        .abi_word();
    let expected = -((identity
        << crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT)
        | crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG);

    let (baseline, baseline_fixture) =
        run_px8n_arm_fixture(PX8N_SHORT_READ, px8_dynamic_read_residual_fixture);
    assert_eq!(baseline_fixture.malformed_request, 0, "baseline request shape");
    assert_eq!(baseline_fixture.call_index, 3, "baseline host dispatches");
    assert_eq!(baseline, 0, "the valid 0/1 producer domain reaches success");

    set_effect_seat_dispatch_mutation(
        EffectSeatDispatchMutation::ForceReadProgressOutsideAlternatives,
    );
    let _reset = Reset;
    let (actual, fixture) = run_px8n_arm_fixture(
        PX8N_SHORT_READ,
        px8_dynamic_read_residual_fixture,
    );
    assert_eq!(fixture.malformed_request, 0, "production request shape");
    assert_eq!(fixture.call_index, 3, "three real host dispatches");
    assert_eq!(actual, expected);
    assert_ne!(actual, MALFORMED_DYNAMIC_CONSTRUCTOR_STATUS);
}

/// The native-tested host operations this Cranelift lowering represents,
/// read from the closed host inventory. Since PX11 Inc2 every operation is
/// NativeTested, so none lacks a native seat contract.
/// Native F rows and ResourceStreamWrite tests, not this set, prove execution.
fn native_tested_host_operations() -> BTreeSet<ken_host::HostOpV1> {
    ken_host::HostOpV1::ALL
        .into_iter()
        .filter(|operation| {
            operation.availability() == ken_host::HostOpAvailabilityV1::NativeTested
        })
        .collect()
}

/// Promise class: durable invariant. The live emitter population agrees
/// with native availability, and an empty offset list agrees with the
/// catalog's zero request arity. The offset mutations check layout validation,
/// not execution of each operation.
#[test]
fn live_effect_emitter_inventory_and_generated_layout_mutations_are_closed() {
    assert_eq!(
        CRANELIFT_HOST_EFFECT_CONSUMERS_V1.into_iter().collect::<BTreeSet<_>>(),
        native_tested_host_operations()
    );
    for operation in CRANELIFT_HOST_EFFECT_CONSUMERS_V1 {
        let layout = ken_host::host_effect_wire_layout_v1(operation).unwrap();
        assert_eq!(
            ken_host::verify_host_effect_wire_layout_v1(operation, &layout),
            Ok(())
        );
        let mut mutations = Vec::new();
        let mut changed = layout.clone();
        changed.request_size ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.request_align_shift ^= 1;
        mutations.push(changed);
        let request_arity = ken_host::HOST_EFFECT_ABI_V1_CATALOG
            .iter()
            .find(|row| row.1 == operation as u16)
            .expect("live operation is catalogued")
            .4;
        assert_eq!(
            layout.request_offsets.is_empty(),
            request_arity == 0,
            "{operation:?}: request offsets are empty exactly for zero request arity"
        );
        if !layout.request_offsets.is_empty() {
            let mut changed = layout.clone();
            changed.request_offsets[0] ^= 1;
            mutations.push(changed);
        }
        let mut changed = layout.clone();
        changed.reply_size ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_tag_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_error_tag ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_tag ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_schema_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_kind_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_identity_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_io_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_required_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_resource_error_held_offset ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.resource_error_closed ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.resource_error_malformed ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.resource_error_right_not_held ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.resource_error_release_failed ^= 1;
        mutations.push(changed);
        for index in 0..layout.resource_kinds.len() {
            let mut changed = layout.clone();
            changed.resource_kinds[index].1 ^= 1;
            mutations.push(changed);
        }
        let mut changed = layout.clone();
        changed.resource_error_reply_schema ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_unit_tag ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_bool_tag ^= 1;
        mutations.push(changed);
        let mut changed = layout.clone();
        changed.reply_bytes_tag ^= 1;
        mutations.push(changed);
        for mutation in mutations {
            assert!(ken_host::verify_host_effect_wire_layout_v1(operation, &mutation).is_err());
        }
    }
}
#[cfg(test)]
#[derive(Clone, Copy)]
enum BoundedNatFixtureObservation {
    OrdinaryCount,
    OrdinaryRemaining,
    ComputationalCount,
    RawRemainingScalar,
}

#[test]
fn direct_host_result_closure_match_keeps_established_dynamic_lane() {
    emit_process_entrypoint_object_with_cranelift(
        &host_result_closure_match(console_write_effect()),
        "ken_px7o_direct_host_result_closure_match",
    )
    .expect("direct HostResult remains owned by ordinary dynamic matching");
}
#[test]
fn call_returned_host_result_keeps_established_dynamic_lane() {
    let effect_call = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["ignored".to_string()],
            body: Box::new(console_write_effect()),
        }),
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((0).into()))],
    };

    emit_process_entrypoint_object_with_cranelift(
        &host_result_closure_match(effect_call),
        "ken_px7o_call_returned_host_result_closure_match",
    )
    .expect("call-returned HostResult remains owned by ordinary dynamic matching");
}
#[test]
fn match_selected_call_returned_host_result_keeps_established_dynamic_lane() {
    let effect_call = RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["ignored".to_string()],
            body: Box::new(RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Construct {
                    constructor: "ctor:prelude::Bool::True".to_string(),
                    args: Vec::new(),
                }),
                cases: ["ctor:prelude::Bool::True", "ctor:prelude::Bool::False"]
                    .into_iter()
                    .map(|constructor| RuntimeMatchCase {
                        constructor: constructor.to_string(),
                        binders: 0,
                        body: console_write_effect(),
                    })
                    .collect(),
                default: RuntimeTrap {
                    code: RuntimeTrapCode::PatternMatchFailure,
                    message: "static Bool default".to_string(),
                },
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            }),
        }),
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((0).into()))],
    };

    emit_process_entrypoint_object_with_cranelift(
        &host_result_closure_match(effect_call),
        "ken_px7o_match_selected_call_returned_host_result",
    )
    .expect("match-selected HostResult remains owned by ordinary dynamic matching");
    // ⭐ `D7` — the UNREACHED control lives here because this fixture is its
    // only witness in the suite: it plans four host-effect seats and reaches
    // two, because the occurrence carrying the other two sits in a body this
    // compilation never emits. Extracting the fixture to give the control its
    // own home would leave the witness and the assertion free to drift apart.
    //
    // MEASURED: the compile SUCCEEDS with a nonzero unreached count.
    //
    // CLAIMED: `P` is an authorization population, not an execution obligation
    // -- the same law the aggregate relation carries. This is the row that would
    // red if `image(claims) = P` were ever reimposed; whole-population equality
    // was written first and reddened exactly this test.
    //
    // THE GAP: it says nothing about a HALF-read occurrence, which is refused by
    // the group-local completeness equality and not by anything here.
    let closure = crate::cranelift_backend::lowering::units::last_effect_seat_closure()
        .expect("the seat ledger closed");
    assert!(
        closure.unreached > 0,
        "this fixture no longer witnesses an unreached planned seat, so the lawfulness of one \
         is untested: {closure:?}"
    );
    assert_eq!(
        closure.image + closure.unreached,
        closure.population,
        "the reported unreached count is not P minus the image: {closure:?}"
    );
}
#[test]
fn recursive_computational_host_result_keeps_established_dynamic_lane() {
    emit_process_entrypoint_object_with_cranelift(
        &host_result_closure_match(recursive_computational_result(console_write_effect())),
        "ken_px7o_recursive_computational_host_result",
    )
    .expect("recursive computational HostResult remains on ordinary dynamic matching");
}
#[test]
fn px8n_fs_write_at_arm_rejects_over_bound_reply_before_observation() {
    let (result, fixture) = run_px8n_write_arm_fixture(PX8N_OVER_BOUND_WRITE);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(
        result, -1,
        "Wrote 5 for an effective request of 4 rejects before a Nat is observable",
    );
}
#[test]
fn px8n_fs_read_at_arm_distinguishes_eof_and_short_read_some() {
    let (eof, fixture) = run_px8n_read_arm_fixture(PX8N_READ_EOF);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(eof, 10, "zero read constructs exact ReadEof");

    let (short, fixture) = run_px8n_read_arm_fixture(PX8N_SHORT_READ);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(
        short, 12,
        "ReadSome 1 of 4 carries the same structural Nat 1 in BufferSpan",
    );
}
#[test]
fn px8n_fs_read_at_arm_rejects_over_bound_span_before_observation() {
    let (result, fixture) = run_px8n_read_arm_fixture(PX8N_OVER_BOUND_READ);
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 3);
    assert_eq!(
        result, -1,
        "ReadSome 5 for an effective request of 4 rejects before a Nat is observable",
    );
}
#[test]
fn px8i_host_narrowing_rejects_negative_and_over_u64_before_dispatch() {
    let (negative, negative_fixture) =
        run_px8n_arm_fixture(PX8N_SHORT_WROTE, px8i_negative_narrow_fixture);
    assert_eq!(negative, 71);
    assert_eq!(negative_fixture.call_index, 0);

    let (oversize, oversize_fixture) =
        run_px8n_arm_fixture(PX8N_SHORT_WROTE, px8i_oversize_narrow_fixture);
    assert_eq!(oversize, 72);
    assert_eq!(oversize_fixture.call_index, 0);
}
#[test]
fn px8i_positioned_start_and_metadata_promote_u64_above_i64_max() {
    let (read, read_fixture) =
        run_px8n_arm_fixture(PX8I_BIG_READ_START, px8i_big_read_start_fixture);
    assert_eq!(read_fixture.malformed_request, 0);
    assert_eq!(read_fixture.call_index, 3);
    assert_eq!(
        read, 13,
        "ReadAt keeps the narrowed start through validation"
    );

    let (write, write_fixture) =
        run_px8n_arm_fixture(PX8I_WRAPPING_WRITE_START, px8i_wrapping_write_start_fixture);
    assert_eq!(write_fixture.malformed_request, 0);
    assert_eq!(write_fixture.call_index, 3);
    assert_eq!(
        write, -1,
        "WriteAt validates progress against the narrowed start and rejects wrap"
    );

    let (metadata, metadata_fixture) =
        run_px8n_arm_fixture(PX8I_METADATA_BIG, px8i_metadata_big_fixture);
    assert_eq!(metadata_fixture.malformed_request, 0);
    assert_eq!(metadata_fixture.call_index, 2);
    assert_eq!(
        metadata, 14,
        "metadata detail is promoted to canonical Big rather than a negative Small"
    );
}
#[test]
fn unsupported_effect_is_distinct_from_backend_failure() {
    let example = RuntimeExample {
        name: "unsupported-effect".to_string(),
        checked_core_shape: "diagnostic label only".to_string(),
        ir: RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "Console".to_string(),
            operation: ken_host::HostOpV1::ConsoleRead,
            capability: None,
            args: vec![],
        },
        observation: RuntimeObservation::Trapped(RuntimeTrap {
            code: RuntimeTrapCode::UnsupportedErasure,
            message: "unsupported".to_string(),
        }),
    };

    let err = run_example_with_seed_observation(&example, &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()))
        .expect_err("effect must reject");

    assert!(matches!(
        err,
        CraneliftBackendError::Unsupported(UnsupportedLowering {
            construct: "Effect",
            ..
        })
    ));
}
fn px8i_negative_narrow_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8i_invalid_allocate(
        symbols,
        RuntimeExpr::Value(RuntimeValue::Int((-1).into())),
        71,
    )
}
fn px8i_oversize_narrow_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8i_invalid_allocate(symbols, big(crate::Sign::NonNegative, &[0, 1]), 72)
}
fn px8i_wrapping_write_start_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8n_write_arm_fixture_with_start(symbols, big(crate::Sign::NonNegative, &[u64::MAX - 1]))
}
fn px8i_big_read_start_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8n_read_arm_fixture_with_start(
        symbols,
        big(crate::Sign::NonNegative, &[PX8I_BIG_U64]),
        true,
    )
}

fn px8_resource_error_projection_fixture(
    symbols: &crate::NativeProcessSymbols,
    error_constructor: &str,
    code: i64,
) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX8-ERRID-ALLOC checked projection default".to_string(),
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: error_constructor.to_string(),
                        binders: 0,
                        body: px8n_failure(
                            symbols,
                            RuntimeExpr::Value(RuntimeValue::Int(code.into())),
                        ),
                    }],
                    default: trap(),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((99).into()))),
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

fn px8_invalid_offset_projection_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8_resource_error_projection_fixture(symbols, &symbols.resource_invalid_offset, 76)
}

fn px8_buffer_limit_projection_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8_resource_error_projection_fixture(symbols, &symbols.resource_buffer_limit, 75)
}

fn px8_invalid_bounds_projection_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8_resource_error_projection_fixture(symbols, &symbols.resource_invalid_bounds, 77)
}

fn px8_no_progress_projection_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8_resource_error_projection_fixture(symbols, &symbols.resource_no_progress, 78)
}

fn px8_allocation_failed_projection_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8_resource_error_projection_fixture(symbols, &symbols.resource_allocation_failed, 79)
}

fn px9_resource_origin_revoked_projection_fixture(
    symbols: &crate::NativeProcessSymbols,
) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX9-INC2B ResourceHostIO Revoked projection default".to_string(),
    };
    let metadata = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::FsHandleMetadata,
            capability: None,
            args: vec![RuntimeExpr::Var(0)],
        }),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.result_err.clone(),
            binders: 1,
            body: RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![crate::RuntimeMatchCase {
                    constructor: symbols.resource_host_io.clone(),
                    binders: 1,
                    body: RuntimeExpr::Match {
                        scrutinee: Box::new(RuntimeExpr::Var(0)),
                        cases: vec![crate::RuntimeMatchCase {
                            constructor: symbols.io_errors[11].clone(),
                            binders: 0,
                            body: px8n_failure(
                                symbols,
                                RuntimeExpr::Value(RuntimeValue::Int((80).into())),
                            ),
                        }],
                        default: trap(),
                        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                    },
                }],
                default: trap(),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
        }),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.result_ok.clone(),
            binders: 1,
            body: metadata,
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

const WIDE_METADATA_EDGE: u64 = 1 << 55;

#[derive(Clone, Copy, Debug)]
enum WideMetadataField {
    Inode,
    Size,
}

fn wide_metadata_handle_expr(
    symbols: &crate::NativeProcessSymbols,
    field: WideMetadataField,
    crossing: bool,
) -> RuntimeExpr {
    use crate::RuntimeMatchCase;
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "wide metadata handle fixture default".to_owned(),
    };
    let int = |n: i64| RuntimeExpr::Value(RuntimeValue::Int(n.into()));
    let status = |n| px8n_failure(symbols, int(n));
    let check = || RuntimeExpr::If {
        scrutinee: Box::new(total_primitive(
            "eq_int",
            vec![RuntimeExpr::Var(0), int(WIDE_METADATA_EDGE as i64)],
        )),
        then_expr: Box::new(RuntimeExpr::Construct {
            constructor: symbols.exit_success.clone(),
            args: vec![],
        }),
        else_expr: Box::new(status(32)),
    };
    let read_field = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![RuntimeMatchCase {
            constructor: symbols.file_metadata.clone(),
            binders: 17,
            body: match field {
                WideMetadataField::Size => check(),
                WideMetadataField::Inode => RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(6)),
                    cases: vec![
                        RuntimeMatchCase { constructor: symbols.option_some.clone(), binders: 1, body: check() },
                        RuntimeMatchCase { constructor: symbols.option_none.clone(), binders: 0, body: status(98) },
                    ],
                    default: trap(),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let handle_result = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_owned(),
        operation: ken_host::HostOpV1::FsHandleMetadata,
        capability: None,
        args: vec![RuntimeExpr::Var(0)],
    };
    let consume = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![
            RuntimeMatchCase { constructor: symbols.result_ok.clone(), binders: 1, body: read_field },
            RuntimeMatchCase { constructor: symbols.result_err.clone(), binders: 1, body: status(97) },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let observe = if crossing {
        RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: vec![],
                params: vec!["metadata_result".to_owned()],
                body: Box::new(consume),
            }),
            args: vec![handle_result],
        }
    } else {
        RuntimeExpr::Let { value: Box::new(handle_result), body: Box::new(consume) }
    };
    let allocate = |body| RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_owned(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![int(8)],
        }),
        cases: vec![RuntimeMatchCase {
            constructor: symbols.result_ok.clone(),
            binders: 1,
            body,
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    allocate(observe)
}

fn check_jit_wide_metadata(field: WideMetadataField, value: u64, crossing: bool) {
    let mut metadata = ken_host::FileMetadataV1::without_optional_fields(
        if matches!(field, WideMetadataField::Size) { value } else { 19 },
        ken_host::FsNodeKindV1::File,
        2,
        3,
    );
    if matches!(field, WideMetadataField::Inode) {
        metadata.inode = Some(value);
    }
    let (status, fixture) = run_px8n_arm_fixture_with_metadata(
        PX8I_METADATA_BIG,
        Some(ken_host::file_metadata_reply_record_v1(&metadata)),
        |symbols| wide_metadata_handle_expr(symbols, field, crossing),
    );
    assert_eq!(fixture.malformed_request, 0);
    assert_eq!(fixture.call_index, 2);
    let expected = if value == WIDE_METADATA_EDGE { 0 } else { 32 };
    assert_eq!(status, expected, "{field:?}={value}, crossing={crossing}");
}

// Durable decode pins. These single-unit fixtures read the wire fields but do
// not reach a carried Int consumer: a D1-site revert leaves them green.
#[test]
fn jit_handle_metadata_inode_wide() {
    check_jit_wide_metadata(WideMetadataField::Inode, WIDE_METADATA_EDGE, false);
}

#[test]
fn jit_handle_metadata_inode_immediate() {
    check_jit_wide_metadata(WideMetadataField::Inode, WIDE_METADATA_EDGE - 1, false);
}

#[test]
fn jit_handle_metadata_size_wide_decode() {
    check_jit_wide_metadata(WideMetadataField::Size, WIDE_METADATA_EDGE, false);
}

#[test]
fn jit_handle_metadata_size_immediate_decode() {
    check_jit_wide_metadata(WideMetadataField::Size, WIDE_METADATA_EDGE - 1, false);
}

// Durable carrier-consumer pins. Size calibrates this lexical-closure seat
// against linked handle parity: the wide witness must fall to terminal -1
// with D1 reverted, while the immediate control remains 32. Inode varies only
// the projected field; its input matches the interpreter's reifier fixture.
#[test]
fn jit_crossed_metadata_size_wide() {
    check_jit_wide_metadata(WideMetadataField::Size, WIDE_METADATA_EDGE, true);
}

#[test]
fn jit_crossed_metadata_size_immediate() {
    check_jit_wide_metadata(WideMetadataField::Size, WIDE_METADATA_EDGE - 1, true);
}

#[test]
fn jit_crossed_metadata_inode_wide() {
    check_jit_wide_metadata(WideMetadataField::Inode, WIDE_METADATA_EDGE, true);
}

#[test]
fn jit_crossed_metadata_inode_immediate() {
    check_jit_wide_metadata(WideMetadataField::Inode, WIDE_METADATA_EDGE - 1, true);
}

fn px8i_metadata_big_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX8-I metadata result default".to_string(),
    };
    let metadata = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::FsHandleMetadata,
        capability: None,
        args: vec![RuntimeExpr::Var(0)],
    };
    let observe = RuntimeExpr::Match {
        scrutinee: Box::new(metadata),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((98).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.file_metadata.clone(),
                        binders: 17,
                        body: px8n_failure(
                            symbols,
                            RuntimeExpr::If {
                                scrutinee: Box::new(total_primitive(
                                    "eq_int",
                                    vec![
                                        RuntimeExpr::Var(0), // Size, the first bound field.
                                        big(crate::Sign::NonNegative, &[PX8I_BIG_U64]),
                                    ],
                                )),
                                then_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int(14.into()))),
                                else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int(99.into()))),
                            },
                        ),
                    }],
                    default: trap(),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((97).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: observe,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}
fn run_px8n_read_arm_fixture(scenario: u64) -> (i64, Px8nHostReplyFixture) {
    run_px8n_arm_fixture(scenario, px8n_read_arm_fixture)
}
fn px8i_invalid_allocate(
    symbols: &crate::NativeProcessSymbols,
    capacity: RuntimeExpr,
    code: i64,
) -> RuntimeExpr {
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![capacity],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.resource_invalid_bounds.clone(),
                        binders: 0,
                        body: px8n_failure(
                            symbols,
                            RuntimeExpr::Value(RuntimeValue::Int(code.into())),
                        ),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "PX8-I expected InvalidBounds".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(99.into()))),
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "PX8-I expected Result".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}
fn px8n_read_arm_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8n_read_arm_fixture_with_start(
        symbols,
        RuntimeExpr::Value(RuntimeValue::Int((7).into())),
        false,
    )
}
fn px8n_read_arm_fixture_with_start(
    symbols: &crate::NativeProcessSymbols,
    start: RuntimeExpr,
    observe_big_start: bool,
) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX8-N checked read result default".to_string(),
    };
    let allocate = || RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::BufferAllocate,
        capability: None,
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
    };
    let read = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::FsReadAt,
        capability: None,
        args: vec![
            RuntimeExpr::Var(1),
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
            RuntimeExpr::Var(0),
            start,
            RuntimeExpr::Value(RuntimeValue::Int((4).into())),
        ],
    };
    let exact = if observe_big_start {
        RuntimeExpr::If {
            scrutinee: Box::new(total_primitive(
                "eq_int",
                vec![
                    // PX8-SPAN-PROV: reply-start span field shifted +1 (origin is field 0).
                    RuntimeExpr::Var(2),
                    big(crate::Sign::NonNegative, &[PX8I_BIG_U64]),
                ],
            )),
            then_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((13).into()))),
            else_expr: Box::new(RuntimeExpr::Value(RuntimeValue::Int((99).into()))),
        }
    } else {
        RuntimeExpr::Value(RuntimeValue::Int((12).into()))
    };
    let read_some = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.private_buffer_span.clone(),
            // PX8-SPAN-PROV: span is now [origin, start, budget]; every span-field
            // reference shifts +1 (budget: Var(1) -> Var(2)).
            binders: 3,
            body: px8n_exact_nat(symbols, RuntimeExpr::Var(2), 1, exact),
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let read_some = px8n_failure(symbols, read_some);
    let progress = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.read_some.clone(),
                binders: 2,
                body: read_some,
            },
            crate::RuntimeMatchCase {
                constructor: symbols.read_eof.clone(),
                binders: 0,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((10).into()))),
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let read_result = RuntimeExpr::Match {
        scrutinee: Box::new(read),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((82).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: progress,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let second = RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((81).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: read_result,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((80).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: second,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

// ── RT-SPLIT slice 7, rule 8 finalization ─────────────────────────────────
// Residual facade test fixtures whose final-user LCA is this module. Facade
// file scope was a TRANSITIONAL zero-widening holding position, never final
// ownership (Architect `evt_h69xwchqqxmj`); slice 7 discharges it. Moved
// verbatim -- ordered item-level identity, no body edits.

#[cfg(test)]
#[repr(C)]
pub(super) struct BorrowedFixtureValue {
    pub(super) kind: u64,
    pub(super) tag: u64,
    pub(super) data: *const std::ffi::c_void,
    pub(super) len: usize,
}

#[cfg(test)]
#[repr(C)]
pub(super) struct RootIngressFixture {
    pub(super) process_input: *const BorrowedFixtureValue,
    pub(super) host_context: *mut std::ffi::c_void,
    pub(super) capability: u64,
}

#[cfg(test)]
#[repr(C)]
struct DirectHostContextFixture {
    opaque: [*mut std::ffi::c_void; 3],
}

// RT-SPLIT slice 5: shared test helpers whose final users span the
// lowering subject subtree AND the facade's residual artifact/api tests.
// Final-user LCA is the facade, so they sit at facade FILE SCOPE under
// item-level `#[cfg(test)]` -- ancestor-private, reachable by descendants
// with zero widening. A sibling `mod tests` could not be reached at all.
#[cfg(test)]
const PX8N_SHORT_WROTE: u64 = 0;

#[cfg(test)]
const PX8N_ZERO_WRITE: u64 = 1;

#[cfg(test)]
fn run_px8n_write_arm_fixture(scenario: u64) -> (i64, Px8nHostReplyFixture) {
    run_px8n_arm_fixture(scenario, px8n_write_arm_fixture)
}

#[cfg(test)]
#[repr(C)]
struct Px8nHostReplyFixture {
    scenario: u64,
    call_index: u64,
    malformed_request: u64,
    metadata: Option<ken_host::FileMetadataReplyV1>,
}

#[cfg(test)]
fn px8n_write_arm_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    px8n_write_arm_fixture_with_start(symbols, RuntimeExpr::Value(RuntimeValue::Int((7).into())))
}

#[cfg(test)]
fn run_px8n_arm_fixture(
    scenario: u64,
    expression: fn(&crate::NativeProcessSymbols) -> RuntimeExpr,
) -> (i64, Px8nHostReplyFixture) {
    run_px8n_arm_fixture_with_metadata(scenario, None, expression)
}

fn run_px8n_arm_fixture_with_metadata(
    scenario: u64,
    metadata: Option<ken_host::FileMetadataReplyV1>,
    expression: impl FnOnce(&crate::NativeProcessSymbols) -> RuntimeExpr,
) -> (i64, Px8nHostReplyFixture) {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol(
        "ken_host_dispatch_v1",
        px8n_scripted_host_dispatch as *const u8,
    );
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "px8n_fs_write_at",
        Linkage::Local,
        &expression(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan()),
        None,
    )
    .unwrap();
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut fixture = Px8nHostReplyFixture {
        scenario,
        call_index: 0,
        malformed_request: 0,
        metadata,
    };
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut fixture as *mut Px8nHostReplyFixture).cast(),
        capability: 0,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .unwrap();
    (result.unwrap(), fixture)
}

#[cfg(test)]
extern "C" fn px8n_scripted_host_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the direct context points to the live fixture for the duration
    // of the compiled call and is never retained by the dispatcher.
    let fixture = unsafe {
        &mut *(host_context
            .cast_mut()
            .cast::<Px8nHostReplyFixture>())
    };
    let expected = if fixture.call_index == 0
        || (fixture.call_index == 1
            && fixture.scenario != PX8I_METADATA_BIG
            && fixture.scenario & PX8_ERRPROJ_SCENARIO_MASK
                != ABI_REVOKE_D2_ERRPROJ_REVOKED)
    {
        ken_host::HostOpV1::BufferAllocate
    } else if fixture.scenario == PX8I_METADATA_BIG
        || fixture.scenario & PX8_ERRPROJ_SCENARIO_MASK == ABI_REVOKE_D2_ERRPROJ_REVOKED
    {
        ken_host::HostOpV1::FsHandleMetadata
    } else if fixture.scenario == PX8I_WRAPPING_WRITE_START {
        ken_host::HostOpV1::FsWriteAt
    } else if fixture.scenario >= PX8N_SHORT_READ {
        ken_host::HostOpV1::FsReadAt
    } else {
        ken_host::HostOpV1::FsWriteAt
    };
    if operation != expected as i64 {
        fixture.malformed_request = 1;
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(expected)
        .expect("PX8-N scripted operation has a generated wire layout");
    if request_size != i64::from(wire.request_size) {
        fixture.malformed_request = 2;
        return -1;
    }
    let load = |offset: u32| {
        // SAFETY: each offset is generated from the target-C layout for
        // this exact request record and the lowering supplied its size.
        unsafe { *(request.cast::<u8>().add(offset as usize).cast::<u64>()) }
    };
    if expected == ken_host::HostOpV1::BufferAllocate {
        if load(wire.request_offsets[0]) != 8 {
            fixture.malformed_request = 3;
            return -1;
        }
    } else if expected == ken_host::HostOpV1::FsHandleMetadata {
        if load(wire.request_offsets[0]) != 11 {
            fixture.malformed_request = 5;
            return -1;
        }
    } else if [
        load(wire.request_offsets[0]),
        load(wire.request_offsets[1]),
        load(wire.request_offsets[2]),
        load(wire.request_offsets[3]),
        load(wire.request_offsets[4]),
    ] != [
        11,
        22,
        0,
        match fixture.scenario {
            PX8I_BIG_READ_START => PX8I_BIG_U64,
            PX8I_WRAPPING_WRITE_START => u64::MAX - 1,
            _ => 7,
        },
        4,
    ] {
        fixture.malformed_request = 4;
        return -1;
    }
    // PX8-SPAN-PROV native ABI discriminator: FsWriteAt carries a 6th request
    // field (span_origin) beyond FsReadAt's five. It must marshal the distinct
    // origin operand (Var(1) = identity 11), not the target buffer (22). This
    // reddens if the lowering drops span_origin or target-substitutes it —
    // closing the seam a same-token own-write fixture leaves open.
    if expected == ken_host::HostOpV1::FsWriteAt && load(wire.request_offsets[5]) != 11 {
        fixture.malformed_request = 6;
        return -1;
    }
    // SAFETY: the reply pointer names the target-C-sized stack record
    // supplied by the compiled caller for this exact operation.
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    let store = |offset: u32, value: u64| {
        // SAFETY: generated offsets are aligned u64 fields within the
        // zeroed reply record above.
        unsafe {
            *(reply.cast::<u8>().add(offset as usize).cast::<u64>()) = value;
        }
    };
    if expected == ken_host::HostOpV1::BufferAllocate {
        let projected_error = match fixture.scenario & PX8_ERRPROJ_SCENARIO_MASK {
            PX8_ERRPROJ_BUFFER_LIMIT => Some(wire.resource_error_buffer_limit),
            PX8_ERRPROJ_INVALID_OFFSET => Some(wire.resource_error_invalid_offset),
            PX8_ERRPROJ_INVALID_BOUNDS => Some(wire.resource_error_invalid_bounds),
            PX8_ERRPROJ_NO_PROGRESS => Some(wire.resource_error_no_progress),
            PX8_ERRPROJ_ALLOCATION_FAILED => Some(wire.resource_error_allocation_failed),
            PX8_ERRPROJ_UNKNOWN_IDENTITY => Some(u64::MAX),
            _ => None,
        };
        if let Some(detail) = projected_error {
            store(wire.reply_tag_offset, wire.reply_resource_error_tag);
            store(wire.reply_detail_offset, detail);
            if fixture.scenario & PX8_ERRPROJ_NONZERO_PAYLOAD != 0 {
                store(wire.reply_resource_error_schema_offset, 1);
            }
        } else {
            store(wire.reply_tag_offset, wire.reply_resource_tag);
            store(
                wire.reply_detail_offset,
                if fixture.call_index == 0 { 11 } else { 22 },
            );
        }
    } else if expected == ken_host::HostOpV1::FsHandleMetadata {
        if fixture.scenario & PX8_ERRPROJ_SCENARIO_MASK == ABI_REVOKE_D2_ERRPROJ_REVOKED {
            store(wire.reply_tag_offset, wire.reply_error_tag);
            store(
                wire.reply_detail_offset,
                if fixture.scenario & PX8_ERRPROJ_NONZERO_PAYLOAD == 0 {
                    11
                } else {
                    10
                },
            );
        } else {
            let metadata = ken_host::file_metadata_reply_layout_v1()
                .expect("PX8-I scripted metadata has a generated reply layout");
            store(wire.reply_tag_offset, wire.reply_metadata_tag);
            if let Some(record) = fixture.metadata {
                store(metadata.present, record.present);
                store(metadata.size, record.size);
                store(metadata.kind, record.kind);
                store(metadata.device_major, record.device_major);
                store(metadata.device_minor, record.device_minor);
                for ((_, offset), value) in metadata.options[..3].iter().zip([
                    record.mode, record.links, record.inode,
                ]) {
                    store(*offset, value);
                }
                for ((_, offset), value) in metadata.options[3..].iter().zip([
                    record.modified, record.changed, record.accessed, record.born,
                ]) {
                    // SAFETY: generated layout locates the 16-byte option slot
                    // in the same caller-owned reply as the scalar fields.
                    unsafe {
                        std::ptr::copy_nonoverlapping(
                            value.as_ptr(), reply.cast::<u8>().add(*offset as usize), value.len(),
                        );
                    }
                }
            } else {
                store(metadata.size, PX8I_BIG_U64);
            }
        }
    } else {
        // BUDGET-EFF: every scripted FsReadAt/FsWriteAt scenario here uses
        // the uniform, unclamped request length 4 (validated above at
        // `request_offsets[4]`) — this scripted host never exercises a
        // buffer-capacity clamp, so the effective request equals the raw
        // one. Without this the reply's `effective_request` field stays at
        // the write_bytes zero-fill above and every reply with a nonzero
        // transferred count fails the new `count <= effective_request`
        // bound this WP added.
        store(wire.reply_effective_request_offset, 4);
        match fixture.scenario {
            PX8N_SHORT_WROTE | PX8I_WRAPPING_WRITE_START => {
                store(wire.reply_tag_offset, wire.reply_write_progress_tag);
                store(wire.reply_detail_offset, 1);
            }
            PX8N_ZERO_WRITE => {
                store(wire.reply_tag_offset, wire.reply_resource_error_tag);
                store(wire.reply_detail_offset, wire.resource_error_no_progress);
            }
            PX8N_OVER_BOUND_WRITE => {
                store(wire.reply_tag_offset, wire.reply_write_progress_tag);
                store(wire.reply_detail_offset, 5);
            }
            PX8N_SHORT_READ => {
                store(wire.reply_tag_offset, wire.reply_read_progress_tag);
                store(wire.reply_detail_offset, 1);
                store(wire.reply_bytes_len_offset, 7);
            }
            PX8N_READ_EOF => {
                store(wire.reply_tag_offset, wire.reply_read_progress_tag);
            }
            PX8N_OVER_BOUND_READ => {
                store(wire.reply_tag_offset, wire.reply_read_progress_tag);
                store(wire.reply_detail_offset, 5);
                store(wire.reply_bytes_len_offset, 7);
            }
            PX8I_BIG_READ_START => {
                store(wire.reply_tag_offset, wire.reply_read_progress_tag);
                store(wire.reply_detail_offset, 1);
                store(wire.reply_bytes_len_offset, PX8I_BIG_U64);
            }
            _ => return -1,
        }
    }
    fixture.call_index += 1;
    0
}

#[cfg(test)]
fn px8n_write_arm_fixture_with_start(
    symbols: &crate::NativeProcessSymbols,
    start: RuntimeExpr,
) -> RuntimeExpr {
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "PX8-N checked result default".to_string(),
    };
    let allocate = || RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::BufferAllocate,
        capability: None,
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
    };
    let write = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::FsWriteAt,
        capability: None,
        args: vec![
            RuntimeExpr::Var(1),
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
            RuntimeExpr::Var(0),
            start,
            RuntimeExpr::Value(RuntimeValue::Int((4).into())),
            // PX8-SPAN-PROV native ABI discriminator: span_origin is a *distinct*
            // resource operand (Var(1), erased identity 11) from the target
            // buffer (Var(0), identity 22), so the scripted host below verifies
            // the 6th FsWriteAt request field carries the distinct origin token,
            // not the target. A native lowering/ABI bug that dropped or
            // target-substituted span_origin sends 22 to request_offsets[5] and
            // is caught. (The scripted host returns Wrote regardless of
            // provenance — it validates the marshalled request, not the check.)
            RuntimeExpr::Var(1),
        ],
    };
    let transfer_observation = px8n_exact_nat(
        symbols,
        RuntimeExpr::Var(0),
        0,
        px8n_exact_nat(
            symbols,
            RuntimeExpr::Var(1),
            3,
            RuntimeExpr::Value(RuntimeValue::Int((3).into())),
        ),
    );
    let success = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.wrote.clone(),
            binders: 1,
            body: RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Var(0)),
                cases: vec![crate::RuntimeMatchCase {
                    constructor: symbols.private_transfer_count.clone(),
                    binders: 2,
                    body: px8n_failure(symbols, transfer_observation),
                }],
                default: trap(),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            },
        }],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let error = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Var(0)),
        cases: vec![crate::RuntimeMatchCase {
            constructor: symbols.resource_no_progress.clone(),
            binders: 0,
            body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((70).into()))),
        }],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "PX8-N expected exact NoProgress".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let write_result = RuntimeExpr::Match {
        scrutinee: Box::new(write),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: error,
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: success,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    let second = RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((81).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: write_result,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int((80).into()))),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: second,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

#[cfg(test)]
const PX8N_SHORT_READ: u64 = 3;

#[cfg(test)]
const PX8I_METADATA_BIG: u64 = 6;

#[cfg(test)]
const PX8I_WRAPPING_WRITE_START: u64 = 8;

#[cfg(test)]
const PX8I_BIG_U64: u64 = i64::MAX as u64 + 97;

#[cfg(test)]
fn px8n_exact_nat(
    symbols: &crate::NativeProcessSymbols,
    nat: RuntimeExpr,
    depth: usize,
    exact: RuntimeExpr,
) -> RuntimeExpr {
    let mismatch = RuntimeExpr::Value(RuntimeValue::Int((99).into()));
    let cases = if depth == 0 {
        vec![
            crate::RuntimeMatchCase {
                constructor: symbols.nat_zero.clone(),
                binders: 0,
                body: exact,
            },
            crate::RuntimeMatchCase {
                constructor: symbols.nat_suc.clone(),
                binders: 1,
                body: mismatch,
            },
        ]
    } else {
        vec![
            crate::RuntimeMatchCase {
                constructor: symbols.nat_zero.clone(),
                binders: 0,
                body: mismatch,
            },
            crate::RuntimeMatchCase {
                constructor: symbols.nat_suc.clone(),
                binders: 1,
                body: px8n_exact_nat(symbols, RuntimeExpr::Var(0), depth - 1, exact),
            },
        ]
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(nat),
        cases,
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: format!("PX8-N expected exact structural Nat depth {depth}"),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

#[cfg(test)]
fn px8n_failure(symbols: &crate::NativeProcessSymbols, code: RuntimeExpr) -> RuntimeExpr {
    RuntimeExpr::Construct {
        constructor: symbols.exit_failure.clone(),
        args: vec![code],
    }
}

#[cfg(test)]
const PX8N_OVER_BOUND_WRITE: u64 = 2;

#[cfg(test)]
const PX8N_READ_EOF: u64 = 4;

#[cfg(test)]
const PX8N_OVER_BOUND_READ: u64 = 5;

#[cfg(test)]
const PX8I_BIG_READ_START: u64 = 7;

#[cfg(test)]
const PX8_ERRPROJ_BUFFER_LIMIT: u64 = 13;

#[cfg(test)]
const PX8_ERRPROJ_INVALID_OFFSET: u64 = 9;

#[cfg(test)]
const PX8_ERRPROJ_INVALID_BOUNDS: u64 = 10;

#[cfg(test)]
const PX8_ERRPROJ_NO_PROGRESS: u64 = 11;

#[cfg(test)]
const PX8_ERRPROJ_ALLOCATION_FAILED: u64 = 12;

#[cfg(test)]
const PX8_ERRPROJ_UNKNOWN_IDENTITY: u64 = 14;
/// ABI-REVOKE-D2 distinct resource-authority withdrawal identity.
const ABI_REVOKE_D2_ERRPROJ_REVOKED: u64 = 15;

#[cfg(test)]
const PX8_ERRPROJ_SCENARIO_MASK: u64 = 0xff;

#[cfg(test)]
const PX8_ERRPROJ_NONZERO_PAYLOAD: u64 = 1 << 8;

/// `RT-DECL-CLOSURE-PORT` `D7` — a REACHING fixture: drive a non-`Unit` fixed
/// synthesized role through the ORDINARY aggregate allocation arm.
///
/// This is not a new semantic route. It is the `FsWriteAt` analogue of the
/// existing `host_result_closure_match` carrier fixtures, which reach the arm
/// with `ConsoleWrite` — whose success value is `Unit`, and which is why the
/// whole measured population of that arm was three `Unit` events.
///
/// `FsWriteAt`'s success value is `Wrote(PrivateTransferCount(nat, nat))`, so
/// the same shape drives a nested non-`Unit` fixed role instead.
///
/// **Why the closure call is load-bearing:** matching a host result directly
/// keeps it specialized and it never crosses into the carrier. Passing it as a
/// call argument forces it across a generated-unit boundary, so it is CARRIED —
/// and `emit_carrier_transfer`'s `HostResult` arm then transfers its `ok`
/// value, which is the `Lowered::Constructor` allocation this row exists to
/// reach.
#[cfg(test)]
fn d7_fs_write_at_carrier_fixture(symbols: &crate::NativeProcessSymbols) -> RuntimeExpr {
    let exit_success = || RuntimeExpr::Construct {
        constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
        args: Vec::new(),
    };
    let trap = || RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "D7 reaching fixture default".to_string(),
    };
    let allocate = || RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::BufferAllocate,
        capability: None,
        args: vec![RuntimeExpr::Value(RuntimeValue::Int((8).into()))],
    };
    // Same operand shape as the established `FsWriteAt` fixture: a span-origin
    // resource distinct from the target buffer.
    let write = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation: ken_host::HostOpV1::FsWriteAt,
        capability: None,
        args: vec![
            RuntimeExpr::Var(1),
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
            RuntimeExpr::Var(0),
            RuntimeExpr::Value(RuntimeValue::Int((0).into())),
            RuntimeExpr::Value(RuntimeValue::Int((4).into())),
            RuntimeExpr::Var(1),
        ],
    };
    let bind = |body: RuntimeExpr| RuntimeExpr::Match {
        scrutinee: Box::new(allocate()),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: exit_success(),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body,
            },
        ],
        default: trap(),
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    bind(bind(host_result_closure_match(write)))
}

/// MEASURED: this fixture compiles, and its compile consults the planner's
/// aggregate record for the `Wrote` role at the ordinary allocation arm.
///
/// CLAIMED: a non-`Unit` fixed synthesized role actually reaches that arm, so
/// the arm's coverage is no longer the three `Unit` events I measured.
///
/// THE GAP: greenness alone does not prove reachability — a fixture that never
/// reached the arm would also compile. The reachability proof is the MUTATION:
/// withdrawing the `Wrote` schema from `synthesized_aggregate_recipe` must
/// redden **this** row. That is recorded in the commit rather than asserted
/// here, because a test cannot withdraw its own production schema.
#[test]
fn d7_non_unit_fixed_role_reaches_ordinary_aggregate_allocation() {
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    emit_process_entrypoint_object_with_cranelift(
        &d7_fs_write_at_carrier_fixture(&symbols),
        "ken_d7_non_unit_fixed_role_ordinary_allocation",
    )
    .expect("the FsWriteAt carrier fixture compiles and reaches the aggregate arm");
}

/// **`RT-DECL-CLOSURE-PORT` `D7` — the seat contract is total over the admitted
/// set, and it is derived from the operation and the slot alone.**
///
/// This is a static table check, not an execution case. Every native-tested
/// operation needs a Cranelift seat.
///
/// MEASURED: for each native-tested operation the ordinals with a contract
/// are exactly `0..n`; ClockWallNow alone is zero-arity, other native-tested
/// operations have `n >= 1`, and capability slots occur exactly in the
/// listed FS-path, ProcessPlanOpen, ProcessChangeNiceness, socket acquisition,
/// and ResolveName operations. A represented-unavailable operation has no seat contract.
///
/// CLAIMED: no native-tested operation is missing a seat contract.
/// THE GAP: the ledger's per-body occurrence completeness law, not this
/// inventory, checks whether `n` matches the arity an emitter actually reads.
#[test]
fn every_native_tested_host_operation_has_a_gapless_seat_contract_derived_from_its_key() {
    // The NativeTested set comes from `ken_host`, not this backend.
    assert_eq!(
        CRANELIFT_HOST_EFFECT_CONSUMERS_V1.into_iter().collect::<BTreeSet<_>>(),
        native_tested_host_operations()
    );
    let capability_bearing = [
        ken_host::HostOpV1::FsReadFile,
        ken_host::HostOpV1::FsWriteFile,
        ken_host::HostOpV1::FsAppendFile,
        ken_host::HostOpV1::FsMetadata,
        ken_host::HostOpV1::FsOpenDirectory,
        ken_host::HostOpV1::FsReadLink,
        ken_host::HostOpV1::FsCreateDirectory,
        ken_host::HostOpV1::FsRemoveFile,
        ken_host::HostOpV1::FsRemoveDirectory,
        ken_host::HostOpV1::FsRename,
        ken_host::HostOpV1::FsCreateSymbolicLink,
        ken_host::HostOpV1::FsCreateHardLink,
        ken_host::HostOpV1::FsSetTimes,
        ken_host::HostOpV1::FsChangeOwner,
        ken_host::HostOpV1::FsEnterDirectory,
        ken_host::HostOpV1::FsChangeMode,
        ken_host::HostOpV1::FsOpen,
        ken_host::HostOpV1::ProcessPlanOpen,
        ken_host::HostOpV1::ProcessChangeNiceness,
        ken_host::HostOpV1::NetListen,
        ken_host::HostOpV1::NetConnect,
        ken_host::HostOpV1::NetListenReusable,
        ken_host::HostOpV1::NetDatagramBind,
        ken_host::HostOpV1::ResolveName,
    ];
    assert_eq!(
        host_effect_seat_contract_of(
            ken_host::HostOpV1::ConsoleRead,
            EffectSeatSlot::Argument(0),
        )
        .map(|(operation, need, _)| (operation, need)),
        Some((
            EffectSeatOperation::SelectClosedTag,
            EffectSeatNeed::ConstructorTag,
        )),
        "ConsoleRead.stream is the closed Stream tag seat"
    );
    assert_eq!(
        host_effect_seat_contract_of(
            ken_host::HostOpV1::ConsoleRead,
            EffectSeatSlot::Argument(1),
        )
        .map(|(operation, need, _)| (operation, need)),
        Some((
            EffectSeatOperation::NarrowExactInt,
            EffectSeatNeed::ExactIntU64,
        )),
        "ConsoleRead.limit is the bounded host-width Int seat"
    );
    for operation in [
        ken_host::HostOpV1::FsAppendFile,
        ken_host::HostOpV1::FsRename,
        ken_host::HostOpV1::FsCreateSymbolicLink,
        ken_host::HostOpV1::FsCreateHardLink,
    ] {
        for (slot, expected) in [
            (
                EffectSeatSlot::Capability,
                (
                    EffectSeatOperation::ObserveCapabilityToken,
                    EffectSeatNeed::CapabilityTokenScalar,
                ),
            ),
            (
                EffectSeatSlot::Argument(0),
                (
                    EffectSeatOperation::ProjectBytesSpan,
                    EffectSeatNeed::BytesPointerLength,
                ),
            ),
            (
                EffectSeatSlot::Argument(1),
                (
                    EffectSeatOperation::ProjectBytesSpan,
                    EffectSeatNeed::BytesPointerLength,
                ),
            ),
        ] {
            assert_eq!(
                host_effect_seat_contract_of(operation, slot)
                    .map(|(semantic, need, _)| (semantic, need)),
                Some(expected),
                "{operation:?} has its exact capability/two-bytes seat contract"
            );
        }
    }
    for (slot, expected) in [
        (
            EffectSeatSlot::Capability,
            (
                EffectSeatOperation::ObserveCapabilityToken,
                EffectSeatNeed::CapabilityTokenScalar,
            ),
        ),
        (
            EffectSeatSlot::Argument(0),
            (
                EffectSeatOperation::ProjectBytesSpan,
                EffectSeatNeed::BytesPointerLength,
            ),
        ),
    ] {
        assert_eq!(
            host_effect_seat_contract_of(ken_host::HostOpV1::FsMetadata, slot)
                .map(|(operation, need, _)| (operation, need)),
            Some(expected),
            "FsMetadata has its exact capability/path seat contract"
        );
    }
    for operation in CRANELIFT_HOST_EFFECT_CONSUMERS_V1 {
        assert_eq!(
            host_effect_seat_contract_of(operation, EffectSeatSlot::Capability).is_some(),
            capability_bearing.contains(&operation),
            "{operation:?} capability seat"
        );
        // Search well past any real arity, so a contract stranded beyond a hole
        // is found rather than assumed absent.
        let carried = (0..16u32)
            .filter(|ordinal| {
                host_effect_seat_contract_of(operation, EffectSeatSlot::Argument(*ordinal))
                    .is_some()
            })
            .collect::<Vec<_>>();
        let arity = ken_host::HOST_EFFECT_ABI_V1_CATALOG
            .iter()
            .find(|row| row.1 == operation as u16)
            .expect("catalogued consumer")
            .4;
        assert_eq!(carried.is_empty(), arity == 0, "{operation:?} zero-arity seat rule");
        assert_eq!(
            carried,
            (0..carried.len() as u32).collect::<Vec<_>>(),
            "{operation:?} argument seats are not a gapless 0..n range"
        );
    }
    // Check each currently unavailable operation, not a snapshot of the roster.
    for operation in ken_host::HostOpV1::ALL.into_iter().filter(|op|
        op.availability() == ken_host::HostOpAvailabilityV1::RepresentedUnavailable
    ) {
        assert!(
            !CRANELIFT_HOST_EFFECT_CONSUMERS_V1.contains(&operation),
            "{operation:?} is not an unadmitted lane"
        );
        assert!(
            host_effect_seat_contract_of(operation, EffectSeatSlot::Capability).is_none(),
            "{operation:?} is unadmitted but carries a capability contract"
        );
        for ordinal in 0..16u32 {
            assert!(
                host_effect_seat_contract_of(operation, EffectSeatSlot::Argument(ordinal))
                    .is_none(),
                "{operation:?} is unadmitted but carries a contract at argument {ordinal}"
            );
        }
    }
}

/// **`D7` — seat contracts separate equal structural kinds by ordinal,
/// capability position and need; seat IDENTITY is `(effect_origin, slot)`.**
///
/// ⭐ The ORDINAL, CAPABILITY and NEED pairs below are chosen so that each
/// ISOLATES one axis. Every one of them is a structurally identical seat -- an
/// operand at a position of a host effect -- and the only reason each pair's
/// contracts must not collapse is the axis under test. A pair differing on two
/// axes at once would be discriminated by either, and would prove nothing about
/// the one it was chosen for.
///
/// OPERATION is deliberately not such an axis. The operation is read from the
/// `Effect` at `effect_origin`, so it is carried by the seat's identity rather
/// than by its contract, and the OPERATION block asserts the converse: two
/// operations may share one contract.
#[test]
fn seat_contracts_differ_on_ordinal_capability_and_need_not_operation() {
    let contract = |operation, slot| {
        host_effect_seat_contract_of(operation, slot)
            .unwrap_or_else(|| panic!("{operation:?} {slot:?} has no contract"))
    };
    // OPERATION. Seat identity is (effect_origin, slot) (ledger key,
    // lowering/effects.rs:1109); the operation is read from the Effect at
    // effect_origin (build_host_effect_seat_plan), so a different operation
    // implies a different origin, and the claim refuses a record whose
    // operation disagrees with its visit (lowering/effects.rs:917). The contract
    // table below is keyed on (operation, slot) and may coincide across
    // operations; it is not the identity.
    let allocate = contract(
        ken_host::HostOpV1::BufferAllocate,
        EffectSeatSlot::Argument(0),
    );
    let mapping = contract(
        ken_host::HostOpV1::MappingAllocate,
        EffectSeatSlot::Argument(0),
    );
    assert_eq!(
        allocate, mapping,
        "the seat contract is keyed on (operation, slot) and is not a seat identity; two operations may share one"
    );
    // ORDINAL alone. One operation, two argument seats, different needs.
    let write_tag = contract(ken_host::HostOpV1::FsWriteFile, EffectSeatSlot::Argument(1));
    let write_bytes = contract(ken_host::HostOpV1::FsWriteFile, EffectSeatSlot::Argument(2));
    assert_ne!(
        write_tag, write_bytes,
        "two argument seats of one operation collapsed across the ordinal"
    );
    // CAPABILITY versus ARGUMENT 0. The seat the post-capability offset exists
    // to keep apart: both are FsOpen slots and neither is the other.
    let open_capability = contract(ken_host::HostOpV1::FsOpen, EffectSeatSlot::Capability);
    let open_argument = contract(ken_host::HostOpV1::FsOpen, EffectSeatSlot::Argument(0));
    assert_ne!(
        open_capability, open_argument,
        "FsOpen's capability collapsed onto its first semantic argument"
    );
    // NEED alone, at equal semantic operations. Both observe an opaque scalar
    // through the same emitted read; a single need spanning them would let a
    // capability seat be satisfied by a resource handle.
    assert_eq!(
        open_capability.0,
        EffectSeatOperation::ObserveCapabilityToken
    );
    assert_eq!(
        contract(ken_host::HostOpV1::ResourceRelease, EffectSeatSlot::Argument(0)).0,
        EffectSeatOperation::ObserveResourceHandle
    );
    assert_ne!(
        open_capability.1,
        contract(ken_host::HostOpV1::ResourceRelease, EffectSeatSlot::Argument(0)).1,
        "a capability token and a resource handle share one need"
    );
}

/// ABI-S6 D5a-surface D1's Mapping-window family is one phase contract.
///
/// MEASURED: both `MappingReadView` coordinates, the `MappingWriteView` start,
/// and its byte-span payload admit their exact needs in specialized and carried
/// phases.
/// CLAIMED: checked Mapping composition cannot select a different availability
/// merely by sequencing read and write.
/// THE GAP: this pins planning admission; the native/interpreter surface tests
/// independently exercise the paired lowering observers and exact wire values.
///
/// Promise class: durable invariant. New Mapping operations may add seats, but
/// these three window coordinates remain. BufferFreeze 1/2 moved to either-phase
/// in RT-COMPMATCH-TREE-SCRUTINEE on the r2/sp_a witnesses; see that WP's pin.
#[test]
fn mapping_window_seats_are_either_phase() {
    for (operation, ordinal) in [
        (ken_host::HostOpV1::MappingReadView, 1),
        (ken_host::HostOpV1::MappingReadView, 2),
        (ken_host::HostOpV1::MappingWriteView, 1),
    ] {
        let (semantic, need, avail) =
            host_effect_seat_contract_of(operation, EffectSeatSlot::Argument(ordinal))
                .unwrap_or_else(|| panic!("{operation:?} argument {ordinal} contract"));
        assert_eq!(semantic, EffectSeatOperation::NarrowExactInt);
        assert_eq!(need, EffectSeatNeed::ExactIntU64);
        assert!(avail.admits(EffectSeatPhase::SpecializedTemplate));
        assert!(
            avail.admits(EffectSeatPhase::CarriedWord),
            "{operation:?} argument {ordinal} must admit a carried exact Int"
        );
    }

    let (semantic, need, avail) = host_effect_seat_contract_of(
        ken_host::HostOpV1::MappingWriteView,
        EffectSeatSlot::Argument(2),
    )
    .expect("MappingWriteView byte-span contract");
    assert_eq!(semantic, EffectSeatOperation::ProjectBytesSpan);
    assert_eq!(need, EffectSeatNeed::BytesPointerLength);
    assert!(avail.admits(EffectSeatPhase::SpecializedTemplate));
    assert!(
        avail.admits(EffectSeatPhase::CarriedWord),
        "MappingWriteView argument 2 must admit its witnessed carried Bytes"
    );

}

/// The probe counts dispatches before checking the operation, so a bypass of
/// the narrow-failure lane cannot appear green merely by returning a value.
#[derive(Debug, Default, Eq, PartialEq)]
struct BufferFreezePairProbe {
    allocations: usize,
    freezes: usize,
    start: u64,
    length: u64,
}

extern "C" fn buffer_freeze_pair_dispatch(
    context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the invocation owns the probe throughout this synchronous call.
    let probe = unsafe { &mut *(context.cast_mut().cast::<BufferFreezePairProbe>()) };
    let op = if operation == ken_host::HostOpV1::BufferAllocate as i64 {
        probe.allocations += 1;
        ken_host::HostOpV1::BufferAllocate
    } else if operation == ken_host::HostOpV1::BufferFreeze as i64 {
        probe.freezes += 1;
        ken_host::HostOpV1::BufferFreeze
    } else {
        return -1;
    };
    let wire = ken_host::host_effect_wire_layout_v1(op).expect("fixture operation has a wire");
    if request_size != i64::from(wire.request_size) {
        return -1;
    }
    // SAFETY: checked target-C wire offsets address aligned u64 fields.
    let load = |index: usize| unsafe {
        *(request.cast::<u8>().add(wire.request_offsets[index] as usize).cast::<u64>())
    };
    if op == ken_host::HostOpV1::BufferFreeze {
        probe.start = load(1);
        probe.length = load(2);
    }
    // SAFETY: the reply pointer names the generated wire record for this op.
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    let tag = if op == ken_host::HostOpV1::BufferAllocate {
        wire.reply_resource_tag
    } else {
        wire.reply_bytes_tag
    };
    // SAFETY: reply_tag_offset is an aligned u64 field in the wire record.
    unsafe { *(reply.cast::<u8>().add(wire.reply_tag_offset as usize).cast::<u64>()) = tag };
    if op == ken_host::HostOpV1::BufferAllocate {
        // SAFETY: reply_detail_offset is the generated resource-token field.
        unsafe { *(reply.cast::<u8>().add(wire.reply_detail_offset as usize).cast::<u64>()) = 11 };
    }
    0
}

fn buffer_freeze_pair_fixture(
    symbols: &crate::NativeProcessSymbols,
    start: RuntimeExpr,
    length: RuntimeExpr,
) -> RuntimeExpr {
    let int = |n: i64| px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(n.into())));
    let freeze = RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferFreeze,
            capability: None,
            args: vec![RuntimeExpr::Var(2), RuntimeExpr::Var(1), RuntimeExpr::Var(0), RuntimeExpr::Var(2)],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.resource_invalid_bounds.clone(),
                        binders: 0,
                        body: int(71),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "freeze error is not InvalidBounds".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: int(41),
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "freeze result default".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    };
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![RuntimeExpr::Value(RuntimeValue::Int(8.into()))],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: int(90),
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: RuntimeExpr::Call {
                    callee: Box::new(RuntimeExpr::LexicalClosure {
                        captures: vec![RuntimeExpr::Var(0)],
                        params: vec!["start".to_string(), "length".to_string()],
                        body: Box::new(freeze),
                    }),
                    args: vec![start, length],
                },
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "allocate result default".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

fn run_buffer_freeze_pair_fixture(
    start: RuntimeExpr,
    length: RuntimeExpr,
) -> Result<(i64, BufferFreezePairProbe), CraneliftBackendError> {
    let isa = native_isa()?;
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", buffer_freeze_pair_dispatch as *const u8);
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let expr = buffer_freeze_pair_fixture(&symbols, start, length);
    let compiled = compile_expr_into_module(
        JITModule::new(builder), "rt_buffer_freeze_carried_pair", Linkage::Local,
        &expr,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(), None, true, Some(&symbols),
        Some(test_only_distinguished_root_join_plan()), None,
    )?;
    let input = BorrowedFixtureValue { kind: 1, tag: 0, data: std::ptr::null(), len: 0 };
    let mut probe = BufferFreezePairProbe::default();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut BufferFreezePairProbe).cast(),
        capability: 0,
    };
    let (_, result) = compiled.run_with_profile(
        Some((&invocation as *const RootIngressFixture).cast()),
        crate::boundary_resource_profile::starter_smoke_profile(),
    )?;
    Ok((result.expect("fixture returns an exact Int outcome"), probe))
}

/// MEASURED: start and length cross a lexical closure parameter boundary,
/// arrive as carried Ints, and the native BufferFreeze arm dispatches exactly
/// once with the correct in-range wire pair or returns InvalidBounds before
/// dispatch for an out-of-range start.
/// CLAIMED: both either-phase contracts and both positioned readers compose
/// to preserve native BufferFreeze's existing exact-Int narrow semantics.
/// THE GAP: the two ignored CLI rows stop at unrelated response-owner checks;
/// this unit pins the seat pair but not those rows' response continuation.
/// Promise class: durable invariant; intended extensions preserve the paired
/// coordinate law and the InvalidBounds result, not particular source origins.
#[test]
fn buffer_freeze_carried_start_and_length_dispatch_or_invalid_bounds() {
    // Exercise the reader before inspecting its advertised availability: a
    // contract-only assertion would redden on an uncompiled dead fixture.
    let value = |n: i64| RuntimeExpr::Value(RuntimeValue::Int(n.into()));
    let (code, probe) = run_buffer_freeze_pair_fixture(value(2), value(4))
        .expect("in-range carried start and length compile and run");
    assert_eq!(code, 41, "in-range freeze must select the Ok branch");
    assert_eq!(probe, BufferFreezePairProbe { allocations: 1, freezes: 1, start: 2, length: 4 });

    let (code, probe) = run_buffer_freeze_pair_fixture(value(-1), value(4))
        .expect("out-of-range carried start returns a host result, not a trap");
    assert_eq!(code, 71, "negative start must select InvalidBounds");
    assert_eq!(probe.allocations, 1);
    assert_eq!(probe.freezes, 0, "InvalidBounds must precede host dispatch");

    for ordinal in [1, 2] {
        let (_, need, avail) = host_effect_seat_contract_of(
            ken_host::HostOpV1::BufferFreeze, EffectSeatSlot::Argument(ordinal),
        ).expect("BufferFreeze coordinate has a planned contract");
        assert_eq!(need, EffectSeatNeed::ExactIntU64);
        assert!(avail.admits(EffectSeatPhase::SpecializedTemplate));
        assert!(avail.admits(EffectSeatPhase::CarriedWord));
    }
}

fn compile_resource_token_seat_probe() -> (JITModule, *const u8) {
    static SOURCE: RuntimeExpr = RuntimeExpr::Var(0);
    let (plan, origin) = planned_root_occurrence(&SOURCE);
    let seed_env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
    c2_compile_edge_with_arg(
        "resource_token_transport_tag_probe",
        &seed_env,
        plan,
        move |compiler, builder, scalar| {
            let word = compiler.transfer_into_carrier(
                builder,
                origin,
                &Lowered::ResourceToken { value: scalar },
            )?;
            let semantic_tag = compiler.emit_carrier_tag(builder, word)?;
            Lowering::require_i64(builder, semantic_tag, 0);
            compiler.lower_resource_token_seat(
                builder,
                &LoweringOperand::Carried(word),
                "resource tag-domain control",
                "argument 0",
            )
        },
    )
}

/// Durable invariant: the resource-token seat reads the transport tag byte,
/// not the borrowed node's unrelated semantic constructor identity.
///
/// MEASURED: the production transfer mints an `InvocationBorrowed` /
/// `BorrowedOpaque` node whose semantic tag is exactly zero, and the production
/// resource seat returns its full scalar unchanged.
/// CLAIMED: a tag-7 resource handle is admitted by its transport tag even when
/// its semantic node identity is not 7.
/// THE GAP: this control isolates the tag vocabulary; the hostile row below
/// independently proves the tag guard still refuses before later projections.
#[test]
fn resource_token_seat_reads_the_transport_tag_not_semantic_node_identity() {
    let (_module, code) = compile_resource_token_seat_probe();
    let mut store = crate::boundary_value::BoundaryValueStore::new();
    let (_arena, base) = ac_c7_bind_arena(&mut store);
    for scalar in [0x0123_4567_89ab_cdef, i64::MAX] {
        assert_eq!(
            c2_run_edge_with_arg(code, base, scalar),
            scalar,
            "the tag-7 BorrowedOpaque resource scalar must survive exactly"
        );
    }
}

extern "C" fn resource_class_projection_probe(
    counters: *mut u64,
    _word: u64,
    out: *mut u64,
) -> i64 {
    // SAFETY: the focused JIT rig passes a live two-word counter and an
    // eight-byte Cranelift stack slot.
    unsafe {
        *counters = (*counters).saturating_add(1);
        *out = BoundaryClass::BorrowedOpaque as u64;
    }
    0
}

extern "C" fn resource_scalar_projection_probe(
    counters: *mut u64,
    _word: u64,
    out: *mut u64,
) -> i64 {
    // SAFETY: the focused JIT rig passes a live two-word counter and an
    // eight-byte Cranelift stack slot.
    unsafe {
        *counters.add(1) = (*counters.add(1)).saturating_add(1);
        *out = 91;
    }
    0
}

fn compile_wrong_resource_tag_order_probe() -> (JITModule, *const u8) {
    static SOURCE: RuntimeExpr = RuntimeExpr::Var(0);
    let (plan, _) = planned_root_occurrence(&SOURCE);
    let isa = native_isa().expect("native ISA");
    let mut jit = JITBuilder::with_isa(isa, default_libcall_names());
    jit.symbol(
        "resource_class_projection_probe",
        resource_class_projection_probe as *const u8,
    );
    jit.symbol(
        "resource_scalar_projection_probe",
        resource_scalar_projection_probe as *const u8,
    );
    let mut module = JITModule::new(jit);
    let native = crate::native_int_clif::emit_native_int_local_graph(&mut module, false)
        .expect("native-int graph emits");
    let boundary_plan = crate::boundary_emission_plan::BoundaryEmissionPlan::derive();
    let helpers = crate::boundary_value_clif::emit_boundary_value_local_graph(
        &mut module,
        &native,
        &boundary_plan,
    )
    .expect("boundary carrier graph emits");
    let pointer = module.target_config().pointer_type();
    let mut observer_signature = module.make_signature();
    observer_signature.params.extend([
        AbiParam::new(pointer),
        AbiParam::new(pointer),
        AbiParam::new(pointer),
    ]);
    observer_signature.returns.push(AbiParam::new(types::I64));
    let class_probe = module
        .declare_function(
            "resource_class_projection_probe",
            Linkage::Import,
            &observer_signature,
        )
        .expect("class projection probe declares");
    let scalar_probe = module
        .declare_function(
            "resource_scalar_projection_probe",
            Linkage::Import,
            &observer_signature,
        )
        .expect("scalar projection probe declares");

    let mut signature = module.make_signature();
    signature.params.push(AbiParam::new(pointer));
    signature.params.push(AbiParam::new(types::I64));
    signature.returns.push(AbiParam::new(types::I64));
    let func_id = module
        .declare_function("wrong_resource_tag_order_probe", Linkage::Local, &signature)
        .expect("resource tag-order probe declares");
    let mut context = module.make_context();
    context.func =
        Function::with_name_signature(UserFuncName::user(0, func_id.as_u32()), signature);
    let class = module.declare_func_in_func(class_probe, &mut context.func);
    let scalar = module.declare_func_in_func(scalar_probe, &mut context.func);
    let seed_env = NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile());
    let mut compiler = super::constructors::bare_carrier_test_lowering(&seed_env, plan);
    compiler.function_local.boundary_carrier = Some(BoundaryCarrierRefs {
        class,
        tag: module.declare_func_in_func(helpers.tag, &mut context.func),
        field_count: module.declare_func_in_func(helpers.field_count, &mut context.func),
        field: module.declare_func_in_func(helpers.field, &mut context.func),
        record_field: module.declare_func_in_func(helpers.record_field, &mut context.func),
        scalar,
        host_success: module.declare_func_in_func(helpers.host_success, &mut context.func),
        host_payload: module.declare_func_in_func(helpers.host_payload, &mut context.func),
        alloc: module.declare_func_in_func(helpers.alloc, &mut context.func),
        store_tag_id: module.declare_func_in_func(helpers.store_tag_id, &mut context.func),
        store_scalar: module.declare_func_in_func(helpers.store_scalar, &mut context.func),
        store_field: module.declare_func_in_func(helpers.store_field, &mut context.func),
        store_name: module.declare_func_in_func(helpers.store_name, &mut context.func),
        make_immediate: module.declare_func_in_func(helpers.make_immediate, &mut context.func),
        store_int_tag: module.declare_func_in_func(helpers.store_int_tag, &mut context.func),
        store_bytes_len: module.declare_func_in_func(helpers.store_bytes_len, &mut context.func),
        store_byte: module.declare_func_in_func(helpers.store_byte, &mut context.func),
        store_int_limbs: module.declare_func_in_func(helpers.store_int_limbs, &mut context.func),
        store_int_limb: module.declare_func_in_func(helpers.store_int_limb, &mut context.func),
        seal_int: module.declare_func_in_func(helpers.seal_int, &mut context.func),
        int_view: module.declare_func_in_func(helpers.int_view, &mut context.func),
        bytes_view: module.declare_func_in_func(helpers.bytes_view, &mut context.func),
    });
    let mut function_context = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut context.func, &mut function_context);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let parameters = builder.block_params(entry).to_vec();
        compiler
            .function_local
            .bind_ownerless_boundary_arena_for_tests(parameters[0]);
        super::constructors::bind_bare_test_trap_lane(&mut compiler, &mut builder);
        let result = compiler
            .lower_resource_token_seat(
                &mut builder,
                &LoweringOperand::Carried(CarriedBoundaryWord {
                    word: parameters[1],
                }),
                "resource tag-domain hostile control",
                "argument 0",
            )
            .expect("the resource-seat hostile rig emits");
        builder.ins().return_(&[result]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    module
        .define_function(func_id, &mut context)
        .expect("resource tag-order probe defines");
    module.finalize_definitions().expect("JIT finalizes");
    let code = module.get_finalized_function(func_id);
    (module, code)
}

/// Durable invariant: a wrong transport tag refuses before the resource seat
/// asks either the class or scalar projection for an answer.
///
/// MEASURED: a tag-1 word returns the carried refusal and both projection hit
/// counters remain zero, even though the focused stubs would answer the later
/// class and scalar guards successfully if reached.
/// CLAIMED: the exact `InvocationBorrowed` transport guard is first and remains
/// fail-closed independently of the later `BorrowedOpaque` and scalar guards.
/// THE GAP: the stubs isolate ordering rather than representation legality; the
/// real-helper positive above proves the lawful tag-7/class-8 representation.
#[test]
fn resource_token_seat_refuses_a_wrong_low_tag_before_class_and_scalar() {
    let (_module, code) = compile_wrong_resource_tag_order_probe();
    let function: extern "C" fn(*mut u64, i64) -> i64 = unsafe { std::mem::transmute(code) };
    let mut projection_hits = [0_u64; 2];
    let wrong_tag = crate::boundary_value::BoundaryWord::immediate(
        crate::boundary_value::BoundaryTag::ImmediateInt,
        17,
    )
    .0 as i64;
    assert_eq!(
        function(projection_hits.as_mut_ptr(), wrong_tag),
        -1,
        "the wrong low tag must refuse"
    );
    assert_eq!(
        projection_hits,
        [0, 0],
        "class/scalar projection ran before the low-tag refusal"
    );
}

/// **`RT-DECL-CLOSURE-PORT` `D7` — repeating a complete visit is lawful.**
///
/// ⭐ Together with the unreached control above, this is what makes `P` an
/// AUTHORIZATION population rather than an execution obligation. Asserting only
/// the unreached half would leave "each planned seat is claimed exactly once"
/// available as a plausible reading of the close; this excludes it.
///
/// MEASURED on the process-pair fixture: two groups close complete over one
/// occurrence's two seats — four claims against an image of two. The visits
/// repeat because recursive-descent emission lowers one static occurrence more
/// than once.
///
/// CLAIMED: a second complete visit is not a duplicate. The group is the unit
/// of completeness, so two of them covering the same seats is lawful, while a
/// second claim of one seat INSIDE a group is not.
///
/// THE GAP: `claims > image` shows repetition happened. It does not by itself
/// show the two groups covered the SAME occurrence — the equality against
/// `population` below is what pins that here, and it holds only because this
/// fixture has exactly one effect occurrence.
#[test]
fn repeating_a_complete_visit_is_lawful() {
    use crate::cranelift_backend::lowering::units::last_effect_seat_closure;
    compile_b2f_process_pair_fixture().expect("the process-pair fixture compiles");
    let closure = last_effect_seat_closure().expect("the seat ledger closed");
    assert!(
        closure.groups > 1,
        "only one visit closed, so repetition is untested here: {closure:?}"
    );
    assert!(
        closure.claims > closure.image,
        "no seat was claimed by more than one visit: {closure:?}"
    );
    assert_eq!(
        closure.image, closure.population,
        "the repeated visits did not cover the whole planned population: {closure:?}"
    );
}

/// **`RT-DECL-CLOSURE-PORT` `D7` — THE MASKING DISCRIMINATOR. Two visits with
/// complementary omissions both reject, even though their union is the complete
/// planned population.**
///
/// ⭐⭐ **This control runs on the process-pair fixture and not on the governed
/// bracket, and that is the whole difficulty of writing it.** The bracket visits
/// each effect occurrence exactly once (measured: six groups, fifteen claims,
/// fifteen distinct seats), so complementary omissions there land on *different*
/// occurrences and no union is ever formed — the row rejects, but it would
/// reject under the accumulating design too, so it discriminates nothing. This
/// fixture visits ONE occurrence TWICE (measured: two groups, four claims, image
/// of two), so visit 1 dropping the capability and visit 2 dropping argument 0
/// leaves a union that is exactly complete.
///
/// MEASURED: with the omissions active the compile is refused, and the refusal
/// names an incomplete visit.
///
/// CLAIMED: completeness is asked per visit, at the visit's own close. Both
/// counterfactuals were run, and only one of them masks:
///
/// | design | this control |
/// |---|---|
/// | completeness deferred to the whole-pass close over the per-`(body, occurrence)` union — what `6a09ed68` did | **green: the omissions are accepted** |
/// | per-visit close, but unioning with prior visits to the same occurrence | red |
/// | per-visit close over the visit's own claims (this) | red |
///
/// ⚠ The middle row is the one worth knowing, because it is the repair a reader
/// would reach for first and it is NOT the one that matters: visit 1 closes
/// before any prior visit exists, so its union is its own claims and it refuses
/// on its own. What masks is deferring the check, not unioning it.
///
/// THE GAP: this shows the union is not accepted. It does not show every other
/// way of splitting a read across visits is caught, only the two-visit
/// complementary one.
#[test]
fn complementary_omissions_across_two_visits_both_reject_though_their_union_is_complete() {
    use crate::cranelift_backend::lowering::effects::{
        set_effect_seat_visit_mutation, EffectSeatVisitMutation,
    };
    use crate::cranelift_backend::lowering::units::last_effect_seat_closure;
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    compile_b2f_process_pair_fixture().expect("the unmutated fixture compiles");
    // ⛔ The premise the discriminator rests on, asserted rather than assumed:
    // this fixture really does visit one occurrence more than once, over more
    // than one slot. Without both, the omissions cannot be complementary and a
    // green row below would mean nothing.
    let closure = last_effect_seat_closure().expect("the seat ledger closed");
    assert!(
        closure.groups > 1 && closure.population > 1 && closure.image == closure.population,
        "the fixture no longer repeats a multi-slot visit, so complementary omissions are \
         impossible and this control is vacuous: {closure:?}"
    );
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::OmitComplementary);
    let refusal = compile_b2f_process_pair_fixture();
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    let error = match refusal {
        Ok(_) => panic!(
            "two visits with complementary omissions were accepted, so completeness is being \
             taken over their union rather than over each visit"
        ),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("read incompletely"),
        "the refusal is not the incomplete-visit one: {error}"
    );
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    compile_b2f_process_pair_fixture().expect("the fixture compiles again once the mutation clears");
}


// ---------------------------------------------------------------------------
// `RT-DECL-CLOSURE-PORT` `D7` — the carried exact-`Int` capacity route
// ---------------------------------------------------------------------------

/// What the scripted host saw at the `BufferAllocate` seat.
///
/// ⭐ **`capacity` is the load-bearing field, not `calls`.** A control that
/// asserted only "the program returned Ok" would pass on a narrowing that
/// produced the wrong `u64`, and the two carried representations decode
/// magnitudes in genuinely different ways — the immediate through the scalar
/// helper, the persistent through a limb table. The number that reached the
/// wire is the only thing that separates "the range rule said valid" from "the
/// value crossed intact".
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct CapacityWireProbe {
    calls: usize,
    capacity: u64,
}

#[cfg(test)]
extern "C" fn capacity_probe_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the direct context points at the live probe for the duration of
    // the compiled call and is never retained by the dispatcher.
    let probe = unsafe { &mut *(host_context.cast_mut().cast::<CapacityWireProbe>()) };
    if operation != ken_host::HostOpV1::BufferAllocate as i64 {
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::BufferAllocate)
        .expect("BufferAllocate has a generated wire layout");
    if request_size != i64::from(wire.request_size) {
        return -1;
    }
    probe.calls += 1;
    // SAFETY: the offset is generated from the target-C layout for this exact
    // request record, whose size the lowering supplied and which was checked
    // above.
    probe.capacity = unsafe {
        *(request
            .cast::<u8>()
            .add(wire.request_offsets[0] as usize)
            .cast::<u64>())
    };
    // SAFETY: the reply pointer names the target-C-sized stack record the
    // compiled caller supplied for this operation.
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    let store = |offset: u32, value: u64| {
        // SAFETY: generated offsets are aligned u64 fields within the zeroed
        // reply record above.
        unsafe { *(reply.cast::<u8>().add(offset as usize).cast::<u64>()) = value };
    };
    store(wire.reply_tag_offset, wire.reply_resource_tag);
    store(wire.reply_detail_offset, 11);
    0
}

/// A dispatch probe for `ConsoleWrite`, for the `D5` transport control.
///
/// It exists because `capacity_probe_dispatch` returns `-1` for every operation
/// that is not `BufferAllocate` and does so BEFORE incrementing `calls` — so on
/// a Console program that probe's `calls == 0` means "no BufferAllocate
/// dispatch", not "no dispatch", and the run fails at `require_i64(status, 0)`
/// for a reason that has nothing to do with the code under test. Counting every
/// call, whatever the operation, is what makes a zero here mean zero.
#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
struct ConsoleWireProbe {
    calls: usize,
}

#[cfg(test)]
extern "C" fn console_probe_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    _request: *const std::ffi::c_void,
    _request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the direct context points at the live probe for the duration of
    // the compiled call and is never retained by the dispatcher.
    let probe = unsafe { &mut *(host_context.cast_mut().cast::<ConsoleWireProbe>()) };
    // Counted FIRST, and for every operation. A dispatch that happened and was
    // then rejected is still a dispatch.
    probe.calls += 1;
    if operation != ken_host::HostOpV1::ConsoleWrite as i64 {
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::ConsoleWrite)
        .expect("ConsoleWrite has a generated wire layout");
    // SAFETY: the reply pointer names the target-C-sized stack record the
    // compiled caller supplied for this operation.
    unsafe { std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize) };
    // SAFETY: a generated, aligned u64 field within the zeroed reply above.
    unsafe {
        *(reply
            .cast::<u8>()
            .add(wire.reply_tag_offset as usize)
            .cast::<u64>()) = wire.reply_unit_tag
    };
    0
}

#[cfg(test)]
fn run_console_fixture(
    build: &dyn Fn(&crate::NativeProcessSymbols) -> RuntimeExpr,
) -> Result<(i64, ConsoleWireProbe), CraneliftBackendError> {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", console_probe_dispatch as *const u8);
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "d5_console_transport",
        Linkage::Local,
        &build(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan()),
        None,
    )?;
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut probe = ConsoleWireProbe::default();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut ConsoleWireProbe).cast(),
        capability: 0,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .unwrap();
    Ok((result.unwrap(), probe))
}

#[cfg(test)]
#[derive(Debug, Default, PartialEq, Eq)]
struct FsOpenWireProbe {
    calls: usize,
    mode: u64,
}

#[cfg(test)]
extern "C" fn fs_open_probe_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    _reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the direct context points at the live probe only for this call.
    let probe = unsafe { &mut *(host_context.cast_mut().cast::<FsOpenWireProbe>()) };
    // Count first: a malformed or unexpected request was still externally
    // dispatched and must make every fail-closed row red.
    probe.calls += 1;
    if operation != ken_host::HostOpV1::FsOpen as i64 {
        return -1;
    }
    let wire = ken_host::host_effect_wire_layout_v1(ken_host::HostOpV1::FsOpen)
        .expect("FsOpen has a generated wire layout");
    if request_size != i64::from(wire.request_size) {
        return -1;
    }
    // SAFETY: generated offset 3 is the aligned mode field of this exact
    // target-C request record, whose size was checked above.
    probe.mode = unsafe {
        *(request
            .cast::<u8>()
            .add(wire.request_offsets[3] as usize)
            .cast::<u64>())
    };
    // The probe intentionally refuses after observing the request. The test's
    // positive signal is the call and exact mode word; no reply schema is
    // needed to prove the pre-dispatch guard.
    -1
}

#[cfg(test)]
fn run_fs_open_fixture(
    expr: &RuntimeExpr,
) -> Result<(i64, FsOpenWireProbe), CraneliftBackendError> {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", fs_open_probe_dispatch as *const u8);
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "m3_fs_open_constructor_dispatch",
        Linkage::Local,
        expr,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )?;
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut probe = FsOpenWireProbe::default();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut FsOpenWireProbe).cast(),
        capability: 1_u64 << 32,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .unwrap();
    Ok((result.unwrap(), probe))
}

#[derive(Default)]
struct SleepDeadlineProbe {
    calls: usize,
    deadline: Option<u64>,
}

extern "C" fn sleep_deadline_probe_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    _reply: *mut std::ffi::c_void,
) -> i64 {
    let target = ken_host::HostOpV1::ClockSleepUntil;
    if operation != target as i64 {
        return -1;
    }
    // SAFETY: the invocation owns the live probe until the native run returns.
    let probe = unsafe { &mut *host_context.cast_mut().cast::<SleepDeadlineProbe>() };
    probe.calls += 1;
    let wire = ken_host::host_effect_wire_layout_v1(target).unwrap();
    if request_size == i64::from(wire.request_size) && !request.is_null() {
        // SAFETY: field 0 is the deadline word of the size-checked wire record.
        probe.deadline = Some(unsafe {
            request.cast::<u8>().add(wire.request_offsets[0] as usize)
                .cast::<u64>().read_unaligned()
        });
    }
    -1
}

fn clock_sleep_carried_deadline_fixture(
    symbols: &crate::NativeProcessSymbols,
    outer: &str,
) -> RuntimeExpr {
    let deadline = |outer: &str| RuntimeExpr::Construct {
        constructor: outer.to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: symbols.mk_monotonic_instant.clone(),
            args: vec![RuntimeExpr::Value(RuntimeValue::Int(42.into()))],
        }],
    };
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(1)],
            params: vec!["deadline".to_string()],
            // Supply the exact Deadline identity without dispatching a request.
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(deadline(&symbols.mk_deadline)),
                body: Box::new(RuntimeExpr::Let {
                    value: Box::new(RuntimeExpr::Effect {
                        bracket_acquire: None,
                        family: "Clock".to_string(),
                        operation: ken_host::HostOpV1::ClockSleepUntil,
                        capability: None,
                        // The seed is index 0 and the parameter is index 1.
                        args: vec![RuntimeExpr::Var(1)],
                    }),
                    body: Box::new(RuntimeExpr::Construct {
                        constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                        args: Vec::new(),
                    }),
                }),
            }),
        }),
        args: vec![deadline(outer)],
    }
}

fn run_sleep_deadline_fixture(
    symbols: &crate::NativeProcessSymbols,
    outer: &str,
) -> Result<(i64, SleepDeadlineProbe), CraneliftBackendError> {
    let mut builder = JITBuilder::with_isa(native_isa().unwrap(), default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", sleep_deadline_probe_dispatch as *const u8);
    let profile = crate::boundary_resource_profile::starter_smoke_profile();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "clock_sleep_deadline_dispatch",
        Linkage::Local,
        &clock_sleep_carried_deadline_fixture(symbols, outer),
        &NativeSeedEnvironment::empty(profile.clone()),
        BTreeMap::new(),
        None,
        true,
        Some(symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )?;
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut probe = SleepDeadlineProbe::default();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut SleepDeadlineProbe).cast(),
        capability: 1_u64 << 32,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), profile)
        .unwrap();
    Ok((result.unwrap(), probe))
}

/// Durable invariant: ClockSleepUntil dispatches an exact carried Deadline,
/// but refuses the otherwise identical unary wrapper before host dispatch.
#[test]
fn clock_sleep_refuses_wrong_carried_deadline_before_dispatch() {
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let valid = run_sleep_deadline_fixture(&symbols, &symbols.mk_deadline);
    let wrong = run_sleep_deadline_fixture(&symbols, "ctor:test::OtherDeadline::Wrap");
    let (_, valid_probe) = valid.expect("valid Deadline twin must compile");
    assert_eq!(valid_probe.calls, 1);
    assert_eq!(valid_probe.deadline, Some(42));
    let (result, wrong_probe) = wrong.expect("wrong outer tag must reach native execution");
    assert_eq!(result, -1);
    assert_eq!(wrong_probe.calls, 0, "wrong outer tag must not dispatch");
}

/// Counts the resource-opening call and the target call separately, so a
/// row asserts only on the operation whose Deadline seat is under test.
struct ResourceDeadlineProbe {
    open: ken_host::HostOpV1,
    target: ken_host::HostOpV1,
    open_calls: usize,
    target_calls: usize,
    deadline: Option<u64>,
}

extern "C" fn resource_deadline_probe_dispatch(
    host_context: *const std::ffi::c_void,
    operation: i64,
    request: *const std::ffi::c_void,
    request_size: i64,
    reply: *mut std::ffi::c_void,
) -> i64 {
    // SAFETY: the invocation owns the live probe until the native run returns.
    let probe = unsafe { &mut *host_context.cast_mut().cast::<ResourceDeadlineProbe>() };
    if operation == probe.open as i64 {
        probe.open_calls += 1;
        if reply.is_null() {
            return -1;
        }
        let wire = ken_host::host_effect_wire_layout_v1(probe.open).unwrap();
        // SAFETY: the reply buffer holds this operation's generated reply record.
        unsafe {
            std::ptr::write_bytes(reply.cast::<u8>(), 0, wire.reply_size as usize);
            let store = |offset: u32, value: u64| {
                reply.cast::<u8>().add(offset as usize).cast::<u64>().write_unaligned(value);
            };
            store(wire.reply_tag_offset, wire.reply_resource_tag);
            store(wire.reply_detail_offset, 11);
        }
        return 0;
    }
    if operation != probe.target as i64 {
        return -1;
    }
    probe.target_calls += 1;
    let wire = ken_host::host_effect_wire_layout_v1(probe.target).unwrap();
    if request_size == i64::from(wire.request_size) && !request.is_null() {
        // SAFETY: field 1 is the deadline word of the size-checked wire record.
        probe.deadline = Some(unsafe {
            request.cast::<u8>().add(wire.request_offsets[1] as usize)
                .cast::<u64>().read_unaligned()
        });
    }
    -1
}

/// The closure parameter carries the Deadline into seat 1 of `target`. Seat 0
/// is the real resource token returned by `open`; the inner `Let` supplies the
/// exact Deadline identity without dispatching a request.
fn resource_carried_deadline_fixture(
    symbols: &crate::NativeProcessSymbols,
    open: ken_host::HostOpV1,
    target: ken_host::HostOpV1,
    outer: &str,
) -> RuntimeExpr {
    let deadline = |outer: &str| RuntimeExpr::Construct {
        constructor: outer.to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: symbols.mk_monotonic_instant.clone(),
            args: vec![RuntimeExpr::Value(RuntimeValue::Int(42.into()))],
        }],
    };
    // Inside the case: the resource is 0, the exact Deadline is 1, and the
    // closure parameter is 2.
    let mut args = vec![RuntimeExpr::Var(0), RuntimeExpr::Var(2)];
    if target == ken_host::HostOpV1::MonotonicTimerArm {
        args.push(RuntimeExpr::Construct {
            constructor: symbols.option_none.clone(),
            args: Vec::new(),
        });
    }
    let effect = |operation, args| RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "FS".to_string(),
        operation,
        capability: None,
        args,
    };
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(1)],
            params: vec!["deadline".to_string()],
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(deadline(&symbols.mk_deadline)),
                body: Box::new(RuntimeExpr::Match {
                    scrutinee: Box::new(effect(open, Vec::new())),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.result_ok.clone(),
                        binders: 1,
                        body: RuntimeExpr::Let {
                            value: Box::new(effect(target, args)),
                            body: Box::new(RuntimeExpr::Construct {
                                constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                                args: Vec::new(),
                            }),
                        },
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "deadline probe must open a resource".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                }),
            }),
        }),
        args: vec![deadline(outer)],
    }
}

fn run_resource_deadline_fixture(
    symbols: &crate::NativeProcessSymbols,
    open: ken_host::HostOpV1,
    target: ken_host::HostOpV1,
    outer: &str,
) -> Result<(i64, ResourceDeadlineProbe), CraneliftBackendError> {
    let mut builder = JITBuilder::with_isa(native_isa().unwrap(), default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", resource_deadline_probe_dispatch as *const u8);
    let profile = crate::boundary_resource_profile::starter_smoke_profile();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "resource_deadline_dispatch",
        Linkage::Local,
        &resource_carried_deadline_fixture(symbols, open, target, outer),
        &NativeSeedEnvironment::empty(profile.clone()),
        BTreeMap::new(),
        None,
        true,
        Some(symbols),
        Some(test_only_distinguished_root_join_plan()),
        None,
    )?;
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut probe = ResourceDeadlineProbe {
        open,
        target,
        open_calls: 0,
        target_calls: 0,
        deadline: None,
    };
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut ResourceDeadlineProbe).cast(),
        capability: 1_u64 << 32,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), profile)
        .unwrap();
    Ok((result.unwrap(), probe))
}

fn assert_resource_carried_deadline_twins(
    open: ken_host::HostOpV1,
    target: ken_host::HostOpV1,
) {
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let valid = run_resource_deadline_fixture(&symbols, open, target, &symbols.mk_deadline);
    let wrong = run_resource_deadline_fixture(
        &symbols, open, target, "ctor:test::OtherDeadline::Wrap",
    );
    let (_, valid_probe) = valid.expect("valid Deadline twin must compile");
    assert_eq!(valid_probe.target_calls, 1, "{target:?} valid twin must dispatch once");
    assert_eq!(valid_probe.deadline, Some(42));
    let (result, wrong_probe) = wrong.expect("wrong outer tag must reach native execution");
    assert_eq!(result, -1);
    assert_eq!(wrong_probe.target_calls, 0, "{target:?} wrong outer tag must not dispatch");
}

/// Durable invariant: ReadinessWait dispatches an exact carried Deadline at
/// seat 1, but refuses the otherwise identical unary wrapper before dispatch.
#[test]
fn readiness_wait_refuses_wrong_carried_deadline_before_dispatch() {
    assert_resource_carried_deadline_twins(
        ken_host::HostOpV1::ReadinessOpen, ken_host::HostOpV1::ReadinessWait,
    );
}

/// Durable invariant: MonotonicTimerArm dispatches an exact carried Deadline
/// at seat 1, but refuses the otherwise identical unary wrapper before
/// dispatch.
#[test]
fn monotonic_timer_arm_refuses_wrong_carried_deadline_before_dispatch() {
    assert_resource_carried_deadline_twins(
        ken_host::HostOpV1::MonotonicTimerOpen, ken_host::HostOpV1::MonotonicTimerArm,
    );
}

/// Deliver an open mode through a closure parameter. The closure captures the
/// real process capability, while the inner `Let` contributes the expected
/// `CreatePolicy` identity to the artifact-static table without a host call.
fn fs_open_carried_mode_fixture(mode: RuntimeExpr) -> RuntimeExpr {
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: vec![RuntimeExpr::Var(1)],
            params: vec!["mode".to_string()],
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(RuntimeExpr::Construct {
                    constructor: "ctor:prelude::CreatePolicy::CreateOrTruncate".to_string(),
                    args: Vec::new(),
                }),
                body: Box::new(RuntimeExpr::Let {
                    value: Box::new(RuntimeExpr::Effect {
                        bracket_acquire: None,
                        family: "FS".to_string(),
                        operation: ken_host::HostOpV1::FsOpen,
                        capability: Some(crate::RuntimeCapabilityUse {
                            identity: "m3.fs-open.capability".to_string(),
                            // The seed is index 0, the mode parameter index 1,
                            // and the captured capability index 2.
                            value: Box::new(RuntimeExpr::Var(2)),
                        }),
                        args: vec![
                            RuntimeExpr::Value(RuntimeValue::Bytes(b"m3-open".to_vec())),
                            RuntimeExpr::Var(1),
                        ],
                    }),
                    body: Box::new(RuntimeExpr::Construct {
                        constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                        args: Vec::new(),
                    }),
                }),
            }),
        }),
        args: vec![mode],
    }
}

/// `Err(InvalidBounds) -> 71`, `Ok(_) -> 41`, anything else traps.
///
/// ⛔ Both outcomes are *values*, not one value and one trap. A fixture that
/// trapped on success could not tell "narrowed to invalid" from "narrowed to
/// valid and then failed later", and those are exactly the two the phase pair
/// has to distinguish.
fn capacity_outcome_fixture(
    symbols: &crate::NativeProcessSymbols,
    capacity: RuntimeExpr,
) -> RuntimeExpr {
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "FS".to_string(),
            operation: ken_host::HostOpV1::BufferAllocate,
            capability: None,
            args: vec![capacity],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        constructor: symbols.resource_invalid_bounds.clone(),
                        binders: 0,
                        body: px8n_failure(
                            symbols,
                            RuntimeExpr::Value(RuntimeValue::Int(71.into())),
                        ),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "capacity error was not InvalidBounds".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(
                    symbols,
                    RuntimeExpr::Value(RuntimeValue::Int(41.into())),
                ),
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "capacity result default".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

/// The same fixture with the capacity delivered through a closure PARAMETER.
///
/// ⭐ **This is what makes the operand carried, and it is the whole reason the
/// control exists.** The value crosses a declared ABI slot to reach the body,
/// and a value that arrives that way is a boundary word rather than a
/// compile-time template — a fact about the enclosing unit's parameters, not
/// about the value.
fn carried_capacity_fixture(
    symbols: &crate::NativeProcessSymbols,
    capacity: RuntimeExpr,
) -> RuntimeExpr {
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["capacity".to_string()],
            body: Box::new(capacity_outcome_fixture(symbols, RuntimeExpr::Var(0))),
        }),
        args: vec![capacity],
    }
}

fn run_capacity_fixture(
    build: &dyn Fn(&crate::NativeProcessSymbols) -> RuntimeExpr,
) -> Result<(i64, CapacityWireProbe), CraneliftBackendError> {
    let isa = native_isa().unwrap();
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol("ken_host_dispatch_v1", capacity_probe_dispatch as *const u8);
    let symbols = crate::NativeProcessSymbols::legacy_prelude();
    let compiled = compile_expr_into_module(
        JITModule::new(builder),
        "d7_carried_capacity",
        Linkage::Local,
        &build(&symbols),
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        BTreeMap::new(),
        None,
        true,
        Some(&symbols),
        Some(crate::cranelift_backend::test_support::test_only_distinguished_root_join_plan()),
        None,
    )?;
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut probe = CapacityWireProbe::default();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut probe as *mut CapacityWireProbe).cast(),
        capability: 0,
    };
    let (_, result) = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .unwrap();
    Ok((result.unwrap(), probe))
}

/// The framed capacity values, each with the outcome the range rule gives it.
///
/// ⛔ `u64::MAX` is IN range and `u64::MAX + 1` is not, so the pair straddles
/// the exact boundary rather than sampling either side of it. `-1` and the
/// negative wide magnitude are the two ways to be negative — one limb and
/// several — because `sign` is a bit and a rule that read it as a signed number
/// would accept both.
fn framed_capacity_rows() -> Vec<(&'static str, RuntimeExpr, i64, u64)> {
    vec![
        (
            "-1",
            RuntimeExpr::Value(RuntimeValue::Int((-1).into())),
            71,
            0,
        ),
        ("0", RuntimeExpr::Value(RuntimeValue::Int(0.into())), 41, 0),
        ("1", RuntimeExpr::Value(RuntimeValue::Int(1.into())), 41, 1),
        (
            "u64::MAX",
            big(crate::Sign::NonNegative, &[u64::MAX]),
            41,
            u64::MAX,
        ),
        (
            "u64::MAX + 1",
            big(crate::Sign::NonNegative, &[0, 1]),
            71,
            0,
        ),
        (
            "negative wide",
            big(crate::Sign::Negative, &[0, 1]),
            71,
            0,
        ),
        // ⭐ **The row that isolates the VIEWED decoder's sign bit, and none of
        // the six framed values does.** `-1` is negative but within the
        // immediate range, so it exercises the immediate arm's sign test; both
        // two-limb rows are refused on LENGTH before their sign is consulted.
        // Without this row a rule that dropped `sign == 0` from the viewed arm
        // stays green on the whole framed set -- and `sign` there is a BIT, so
        // the natural wrong spelling of the test is one that always passes.
        //
        // A one-limb magnitude past the immediate range is the only shape that
        // reaches the viewed decoder with `len == 1` and `sign == 1`.
        (
            "negative one-limb past the immediate range",
            big(crate::Sign::Negative, &[1 << 62]),
            71,
            0,
        ),
    ]
}

/// **The framed exact-`Int` phase pair.** A specialized capacity and a carried
/// one narrow identically, over both carried representations.
///
/// MEASURED: for each of the six framed values, the specialized fixture and
/// the carried fixture return the same code, dispatch the same number of times,
/// and put the same `u64` on the wire — and the dispatch census confirms the
/// two fixtures really did compile different arms.
///
/// CLAIMED: the carried route implements the same range rule as the specialized
/// one, over both `ImmediateInt` and the sealed persistent `Int` view.
///
/// THE GAP: identical outcomes do not prove identical *implementations* — two
/// routes could agree on these six values and diverge on a seventh. What closes
/// it as far as six values can is that the values are chosen at the rule's own
/// discontinuities (the sign bit, the one-limb boundary, and the immediate
/// range's edge), not sampled from the middle.
#[test]
fn a_carried_capacity_narrows_exactly_as_a_specialized_one_over_both_representations() {
    // The premise that the wide rows exercise the VIEWED decoder rather than
    // the immediate one, grounded on the ABI's own range predicate instead of
    // on belief about how a fixture lowers.
    assert!(
        crate::boundary_value::BoundaryWord::int_fits_immediate(-1)
            && crate::boundary_value::BoundaryWord::int_fits_immediate(0)
            && crate::boundary_value::BoundaryWord::int_fits_immediate(1),
        "the three small rows must be representable as ImmediateInt"
    );
    assert!(
        !crate::boundary_value::BoundaryWord::int_fits_immediate(-(1i64 << 62)),
        "the negative one-limb row must be past the immediate range, or it \
         exercises the immediate decoder's sign test rather than the view's"
    );
    assert!(
        !crate::boundary_value::BoundaryWord::int_fits_immediate(i64::MAX),
        "the immediate range must stop below i64::MAX, so a magnitude at or \
         above u64::MAX cannot be an ImmediateInt and the wide rows must reach \
         the sealed-view decoder"
    );

    for (name, capacity, expected_code, expected_capacity) in framed_capacity_rows() {
        let specialized_capacity = capacity.clone();
        crate::cranelift_backend::lowering::units::reset_capacity_phase_dispatch();
        let (specialized_code, specialized_probe) =
            run_capacity_fixture(&move |symbols| {
                capacity_outcome_fixture(symbols, specialized_capacity.clone())
            })
            .unwrap_or_else(|error| panic!("{name}: specialized capacity compiles: {error:?}"));
        let specialized_census =
            crate::cranelift_backend::lowering::units::capacity_phase_dispatch();

        let carried_capacity = capacity.clone();
        crate::cranelift_backend::lowering::units::reset_capacity_phase_dispatch();
        let (carried_code, carried_probe) = run_capacity_fixture(&move |symbols| {
            carried_capacity_fixture(symbols, carried_capacity.clone())
        })
        .unwrap_or_else(|error| panic!("{name}: carried capacity compiles: {error:?}"));
        let carried_census = crate::cranelift_backend::lowering::units::capacity_phase_dispatch();

        // ⛔ The premise, asserted before the equality. Without it "the two
        // fixtures agree" is satisfied by two fixtures that both took the
        // specialized arm, and the carried route would be untested while every
        // assertion below still passed.
        assert_eq!(
            specialized_census,
            (1, 0),
            "{name}: the specialized fixture must emit the specialized arm and only it"
        );
        assert_eq!(
            carried_census,
            (0, 1),
            "{name}: the carried fixture must emit the carried arm and only it"
        );

        assert_eq!(
            specialized_code, expected_code,
            "{name}: the specialized narrowing's outcome"
        );
        assert_eq!(
            carried_code, specialized_code,
            "{name}: the carried narrowing must reach the same outcome as the specialized one"
        );
        assert_eq!(
            carried_probe, specialized_probe,
            "{name}: the carried narrowing must put the same value on the wire, \
             the same number of times"
        );
        if expected_code == 41 {
            assert_eq!(
                carried_probe,
                CapacityWireProbe {
                    calls: 1,
                    capacity: expected_capacity,
                },
                "{name}: a valid capacity dispatches exactly once, carrying its own magnitude"
            );
        } else {
            assert_eq!(
                carried_probe.calls, 0,
                "{name}: an out-of-range capacity performs ZERO host dispatches"
            );
        }
    }
}

/// **The framed failure taxonomy.** An out-of-range *`Int`* is `InvalidBounds`;
/// a word that is not an exact `Int` at all is a carrier error, and is never
/// relabelled.
///
/// MEASURED: on one fixture shape, three carried capacities produce three
/// distinct outcomes — a valid `Int` returns 41 and dispatches once; an
/// out-of-range `Int` returns 71 and dispatches zero times; a `Bool`, `Bytes`
/// or `String` returns the emitted fail-closed `-1` and dispatches zero times.
///
/// CLAIMED: `valid == 0` is reachable only from a well-formed exact `Int`, so
/// `InvalidBounds` cannot be read off a word that never denoted a number.
///
/// THE GAP: this reaches the wrong-tag guard (a `Bool` is an immediate whose
/// tag is not `ImmediateInt`) and the wrong-class guard (`Bytes`/`String`
/// resolve to nodes the `int_view` class guard refuses). It does **not** reach
/// an unsealed magnitude or a wrong referent owner from checked source — those
/// are `int_view`'s own guards, proven at their own layer by
/// `boundary_value_clif`'s `AC-4` unsealed-readability control. What this
/// control adds for them is that their status leaves through the same
/// `require_i64(.., BOUNDARY_OK)` as the two reached here, which is why the
/// third outcome is a distinct value rather than a shared one.
///
/// ⛔ The `-1` rows need the other two rows to mean anything. `-1` is the
/// generic emitted refusal and is reached for any fail-closed reason, so a
/// control asserting only "a `Bool` capacity fails" would pass on a lowering
/// that failed for every capacity. The positive rows are what make it a
/// taxonomy rather than three assertions that something went wrong.
#[test]
fn a_capacity_that_is_not_an_exact_int_fails_closed_and_is_never_invalid_bounds() {
    const CARRIER_ERROR: i64 = -1;
    const INVALID_BOUNDS: i64 = 71;
    const ALLOCATED: i64 = 41;

    let row = |what: &str, value: RuntimeExpr| {
        crate::cranelift_backend::lowering::units::reset_capacity_phase_dispatch();
        let outcome = run_capacity_fixture(&move |symbols| {
            carried_capacity_fixture(symbols, value.clone())
        })
        .unwrap_or_else(|error| panic!("{what}: the fixture compiles: {error:?}"));
        assert_eq!(
            crate::cranelift_backend::lowering::units::capacity_phase_dispatch(),
            (0, 1),
            "{what}: the row must reach the CARRIED arm, or it says nothing about it"
        );
        outcome
    };

    // The two positive rows. Without them the refusals below are unanchored.
    let (allocated, allocated_probe) = row("a valid Int", RuntimeExpr::Value(RuntimeValue::Int(8.into())));
    assert_eq!(allocated, ALLOCATED, "a valid carried capacity allocates");
    assert_eq!(
        allocated_probe,
        CapacityWireProbe { calls: 1, capacity: 8 },
        "a valid carried capacity dispatches exactly once with its own magnitude"
    );

    let (bounded, bounded_probe) = row("an out-of-range Int", big(crate::Sign::NonNegative, &[0, 1]));
    assert_eq!(
        bounded, INVALID_BOUNDS,
        "a well-formed Int that does not fit u64 takes the semantic InvalidBounds lane"
    );
    assert_eq!(bounded_probe.calls, 0, "and dispatches zero times");

    // The taxonomy rows.
    for (what, value) in [
        ("a Bool", RuntimeExpr::Value(RuntimeValue::Bool(true))),
        ("Bytes", RuntimeExpr::Value(RuntimeValue::Bytes(vec![1, 2, 3]))),
        (
            "a String",
            RuntimeExpr::Value(RuntimeValue::String("not a number".to_string())),
        ),
    ] {
        let (code, probe) = row(what, value);
        assert_ne!(
            code, INVALID_BOUNDS,
            "{what} is not an exact Int, so it must NEVER be reported as InvalidBounds"
        );
        assert_ne!(code, ALLOCATED, "{what} must not allocate");
        assert_eq!(
            code, CARRIER_ERROR,
            "{what} must fail closed through the carrier's own status check"
        );
        assert_eq!(probe.calls, 0, "{what} must perform zero host dispatches");
    }
}

fn carried_console_stream_fixture(
    symbols: &crate::NativeProcessSymbols,
    stream: RuntimeExpr,
) -> RuntimeExpr {
    RuntimeExpr::Call {
        callee: Box::new(RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["stream".to_string()],
            body: Box::new(console_outcome_fixture_for_stream(
                symbols,
                RuntimeExpr::Var(0),
                RuntimeExpr::Value(RuntimeValue::Bytes(b"probe".to_vec())),
            )),
        }),
        args: vec![stream],
    }
}

/// Put the expected family identity in the artifact without executing a host
/// operation. This lets wrong-family and opaque rows reach the emitted table's
/// unmatched edge rather than a compile-time empty-table refusal.
fn with_stream_dispatch_seed(body: RuntimeExpr) -> RuntimeExpr {
    RuntimeExpr::Let {
        value: Box::new(RuntimeExpr::Construct {
            constructor: "ctor:prelude::Stream::Stdout".to_string(),
            args: Vec::new(),
        }),
        body: Box::new(body),
    }
}

/// M3's route is an exception beside, not a widening of, the seat's phase
/// relation.
///
/// MEASURED: `ConsoleWrite.Argument(0)` remains `SPECIALIZED_ONLY`; a `Stdout`
/// delivered through a closure ABI slot nevertheless executes and dispatches
/// once; withdrawing only `CarriedConstructorDispatch` restores the exact
/// original `ConstructorTag`/`CarriedWord` refusal.
///
/// CLAIMED: admission is routing permission and the finite dispatcher is the
/// authority. No blanket `Avail` change makes every carried word observable.
///
/// THE GAP: this proves the production route is load-bearing, not that its
/// unmatched edge is one-sided. The separate non-matching-population control
/// below proves that edge performs zero host calls.
///
/// Promise class: durable invariant. Any implementation preserving the narrow
/// route and guarded consumer keeps both directions green.
#[test]
fn carried_constructor_dispatch_is_load_bearing_without_widening_avail() {
    let (_, need, avail) = host_effect_seat_contract_of(
        ken_host::HostOpV1::ConsoleWrite,
        EffectSeatSlot::Argument(0),
    )
    .expect("ConsoleWrite stream seat contract");
    assert_eq!(need, EffectSeatNeed::ConstructorTag);
    assert!(
        !avail.admits(EffectSeatPhase::CarriedWord),
        "M3 must not turn the constructor-tag contract into a blanket carried availability"
    );

    let carried_stdout = || {
        run_console_fixture(&|symbols| {
            carried_console_stream_fixture(
                symbols,
                RuntimeExpr::Construct {
                    constructor: "ctor:prelude::Stream::Stdout".to_string(),
                    args: Vec::new(),
                },
            )
        })
    };
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    let (status, probe) = carried_stdout().expect("a carried Stdout reaches M3's dispatcher");
    assert_eq!((status, probe.calls), (41, 1));

    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::RemoveCarriedConstructorDispatch);
    let error =
        carried_stdout().expect_err("withdrawing only M3's route restores the original refusal");
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    assert!(
        error.to_string().contains(
            "seat Argument(0) of ConsoleWrite needs ConstructorTag, which it cannot observe in CarriedWord"
        ),
        "the route-withdrawal refusal must be the original production seat refusal: {error}"
    );
}

/// The guarded carried-constructor consumer is strictly one-sided.
///
/// MEASURED: wrong-tag, opaque, wrong-family, wrong-arity, and borrowed words
/// all compile through the carried constructor route, return the deterministic
/// carrier failure `-1`, and perform zero host calls. A valid carried `Stdout`
/// on the same fixture dispatches once and returns `41`.
///
/// CLAIMED: no non-matching carried word is marshalled at a `ConstructorTag`
/// seat, and refusal precedes every observable host effect.
///
/// THE GAP: the rows cover root identity and arity plus non-constructor carrier
/// classes. Positional child identity and arity are covered independently by
/// the `FsOpen` nested-dispatch control.
///
/// Promise class: durable invariant. Extensions may add new static identities;
/// every word outside the resulting exact table must retain this outcome.
#[test]
fn carried_constructor_dispatch_traps_non_matching_roots_before_host_dispatch() {
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);

    let (accepted, accepted_probe) = run_console_fixture(&|symbols| {
        carried_console_stream_fixture(
            symbols,
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::Stream::Stdout".to_string(),
                args: Vec::new(),
            },
        )
    })
    .expect("the positive carried Stream fixture lowers");
    assert_eq!((accepted, accepted_probe.calls), (41, 1));

    for (name, value) in [
        (
            "wrong-tag Bool",
            RuntimeExpr::Value(RuntimeValue::Bool(true)),
        ),
        (
            "opaque Bytes",
            RuntimeExpr::Value(RuntimeValue::Bytes(b"not a stream".to_vec())),
        ),
        (
            "opaque String",
            RuntimeExpr::Value(RuntimeValue::String("not a stream".to_string())),
        ),
        (
            "wrong-family constructor",
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::CreatePolicy::CreateNew".to_string(),
                args: Vec::new(),
            },
        ),
        (
            "wrong-arity Stream",
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::Stream::Stdout".to_string(),
                args: vec![RuntimeExpr::Value(RuntimeValue::Int(1.into()))],
            },
        ),
    ] {
        let (status, probe) = run_console_fixture(&move |symbols| {
            with_stream_dispatch_seed(carried_console_stream_fixture(symbols, value.clone()))
        })
        .unwrap_or_else(|error| panic!("{name}: the guarded route compiles: {error}"));
        assert_eq!(status, -1, "{name}: must take the deterministic trap");
        assert_eq!(probe.calls, 0, "{name}: must perform zero host calls");
    }

    // The root ingress is borrowed Bytes. The `Let` inserts the dispatch seed
    // at de Bruijn index 0, so index 1 remains the borrowed process input that
    // crosses the closure parameter into the constructor-tag seat.
    let (status, probe) = run_console_fixture(&|symbols| {
        with_stream_dispatch_seed(carried_console_stream_fixture(symbols, RuntimeExpr::Var(1)))
    })
    .expect("the borrowed carried-word row compiles through the guarded route");
    assert_eq!(
        status, -1,
        "borrowed input must take the deterministic trap"
    );
    assert_eq!(
        probe.calls, 0,
        "borrowed input must perform zero host calls"
    );
}

/// The nested `ResourceOpenMode` dispatcher checks its positional environment
/// before any `FsOpen` call.
///
/// MEASURED: `ResourceWriteCreate(CreateOrTruncate)` reaches the probe once with
/// wire tag 3. Holding the same root identity fixed while corrupting only the
/// child identity, child arity, or root arity returns `-1` with zero calls.
///
/// CLAIMED: the carried environment is positional data only, and every dynamic
/// instance must exactly match the planner's root/child identity and arity path
/// before marshalling.
///
/// THE GAP: this is the positional-child half of the one-sided dispatcher. The
/// root-family and opaque carrier classes are covered by the Console control.
///
/// Promise class: durable invariant. Adding another static policy path may add
/// a positive row; it must not change these mismatches into host calls.
#[test]
fn carried_constructor_dispatch_traps_wrong_positional_child_before_fs_open() {
    let valid = RuntimeExpr::Construct {
        constructor: "ctor:prelude::ResourceOpenMode::ResourceWriteCreate".to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: "ctor:prelude::CreatePolicy::CreateOrTruncate".to_string(),
            args: Vec::new(),
        }],
    };
    let (status, probe) = run_fs_open_fixture(&fs_open_carried_mode_fixture(valid))
        .expect("the valid nested carried mode lowers");
    assert_eq!(status, -1, "the probe refuses after observing the request");
    assert_eq!(
        probe,
        FsOpenWireProbe { calls: 1, mode: 3 },
        "the exact nested path dispatches once with its own wire tag"
    );

    for (name, mode) in [
        (
            "wrong positional child identity",
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::ResourceOpenMode::ResourceWriteCreate".to_string(),
                args: vec![RuntimeExpr::Construct {
                    constructor: "ctor:prelude::Stream::Stdout".to_string(),
                    args: Vec::new(),
                }],
            },
        ),
        (
            "wrong positional child arity",
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::ResourceOpenMode::ResourceWriteCreate".to_string(),
                args: vec![RuntimeExpr::Construct {
                    constructor: "ctor:prelude::CreatePolicy::CreateOrTruncate".to_string(),
                    args: vec![RuntimeExpr::Value(RuntimeValue::Int(1.into()))],
                }],
            },
        ),
        (
            "wrong root arity",
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::ResourceOpenMode::ResourceWriteCreate".to_string(),
                args: Vec::new(),
            },
        ),
    ] {
        let (status, probe) = run_fs_open_fixture(&fs_open_carried_mode_fixture(mode))
            .unwrap_or_else(|error| panic!("{name}: the guarded route compiles: {error}"));
        assert_eq!(status, -1, "{name}: must take the deterministic trap");
        assert_eq!(probe.calls, 0, "{name}: must perform zero host calls");
    }
}

/// Promise class: durable invariant. A private tag-1 Record that preserves
/// the root's or positional child's complete field layout refuses before the
/// host request. The unmodified fixture above is the legitimate constructor
/// control; each guard-deletion mutation must independently turn this red.
#[test]
fn a_private_record_at_either_host_wire_reader_refuses_before_fs_open() {
    let mode = RuntimeExpr::Construct {
        constructor: "ctor:prelude::ResourceOpenMode::ResourceWriteCreate".to_string(),
        args: vec![RuntimeExpr::Construct {
            constructor: "ctor:prelude::CreatePolicy::CreateOrTruncate".to_string(),
            args: Vec::new(),
        }],
    };
    for site in [PrivateResidualReaderSite::HostWireRoot,
        PrivateResidualReaderSite::HostWireChild] {
        let (result, guards) = with_private_reader_probe(site, false, || {
            run_fs_open_fixture(&fs_open_carried_mode_fixture(mode.clone()))
        });
        let (status, probe) = result.expect("the private reader fixture compiles");
        assert_eq!(status, -1, "{site:?}: private Record refuses at the reader");
        assert_eq!(probe.calls, 0, "{site:?}: must not dispatch an FsOpen request");
        assert!(!guards.is_empty(), "{site:?}: the injected reader must emit");
        assert!(guards.iter().all(|&calls| calls == 1),
            "{site:?}: one emitted class check per injected reader: {guards:?}");
        let (unprotected, removed) = with_private_reader_probe(site, true, || {
            run_fs_open_fixture(&fs_open_carried_mode_fixture(mode.clone()))
        });
        let (status_without_guard, without_guard) = unprotected.expect("guard-deletion fixture compiles");
        assert_eq!(status_without_guard, 47,
            "{site:?}: deleting its guard must reach the immediate fallthrough poison");
        assert_eq!(without_guard.calls, 0,
            "the poison is before host dispatch, not a stand-in host request");
        assert!(!removed.is_empty() && removed.iter().all(|&calls| calls == 0),
            "{site:?}: deleting this one reader's guard removes exactly its class call");
        // MEASURED: synthetic private Record refuses at -1 before either a
        // host call or a test-only fallthrough marker. Deleting just this
        // guard reaches 47 with the same injected record. CLAIMED: the guard
        // is the first refusal on this reader. THE GAP: a later tag check
        // would also refuse on these checked identities, so the poison is
        // placed before that check instead of inferring ordering from -1.
    }
}

/// **The framed lowering closure.** Each of the two things this release did is
/// removed in turn, and the exact refusal the frame names comes back.
///
/// MEASURED: with the carried capacity arm deleted, a carried capacity refuses
/// at its own seat naming `BufferAllocate`, `Argument(0)` and `ExactIntU64`.
/// With the eager all-argument projection restored, the same fixture refuses
/// again — at the same seat, from reply synthesis, because the capacity is
/// demanded as a template by a consumer that has no site-bound child for it.
/// Neither refusal is the generic specialized-only surface's, and the unmutated
/// fixture allocates.
///
/// CLAIMED: both halves of the release are load-bearing for the carried
/// capacity row.
///
/// THE GAP: a mutation proves the row depends on the code it removes; it does
/// not prove the code is *correct*. The phase pair is what carries correctness.
/// What this adds is that a future edit reverting either half cannot pass
/// quietly.
#[test]
fn removing_the_carried_capacity_arm_or_restoring_the_bulk_conversion_refuses_at_the_seat() {
    let carried = || {
        run_capacity_fixture(&|symbols| {
            carried_capacity_fixture(symbols, RuntimeExpr::Value(RuntimeValue::Int(8.into())))
        })
    };

    // ⛔ The positive control. Without it both refusals below are satisfied by
    // a fixture that never compiled at all.
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    let (allocated, probe) = carried().expect("the unmutated carried capacity allocates");
    assert_eq!(allocated, 41);
    assert_eq!(probe, CapacityWireProbe { calls: 1, capacity: 8 });

    for (mutation, what) in [
        (
            EffectSeatDispatchMutation::RemoveCarriedCapacityArm,
            "deleting the carried capacity arm",
        ),
        (
            EffectSeatDispatchMutation::RestoreBulkConversion,
            "restoring the eager all-argument projection",
        ),
    ] {
        set_effect_seat_dispatch_mutation(mutation);
        let error = carried()
            .map(|outcome| format!("{outcome:?}"))
            .expect_err(&format!("{what} must refuse the carried capacity"));
        let reason = format!("{error:?}");
        assert!(
            reason.contains("Argument(0)")
                && reason.contains("BufferAllocate")
                && reason.contains("ExactIntU64"),
            "{what}: the refusal must name the exact seat, operation and need; got {reason}"
        );
        assert!(
            !reason.contains("is a specialized-only surface"),
            "{what}: the refusal must not be the generic specialized-only surface's; got {reason}"
        );
    }

    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    carried().expect("the fixture allocates again once the mutation clears");
}

// ──────────────────────────────────────────────────────────────────────────
// RT-CONTSRC-PRODUCER-LOCAL AC-1, control family 4 -- the SPECIALIZED SIBLING.
//
// The carried source-machine `Match` repair added an arm to the seat's operand
// dispatch. This control is the other side of that change: it holds the
// SPECIALIZED selection path still selecting the right case and delivering its
// value, so the repair is measurably not a regression of the path it sits
// beside.
// ──────────────────────────────────────────────────────────────────────────

/// The selecting constructor, and the one the mutation swaps in.
///
/// Same arity and same field, differing ONLY in identity. A mutation that
/// also changed the shape would be red for a second reason and could not
/// isolate selection.
#[cfg(test)]
const AC1_SIBLING_SELECTED: &str = "ctor:fixture::AC1Sibling::One";
#[cfg(test)]
const AC1_SIBLING_UNSELECTED: &str = "ctor:fixture::AC1Sibling::Other";

/// The payload the selected arm binds and returns. Arbitrary, but positive so
/// it cannot collide with the signed planner-trap token for the closed default.
#[cfg(test)]
const AC1_SIBLING_PAYLOAD: i64 = 21;

#[cfg(test)]
fn ac1_sibling_default() -> RuntimeTrap {
    RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "ac1 specialized sibling default".to_string(),
    }
}

#[cfg(test)]
const AC1_SIBLING_CALLEE: &str = "fixture::ac1_sibling::sel";

/// `sel = \w -> match w { One x -> x }`, as a declared unit.
#[cfg(test)]
fn ac1_sibling_declaration() -> RuntimeDeclaration {
    RuntimeDeclaration {
        symbol: AC1_SIBLING_CALLEE.to_string(),
        kind: RuntimeDeclarationKind::Transparent {
            body: RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["w".to_string()],
                body: Box::new(RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![RuntimeMatchCase {
                        constructor: AC1_SIBLING_SELECTED.to_string(),
                        binders: 1,
                        // The BOUND child, not a constant: a body returning a
                        // literal would be green even if the projection were
                        // wrong.
                        body: RuntimeExpr::Var(0),
                    }],
                    default: ac1_sibling_default(),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                }),
            },
        },
        metadata: crate::RuntimeSymbolMetadata {
            lowerability: Some(crate::RuntimeLowerabilityStatus::Supported),
            ..crate::RuntimeSymbolMetadata::empty()
        },
    }
}

/// `ExitFailure(Call(DeclarationRef(sel), [<producer>(21)]))`, run as a whole
/// process, returning its exit code.
#[cfg(test)]
fn run_ac1_specialized_sibling(producer: &str) -> (i64, i64) {
    let declaration = ac1_sibling_declaration();
    let mut declarations = BTreeMap::new();
    declarations.insert(AC1_SIBLING_CALLEE, &declaration);
    let program = RuntimeExpr::Construct {
        constructor: crate::EXIT_FAILURE_CONSTRUCTOR.to_string(),
        args: vec![RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::DeclarationRef {
                symbol: AC1_SIBLING_CALLEE.to_string(),
            }),
            args: vec![RuntimeExpr::Construct {
                constructor: producer.to_string(),
                args: vec![RuntimeExpr::Value(RuntimeValue::Int(
                    AC1_SIBLING_PAYLOAD.into(),
                ))],
            }],
        }],
    };
    let compiled = compile_expr_into_module(
        new_jit_module().expect("JIT module"),
        "ac1_specialized_sibling",
        Linkage::Local,
        &program,
        &NativeSeedEnvironment::empty(crate::boundary_resource_profile::starter_smoke_profile()),
        declarations,
        None,
        true,
        None,
        Some(test_only_distinguished_root_join_plan()),
        None,
    )
    .expect("the specialized sibling fixture lowers");
    let default_identity = compiled
        .trap_catalog()
        .iter()
        .position(|trap| trap == &ac1_sibling_default())
        .and_then(|index| i64::try_from(index + 1).ok())
        .expect("the closed default belongs to this compiled plan's catalog");
    let default_status = -((default_identity
        << crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_SHIFT)
        | crate::cranelift_backend::compiled::ROOT_TRAP_TOKEN_TAG);
    let input = BorrowedFixtureValue {
        kind: 1,
        tag: 0,
        data: std::ptr::null(),
        len: 0,
    };
    let mut host_context = ();
    let invocation = RootIngressFixture {
        process_input: &input,
        host_context: (&mut host_context as *mut ()).cast(),
        capability: 0,
    };
    let status = compiled
        .run_with_profile(Some((&invocation as *const RootIngressFixture).cast()), crate::boundary_resource_profile::starter_smoke_profile())
        .expect("the specialized sibling fixture runs")
        .1
        .expect("the specialized sibling fixture returns an exit code");
    (status, default_status)
}

/// `AC-1` control family 4 -- a SPECIALIZED constructor scrutinee still selects
/// its case and delivers the bound child, end to end.
///
/// MEASURED: a whole-process fixture compiles and RUNS. With the selecting
/// producer the process exits `21` -- the payload the case body bound and
/// returned. With the producer swapped for a same-arity constructor the case
/// list does not name, it returns the match default's signed planner-trap token.
///
/// CLAIMED: the carried arm added to the source-machine `Match` operand
/// dispatch did not disturb specialized selection, projection, or delivery of
/// the selected value to the process boundary.
///
/// The pair is the control, and neither half is sufficient. `21` alone is
/// green under an implementation that ignores the case list and always takes
/// arm 0; `-4` alone is green under one that never selects anything. Only two
/// producers differing in NOTHING but constructor identity, landing on two
/// different outcomes, discriminate selection from both.
///
/// SCOPE -- what this does NOT establish, stated because the name invites
/// the stronger reading. This fixture is measured NOT to reach
/// `SourceContinuation::MatchScrutinee`: a closure or unit parameter bound to a
/// compile-time `Construct` template stays `Specialized(Lowered::Constructor)`
/// and its case is selected at COMPILE time, before the source machine's
/// operand dispatch runs. So this row must never be read as covering that
/// seat's `Specialized` arm -- it covers the specialized SELECTION PATH only.
/// The seat's arms are reached by a cross-unit carried producer, which no rig
/// in this crate supplies.
///
/// Promise class: durable invariant. It asserts a relation between two
/// producers and their outcomes, not a snapshot: any change preserving
/// select-and-deliver keeps both halves green, and any change breaking
/// selection reddens one.
#[test]
fn ac1_a_specialized_constructor_scrutinee_still_selects_and_delivers() {
    let (selected, selected_default) =
        run_ac1_specialized_sibling(AC1_SIBLING_SELECTED);
    assert_eq!(
        selected, AC1_SIBLING_PAYLOAD,
        "the selecting producer must reach the case body and deliver the child \
         it bound"
    );

    let (unselected, unselected_default) =
        run_ac1_specialized_sibling(AC1_SIBLING_UNSELECTED);
    assert_eq!(
        selected_default, unselected_default,
        "changing only the producer must not change the planned default identity"
    );
    assert_ne!(
        unselected, AC1_SIBLING_PAYLOAD,
        "DISCRIMINATOR: a producer the case list does not name must not reach \
         the selected arm's body. Equal here means selection is not keyed on \
         constructor identity at all"
    );
    assert_eq!(
        unselected, unselected_default,
        "the unselected producer must take the match's CLOSED DEFAULT, not a \
         trap, a neighbouring case, or a representation refusal"
    );
}

/// **`RT-CARRIER-BYTESPAN-OBSERVE` `AC-4` — the byte-span seat inventory,
/// pinned as the ALLOWED set rather than a forbidden list.**
///
/// **MEASURED:** the exact partition of every `BytesPointerLength` seat in the
/// contract into those whose `Avail` admits a carried word and those it does
/// not.
/// **CLAIMED:** the original `D5` pair, ABI-A2's carried append/rename seats,
/// ABI-S6's Mapping write payload, PX10 B2's Open Arg0 (F argv/null/live and
/// R-NODES) and Push Arg2/3 (native smoke, operation-pair and F rows),
/// BufferThaw Arg2 (carried thaw payload), ResolveName Arg0 (a name from a
/// program argument, `ken-cli`'s `rt_native_resolve_name_carried_name`), and
/// SystemUser Arg2, SystemGroup Arg2 and SystemUserGroups Arg0 (names from
/// program arguments, `ken-cli`'s `cat_system_accounts`) are activated, and no
/// others.
/// **THE GAP this closes:** a forbidden list only reddens on a seat someone
/// thought to name. This scans the authoritative population and asserts the
/// whole partition, so a new byte-span seat, or a later flip of one nobody
/// re-derived evidence for, reddens here even though this test never mentions
/// it.
///
/// The two inventories are the disposition itself, which IS the contract —
/// this is a normative compatibility vector, not a snapshot. Changing either
/// side takes a per-seat evidence decision, which is exactly the review this forces.
///
/// The `SPECIALIZED_ONLY` side is not a gap in the observer. `D5` measured the
/// original four and ABI-A2's real artifacts measure append, metadata, and
/// rename paths.
/// FsRename destination is the additional directly observed
/// carried span. PX10 B2's F argv/null/live rows witness carried Open Arg0;
/// native smoke, operation-pair and F rows independently witness carried Push
/// Arg2 and Arg3 by per-seat narrowing. Each synthesized `FileError` declares
/// `SiteOperand(0)`; that carried source-path use is projected through the
/// emitted helper without widening its direct-consumer availability.
///
/// Seats of a planned operation the native ABI still refuses form a third,
/// gated partition. ResourceStreamWrite has no byte-span seat, so this
/// partition is now empty; its table disposition is not an evidence claim.
#[test]
fn ac_4_byte_span_seats_are_activated_exactly_where_evidence_proved_them() {
    let mut either_phase = Vec::new();
    let mut specialized_only = Vec::new();
    let mut gated = Vec::new();
    for operation in CRANELIFT_HOST_EFFECT_CONSUMERS_V1 {
        // Past any real arity, so a seat stranded beyond a hole is found
        // rather than assumed absent — the same sweep width the gapless
        // contract test uses.
        let slots = (0..16u32)
            .map(EffectSeatSlot::Argument)
            .chain(std::iter::once(EffectSeatSlot::Capability));
        for slot in slots {
            let Some((_, need, avail)) = host_effect_seat_contract_of(operation, slot) else {
                continue;
            };
            if need != EffectSeatNeed::BytesPointerLength {
                continue;
            }
            // A planned operation the native ABI still refuses has no native
            // evidence to disposition its seats by. They are held apart, so
            // promoting the operation to `NativeTested` moves them into the
            // evidence partitions below and reddens until someone decides them.
            if operation.availability() != ken_host::HostOpAvailabilityV1::NativeTested {
                gated.push((operation, slot));
                continue;
            }
            if avail.admits(EffectSeatPhase::CarriedWord) {
                either_phase.push((operation, slot));
            } else {
                specialized_only.push((operation, slot));
            }
        }
    }
    assert_eq!(
        either_phase,
        vec![
            (ken_host::HostOpV1::ProcessPlanOpen, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::ProcessPlanPush, EffectSeatSlot::Argument(2)),
            (ken_host::HostOpV1::ProcessPlanPush, EffectSeatSlot::Argument(3)),
            (ken_host::HostOpV1::ResolveName, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::ConsoleWrite, EffectSeatSlot::Argument(1)),
            (ken_host::HostOpV1::FsWriteFile, EffectSeatSlot::Argument(2)),
            (ken_host::HostOpV1::FsAppendFile, EffectSeatSlot::Argument(1)),
            (ken_host::HostOpV1::FsRename, EffectSeatSlot::Argument(1)),
            (ken_host::HostOpV1::FsCreateSymbolicLink, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsCreateHardLink, EffectSeatSlot::Argument(1)),
            (
                ken_host::HostOpV1::MappingWriteView,
                EffectSeatSlot::Argument(2),
            ),
            (ken_host::HostOpV1::BufferThaw, EffectSeatSlot::Argument(2)),
            (ken_host::HostOpV1::SystemUser, EffectSeatSlot::Argument(2)),
            (ken_host::HostOpV1::SystemGroup, EffectSeatSlot::Argument(2)),
            (ken_host::HostOpV1::SystemUserGroups, EffectSeatSlot::Argument(0)),
        ],
        "the EITHER_PHASE byte-span inventory is not the evidence-backed set"
    );
    assert_eq!(
        specialized_only,
        vec![
            (ken_host::HostOpV1::FsReadFile, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsWriteFile, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsAppendFile, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsMetadata, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsOpenDirectory, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsReadLink, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsCreateDirectory, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsRemoveFile, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsRemoveDirectory, EffectSeatSlot::Argument(1)),
            (ken_host::HostOpV1::FsRename, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsCreateSymbolicLink, EffectSeatSlot::Argument(1)),
            (ken_host::HostOpV1::FsCreateHardLink, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsSetTimes, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsChangeOwner, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsEnterDirectory, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsChangeMode, EffectSeatSlot::Argument(0)),
            (ken_host::HostOpV1::FsOpen, EffectSeatSlot::Argument(0)),
        ],
        "a SPECIALIZED_ONLY byte-span seat lacks its evidence disposition"
    );
    assert_eq!(
        gated,
        vec![],
        "a byte-span seat of a natively refused operation is not the planned set"
    );
    // The exact comparisons above already pin the population and its size.
}

/// **`RT-CARRIER-BYTESPAN-OBSERVE` `AC-2` — the byte-span observation is
/// LOAD-BEARING for the row it greened, and the proof is committed rather than
/// run once.**
///
/// **MEASURED:** one carried-`Bytes` program at `ConsoleWrite`'s span seat
/// lowers, dispatches once and reaches its success value unmutated, and refuses
/// under [`EffectSeatDispatchMutation::RemoveCarriedByteSpanAvailability`] with
/// the exact pre-`D5` message — that seat, that operation, that need, that
/// observed phase.
/// **CLAIMED:** `D5`'s activation of `(ConsoleWrite, Argument(1))` is what makes
/// this program compile.
/// **THE GAP:** this is DETECTOR-side. It proves the row depends on the
/// availability `D5` granted; it does not prove the emitted span is *correct*.
/// The observer's own outcome controls carry that, and they are `D4`'s.
///
/// The mutation withdraws the availability rather than stubbing the observer,
/// so the refusal is raised by the real `Need` membership test. The assertion is
/// the whole sentence, never `is_err`: a program that refused for an unrelated
/// reason would satisfy `is_err` and say nothing about this seat.
#[test]
fn ac_2_withdrawing_the_byte_span_availability_restores_the_exact_original_refusal() {
    let carried_console_write = || {
        run_console_fixture(&|symbols| RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["payload".to_string()],
                body: Box::new(console_outcome_fixture(symbols, RuntimeExpr::Var(0))),
            }),
            args: vec![RuntimeExpr::Value(RuntimeValue::Bytes(b"probe".to_vec()))],
        })
    };

    // The green side RUNS, rather than merely lowering. An earlier draft used
    // the capacity rig, whose probe rejects every non-`BufferAllocate`
    // operation, so its `Ok` carried a `-1` result that `.expect` never looked
    // at -- a green side that proved only that lowering succeeded.
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    let (accepted, accepted_probe) = carried_console_write()
        .expect("`D5`: a carried byte span lowers at the seat `D5` activated");
    assert_eq!(
        (accepted, accepted_probe.calls),
        (41, 1),
        "`D5`: and the program dispatches once and reaches its success value"
    );

    set_effect_seat_dispatch_mutation(
        EffectSeatDispatchMutation::RemoveCarriedByteSpanAvailability,
    );
    let error = carried_console_write()
        .expect_err("withdrawing the byte-span availability must refuse the same program");
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);

    let reason = format!("{error:?}");
    assert!(
        reason.contains(
            "seat Argument(1) of ConsoleWrite needs BytesPointerLength, \
             which it cannot observe in CarriedWord"
        ),
        "the restored refusal must be the original one, whole: operation, slot, \
         need and observed phase; got {reason}"
    );
}

/// The `ConsoleWrite` analogue of [`capacity_outcome_fixture`]: it MATCHES on
/// the host result so both branches become an `Int` the compiled function can
/// return. A fixture returning the raw `HostResult` cannot be observed at all —
/// the value is not an `i64` — which is why the first draft of the control below
/// read `-1` on every run including its own baseline.
///
/// The error branch destructures `IOError::Other <code>` and returns the CODE,
/// so a refusal is observed as the exact resource code that produced it rather
/// than as "some error".
#[cfg(test)]
fn console_outcome_fixture(
    symbols: &crate::NativeProcessSymbols,
    payload: RuntimeExpr,
) -> RuntimeExpr {
    console_outcome_fixture_for_stream(
        symbols,
        RuntimeExpr::Construct {
            constructor: "ctor:prelude::Stream::Stdout".to_string(),
            args: Vec::new(),
        },
        payload,
    )
}

fn console_outcome_fixture_for_stream(
    symbols: &crate::NativeProcessSymbols,
    stream: RuntimeExpr,
    payload: RuntimeExpr,
) -> RuntimeExpr {
    RuntimeExpr::Match {
        scrutinee: Box::new(RuntimeExpr::Effect {
            bracket_acquire: None,
            family: "Console".to_string(),
            operation: ken_host::HostOpV1::ConsoleWrite,
            capability: None,
            args: vec![stream, payload],
        }),
        cases: vec![
            crate::RuntimeMatchCase {
                constructor: symbols.result_err.clone(),
                binders: 1,
                body: RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Var(0)),
                    cases: vec![crate::RuntimeMatchCase {
                        // `IOError::Other`, the last of the thirteen.
                        constructor: symbols.io_errors[12].clone(),
                        binders: 1,
                        body: px8n_failure(symbols, RuntimeExpr::Var(0)),
                    }],
                    default: RuntimeTrap {
                        code: RuntimeTrapCode::PatternMatchFailure,
                        message: "console error was not IOError::Other".to_string(),
                    },
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                },
            },
            crate::RuntimeMatchCase {
                constructor: symbols.result_ok.clone(),
                binders: 1,
                body: px8n_failure(symbols, RuntimeExpr::Value(RuntimeValue::Int(41.into()))),
            },
        ],
        default: RuntimeTrap {
            code: RuntimeTrapCode::PatternMatchFailure,
            message: "console result default".to_string(),
        },
        borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
    }
}

/// **`RT-CARRIER-BYTESPAN-OBSERVE` `D5` — the observer's two refusals reach the
/// program as TWO DISTINCT TYPED VALUES, with zero host dispatch.**
///
/// **MEASURED:** with the byte-span outcome forced to `1` and then to `2` after
/// the observer boundary, one carried-`Bytes` `ConsoleWrite` program returns the
/// two resource codes as `IOError::Other` payloads, the wire probe records zero
/// dispatches in both runs, and the unmutated program dispatches once and
/// succeeds.
/// **CLAIMED:** the separation `D3` built the bounds status for survives the
/// lowering layer and becomes a value a Ken program can discriminate.
/// **THE GAP:** this isolates the PROPAGATION layer. It is not evidence that
/// `D3` ever produces outcome `1` from a real out-of-bounds node — that witness
/// is `D6`'s and is still owed. Forcing the outcome is what lets this control
/// exist without one.
///
/// **Why this control had to be written.** The first `D5` candidate mapped both
/// refusals onto `reply_resource_error_tag`, which `ConsoleWrite` and
/// `FsWriteFile` do not accept, so `require_one_of_i64` rejected the reply and
/// both outcomes collapsed into the generic compiled-function failure. Zero host
/// dispatch still held, so the honest-looking half of the claim was true while
/// the visible half was not. `AC-2`'s valid-`Bytes` control cannot see this,
/// because it never makes the observer refuse.
#[test]
fn d5_the_two_byte_span_refusals_are_distinct_typed_values_without_dispatch() {
    let carried = || {
        run_console_fixture(&|symbols| RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["payload".to_string()],
                body: Box::new(console_outcome_fixture(symbols, RuntimeExpr::Var(0))),
            }),
            args: vec![RuntimeExpr::Value(RuntimeValue::Bytes(b"probe".to_vec()))],
        })
    };
    let run = |mutation| {
        set_effect_seat_dispatch_mutation(mutation);
        let outcome = carried();
        set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
        outcome.expect("the fixture lowers under every outcome")
    };

    // The BASELINE, and it is a required control rather than scene-setting.
    // Without it the two forced runs could differ from a baseline that was
    // already broken, and the first draft of this test did exactly that.
    let (accepted, accepted_probe) = run(EffectSeatDispatchMutation::Exact);
    assert_eq!(
        (accepted, accepted_probe.calls),
        (41, 1),
        "unmutated: the program must dispatch once and reach its success value"
    );

    let (bounds, bounds_probe) = run(EffectSeatDispatchMutation::ForceByteSpanOutcomeBounds);
    let (not_a_span, not_a_span_probe) =
        run(EffectSeatDispatchMutation::ForceByteSpanOutcomeNotASpan);

    // Zero host dispatch: the refusal is decided and answered before the wire.
    assert_eq!(
        (bounds_probe.calls, not_a_span_probe.calls),
        (0, 0),
        "a byte-span refusal must be answered with no host dispatch at all"
    );
    // The exact codes, as `IOError::Other` payloads. Asserted by value rather
    // than by inequality: a repair that made the two differ but carried the
    // wrong meanings would pass an inequality and be wrong.
    assert_eq!(
        (bounds, not_a_span),
        (RESOURCE_ERROR_INVALID_BOUNDS, RESOURCE_ERROR_MALFORMED_RESOURCE),
        "outcome 1 must arrive as InvalidBounds and outcome 2 as MalformedResource"
    );
    // And neither is the generic compiled-function failure, which is what a
    // reply the operation does not accept collapses into.
    assert!(
        bounds != -1 && not_a_span != -1,
        "a refusal collapsed into the generic failure instead of reaching a value"
    );
}

// `RT-EMITTER-EFFECTS-SPLIT` `D2` -- relocated verbatim from `control.rs`
// (their discriminated property is the seat-lifecycle completeness this
// module owns, per item 8's own D2 lead and this item's independently
// re-verified D0 finding: both use `EffectSeatVisitMutation`, the emitter's
// own type, not the planner's `EffectSeatPlanMutation`).
// The bracket's answer-taking variant stays an explicit import (a
// planning-domain fixture, not otherwise ambient here);
// `recursive_port_process_compiles` reaches `core::tests` (promoted from
// `control` at `RT-CONTROL-INTEGRATION-TESTS-SPLIT` D1) by qualified path;
// `set_effect_seat_visit_mutation`/`EffectSeatVisitMutation` need no import,
// already ambient via this file's own `use super::*` chain, same as every
// other test below that already names them.

/// **`RT-DECL-CLOSURE-PORT` `D7` — a visit that reads an effect occurrence
/// incompletely is rejected as that visit, and two visits cannot cover for each
/// other.**
///
/// ⭐⭐ **`OmitComplementary` is the masking discriminator, and it is the row
/// this control exists for.** It drops a DIFFERENT slot on each successive
/// visit, so across two visits the union of what was read is the complete
/// planned population while neither visit read it. A ledger that accumulated
/// claims per `(body, occurrence)` — which is exactly what `6a09ed68` did —
/// sees that complete union and accepts. Completeness asked per visit cannot:
/// the first incomplete visit refuses at its own close, so the union is never
/// formed.
///
/// The other four rows close the lifecycle around it: a duplicate inside one
/// visit, a group dropped instead of closed, and an observed phase reported as
/// the opposite of what the operand actually is.
///
/// MEASURED: the unmutated fixture compiles; each of the four perturbations
/// refuses it; it compiles again once the mutation clears.
///
/// CLAIMED: the group is the unit of completeness, its close is mandatory, and
/// the retained observed phase is checked against the seat's own `Avail`.
///
/// THE GAP: the phase row proves the observation is checked at the seat. It does
/// not prove the arm that later READS the operand is the one the claim was bound
/// to — the arms still read the bulk vector, and that binding lands with the
/// dispatch release.
#[test]
fn an_incomplete_duplicate_discarded_or_misobserved_visit_rejects() {
    use crate::cranelift_backend::lowering::core::tests::recursive_port_process_compiles;
    use crate::cranelift_backend::planning::governed_nested_resource_bracket_answering;
    let expr = governed_nested_resource_bracket_answering(3, crate::EXIT_SUCCESS_CONSTRUCTOR);
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    recursive_port_process_compiles(&expr)
        .expect("the unmutated bracket compiles, so the rows below are not vacuous");
    // RT-COMPMATCH moved BufferFreeze's two exact-Int seats to either-phase.
    // This bracket no longer has a strict seat whose observed phase can be
    // perturbed into a refusal. ConsoleRead's stream is strict once its
    // constructor dispatcher is withdrawn; use an independent checked process
    // object, without that dispatcher, for that one mutation.
    let strict_phase_fixture = || {
        let expr = RuntimeExpr::Let {
            value: Box::new(RuntimeExpr::Effect {
                bracket_acquire: None,
                family: "Console".to_string(),
                operation: ken_host::HostOpV1::ConsoleRead,
                capability: None,
                args: vec![
                    RuntimeExpr::Construct {
                        constructor: "ctor:prelude::Stream::Stdin".to_string(),
                        args: Vec::new(),
                    },
                    RuntimeExpr::Value(RuntimeValue::Int(4.into())),
                ],
            }),
            body: Box::new(RuntimeExpr::Construct {
                constructor: crate::EXIT_SUCCESS_CONSTRUCTOR.to_string(),
                args: Vec::new(),
            }),
        };
        emit_process_entrypoint_object_with_cranelift(&expr, "phase_count_strict_console_read")
            .map(|_| ())
    };
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::RemoveCarriedConstructorDispatch);
    let strict = strict_phase_fixture();
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    strict.expect("the strict-phase witness compiles without the dispatcher");
    for mutation in [
        EffectSeatVisitMutation::OmitComplementary,
        EffectSeatVisitMutation::DuplicateWithinVisit,
        EffectSeatVisitMutation::DiscardGroup,
        EffectSeatVisitMutation::PerturbObservedPhase,
    ] {
        set_effect_seat_visit_mutation(mutation);
        let refusal = if mutation == EffectSeatVisitMutation::PerturbObservedPhase {
            set_effect_seat_dispatch_mutation(
                EffectSeatDispatchMutation::RemoveCarriedConstructorDispatch,
            );
            let refusal = strict_phase_fixture();
            set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
            refusal
        } else {
            recursive_port_process_compiles(&expr)
        };
        set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
        let error = match refusal {
            Ok(()) => panic!("{mutation:?} left the seat lifecycle satisfied"),
            Err(error) => error.to_string(),
        };
        // The refusal must name a seat or a visit, and must never be the generic
        // specialized-only surface's.
        assert!(
            error.contains("seat"),
            "{mutation:?} was refused without naming a seat: {error}"
        );
        assert!(
            !error.contains("is a specialized-only surface"),
            "{mutation:?} fell through to the generic specialized-only refusal: {error}"
        );
    }
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    recursive_port_process_compiles(&expr)
        .expect("the bracket compiles again once the mutation clears");
}

/// **`RT-DECL-CLOSURE-PORT` `D7` — a discarded visit is refused BEFORE its body
/// is defined, and the whole-pass backstop still fires on its own.**
///
/// ⭐ **The artifact is refused either way; what this control is about is
/// WHEN.** The whole-pass close states the same law, but it runs after every
/// `define_function` — so a body that discarded a visit's claims is already in
/// the module when the contradiction is noticed. The body close asks the
/// question at the one boundary all four emitters traverse after finalization
/// and before definition.
///
/// ⛔ "Refused" alone would not show that. `defined == 0` is the load-bearing
/// half: a control asserting only the refusal passes identically whether the
/// gate sits before or after definition.
///
/// MEASURED: with a visit discarded the compile is refused by the body close and
/// **zero** bodies are defined; dropping a committed group after every body
/// close still rejects at the whole-pass close; and an unmutated compile passes
/// the body gate with bodies defined and groups closed.
///
/// CLAIMED: the body close is a real pre-definition gate, and it has not made
/// the whole-pass backstop dead.
///
/// ⭐ **Counterfactual, measured rather than argued:** with the `commit_body`
/// call removed from `commit_aggregate_events` — so the discarded visit is
/// caught only by the whole-pass backstop — this fixture defines **4** bodies
/// before the refusal, against **0** with the gate in place. That number is what
/// makes `defined == 0` a discrimination rather than a restatement of the
/// refusal.
///
/// THE GAP: `defined == 0` is measured on this fixture, whose first emitted body
/// contains an effect. It does not show a body with no effect in it could never
/// be defined ahead of a later defective one.
#[test]
fn a_discarded_visit_refuses_before_its_body_is_defined() {
    use crate::cranelift_backend::lowering::core::tests::recursive_port_process_compiles;
    use crate::cranelift_backend::lowering::units::{
        b2f_last_unit_emission, b2f_open_compile_attempt, b2f_units_declared_in_attempt,
    };
    use crate::cranelift_backend::planning::governed_nested_resource_bracket_answering;
    let expr = governed_nested_resource_bracket_answering(3, crate::EXIT_SUCCESS_CONSTRUCTOR);

    // A complete closed group passes the body gate, and bodies really are
    // defined on this route -- so the zero below is a change, not a constant.
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    let epoch = b2f_open_compile_attempt();
    recursive_port_process_compiles(&expr).expect("the unmutated bracket compiles");
    assert!(
        b2f_units_declared_in_attempt(epoch).is_some(),
        "the unmutated compile never reached the emission seam"
    );
    let (_, defined) = b2f_last_unit_emission();
    assert!(
        defined > 0,
        "no body is defined on this route even unmutated, so `defined == 0` below would be \
         vacuous"
    );

    // A discarded visit refuses AT THE BODY CLOSE, with nothing defined.
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::DiscardGroup);
    let epoch = b2f_open_compile_attempt();
    let refusal = recursive_port_process_compiles(&expr);
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    let error = match refusal {
        Ok(()) => panic!("a discarded visit was accepted"),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("before the body was defined") || error.contains("as function"),
        "the refusal is not the body close's: {error}"
    );
    assert!(
        b2f_units_declared_in_attempt(epoch).is_some(),
        "the discarded-visit compile never reached the emission seam, so `defined` below is a \
         stale reading rather than this compile's"
    );
    assert_eq!(
        b2f_last_unit_emission().1,
        0,
        "a body was defined despite the discarded visit, so the gate is not pre-definition"
    );

    // The whole-pass backstop still rejects independently.
    set_effect_seat_visit_mutation(
        EffectSeatVisitMutation::DropCommittedGroupBeforeGlobalClose,
    );
    let refusal = recursive_port_process_compiles(&expr);
    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    let error = match refusal {
        Ok(()) => panic!(
            "dropping a committed group after every body close was accepted, so the whole-pass \
             backstop is dead"
        ),
        Err(error) => error.to_string(),
    };
    assert!(
        error.contains("opened but") && error.contains("committed"),
        "the refusal is not the whole-pass opened-equals-committed one: {error}"
    );

    set_effect_seat_visit_mutation(EffectSeatVisitMutation::Exact);
    recursive_port_process_compiles(&expr)
        .expect("the bracket compiles again once the mutation clears");
}

/// ABI-A1 ConsoleRead: the reply child uses its own governed source kind.
///
/// The baseline compiles the real response recipe. The mutation passes the
/// identical `ResponseBytes` value through the scalar argument form, so arity
/// and runtime value shape stay fixed and only the ownership source is wrong.
#[test]
fn console_read_rejects_a_response_referent_misclassified_as_a_scalar() {
    let expr = RuntimeExpr::Effect {
        bracket_acquire: None,
        family: "Console".to_string(),
        operation: ken_host::HostOpV1::ConsoleRead,
        capability: None,
        args: vec![
            RuntimeExpr::Construct {
                constructor: "ctor:prelude::Stream::Stdin".to_string(),
                args: Vec::new(),
            },
            RuntimeExpr::Value(RuntimeValue::Int(2.into())),
        ],
    };
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    recursive_port_process_compiles(&expr)
        .expect("the correctly classified response child compiles");

    set_effect_seat_dispatch_mutation(
        EffectSeatDispatchMutation::HostResponseAsScalar,
    );
    let error = recursive_port_process_compiles(&expr)
        .expect_err("a scalar must not inherit the response referent's owner proof")
        .to_string();
    set_effect_seat_dispatch_mutation(EffectSeatDispatchMutation::Exact);
    assert!(
        error.contains("HostResponseReferent")
            && error.contains("different node"),
        "the refusal must come from exact child reconciliation: {error}"
    );
}

/// Promise class: transition sentinel. MEASURED: no host operation is
/// RepresentedUnavailable, and none is absent from
/// `CRANELIFT_HOST_EFFECT_CONSUMERS_V1`. CLAIMED: the native consumer roster
/// is the whole host operation inventory. THE GAP: this checks rosters, not
/// source-level execution. It retires when an operation lands
/// interpreter-first.
#[test]
fn every_host_operation_is_available_to_and_consumed_by_the_native_lane() {
    use std::collections::BTreeSet;
    let interpreter_only = BTreeSet::new();
    let unavailable = ken_host::HostOpV1::ALL
        .into_iter()
        .filter(|op| op.availability() == ken_host::HostOpAvailabilityV1::RepresentedUnavailable)
        .collect::<BTreeSet<_>>();
    assert_eq!(unavailable, interpreter_only, "exact RepresentedUnavailable population");
    let non_consumers = ken_host::HostOpV1::ALL
        .into_iter()
        .filter(|op| !CRANELIFT_HOST_EFFECT_CONSUMERS_V1.contains(op))
        .collect::<BTreeSet<_>>();
    assert_eq!(non_consumers, interpreter_only, "exact non-consumer population");
    assert_eq!(
        CRANELIFT_HOST_EFFECT_CONSUMERS_V1.len() + interpreter_only.len(),
        ken_host::HostOpV1::ALL.len(),
        "the consumer roster has no duplicate"
    );
}
