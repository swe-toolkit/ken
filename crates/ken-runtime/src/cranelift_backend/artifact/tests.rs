//! Exact JIT/object/ISA tests (RT-SPLIT §10.2a — "exact JIT/object/ISA tests
//! -> `artifact/tests.rs`").
//!
//! Moved verbatim from the residual facade's `mod tests` in slice 7. `super`
//! is `artifact`, so these reach `new_jit_module`/`new_object_module` as
//! ancestor-privates with zero widening. `verify_cranelift_function` is
//! LOWERING-owned (§10.2, Architect `evt_3tgaw9ws44fqg`), so it arrives
//! through the owner-adjacent adapter slice 5 landed beside its original --
//! the one adapter in this series that points lowering -> artifact rather than
//! artifact -> lowering. Test-only adapter reach is not a production DAG edge
//! in either direction (§10.3), which is why both can coexist without a cycle.

use crate::cranelift_backend::surface::LoweringCause;
use super::*;

use std::mem;

// Named directly from the cranelift crates rather than through `lowering`'s
// `pub(in crate::cranelift_backend)` re-exports. The facade supplied these to
// the moved bodies through a `use lowering::core::*` GLOB, which hid the edge;
// naming them at their origin keeps this file off `lowering` support entirely
// and so introduces no `artifact -> lowering` production edge (§10.3).
use cranelift_codegen::ir::{
    types, AbiParam, Function, InstBuilder, StackSlotData, StackSlotKind, UserFuncName,
};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{Linkage, Module};

// The two lowering-owned items these artifact-subject tests reach. Both are
// test-only adapter reach, which §10.3 states does NOT enter the production
// DAG in either direction -- the same sanctioned crossing as the three
// artifact adapters the lowering tests use, pointing the other way.
// Aliasing preserves the moved bodies' call tokens (AC-3).
use crate::cranelift_backend::lowering::require_i64_for_artifact_tests;
use crate::cranelift_backend::lowering::verify_cranelift_function_for_artifact_tests as verify_cranelift_function;

/// RT-NATIVE-STACK-OF-A-STATED-SIZE AC-3. Durable invariant: a frame that could step over
/// the guard of 1 MiB below a program's stack touches it on the way.
///
/// MEASURED: the instructions of three functions whose frames are 256 KiB, 768 KiB and 4
/// MiB. CLAIMED: from 512 KiB on a frame is touched at least every 512 KiB, and a smaller
/// one has no code for it. THE GAP: the instructions are read, not run, and the size of
/// the guard is the starter's.
#[cfg(target_arch = "x86_64")]
#[test]
fn a_frame_that_could_pass_the_guard_is_probed() {
    let isa = native_isa().expect("the native target");
    let code = |slot_bytes: u32| {
        let mut signature = cranelift_codegen::ir::Signature::new(isa.default_call_conv());
        signature.returns.push(AbiParam::new(types::I64));
        let mut ctx = cranelift_codegen::Context::new();
        ctx.func = Function::with_name_signature(UserFuncName::user(9, 0), signature);
        let mut builder_ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
        let slot = builder.create_sized_stack_slot(StackSlotData::new(
            StackSlotKind::ExplicitSlot,
            slot_bytes,
            3,
        ));
        let entry = builder.create_block();
        builder.switch_to_block(entry);
        let value = builder.ins().stack_load(types::I64, slot, 0);
        builder.ins().return_(&[value]);
        builder.seal_all_blocks();
        builder.finalize();
        ctx.set_disasm(true);
        let compiled = ctx.compile(&*isa, &mut Default::default()).expect("it compiles");
        compiled.vcode.clone().expect("its text")
    };
    let step = "524288";
    let small = code(256 * 1024);
    assert!(!small.contains(step) && !small.contains("stack_probe_loop"), "{small}");
    // Two steps, each with a write, and back.
    let middle = code(768 * 1024);
    assert_eq!(middle.matches(step).count(), 2, "{middle}");
    let large = code(4 * 1024 * 1024);
    assert!(large.contains("stack_probe_loop") && large.contains("guard_size=524288"), "{large}");
}

// Define-time capacity rows (x86-64): the two chain lengths straddle this
// shape's register-allocation limit, not a portable or exact threshold.
// The real object module exercises classification at definition. No Ken
// source row in CI reaches this refusal; the CLI entity-capacity tests cover
// propagation for their earlier refusal seam, not this define-time cause.
// Other define errors, including ImplLimitExceeded, remain Backend.
#[cfg(target_arch = "x86_64")]
mod define_size_capacity {
    use super::*;
    use crate::cranelift_backend::surface::define_native_function;
    use cranelift_codegen::Context;
    use cranelift_module::FuncId;

    fn add_chain(module: &mut impl Module, steps: usize) -> (FuncId, Context) {
        let mut signature = module.make_signature();
        signature.params.push(AbiParam::new(types::I64));
        signature.returns.push(AbiParam::new(types::I64));
        let id = module
            .declare_function("add_chain", Linkage::Local, &signature)
            .expect("declare add chain");
        let mut ctx = module.make_context();
        ctx.func = Function::with_name_signature(UserFuncName::user(9, id.as_u32()), signature);
        let mut builder_ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        builder.seal_block(entry);
        let mut sum = builder.block_params(entry)[0];
        for _ in 0..steps {
            sum = builder.ins().iadd_imm(sum, 1);
        }
        builder.ins().return_(&[sum]);
        builder.finalize();
        (id, ctx)
    }

    /// Durable invariant: a real define-time size refusal reports Capacity
    /// and names the rejected function, without pinning the threshold.
    #[test]
    fn over_limit_defines_as_named_capacity_refusal() {
        let mut module = new_object_module("define-over-limit").expect("object module");
        let (id, mut ctx) = add_chain(&mut module, 720_000);
        let name = ctx.func.name.to_string();
        let error = define_native_function(&mut module, id, &mut ctx)
            .expect_err("oversized chain must fail at definition");
        let reason = error.to_string();
        assert_eq!(error.code().as_str(), "N0002", "{reason}");
        assert_eq!(error.cause(), LoweringCause::Capacity);
        assert!(reason.contains("too large for Cranelift register allocation"), "{reason}");
        assert!(reason.contains(&name), "expected {name} in {reason}");
    }

    /// Durable invariant: an admitted function of the same shape still
    /// defines and computes its result.
    #[test]
    fn under_limit_defines_and_runs() {
        const STEPS: usize = 640_000;
        let mut object = new_object_module("define-under-limit").expect("object module");
        let (id, mut ctx) = add_chain(&mut object, STEPS);
        define_native_function(&mut object, id, &mut ctx).expect("under-limit object definition");
        drop(ctx);
        drop(object);

        let mut jit = new_jit_module().expect("JIT module");
        let (id, mut ctx) = add_chain(&mut jit, STEPS);
        define_native_function(&mut jit, id, &mut ctx).expect("under-limit JIT definition");
        jit.finalize_definitions().expect("finalize add chain");
        // SAFETY: the finalized function has the machine ABI and the one-i64
        // parameter / one-i64 return signature constructed by add_chain.
        let add: extern "C" fn(i64) -> i64 = unsafe { mem::transmute(jit.get_finalized_function(id)) };
        assert_eq!(add(0), STEPS as i64);
    }
}

/// Promise: durable invariant. MEASURED: a non-admission failure with an
/// empty refusal record leaves the driver at one attempt and no forced
/// origins. CLAIMED: only the lowerer's recorded scalar refusal retries.
/// GAP: the separate RecursiveBackedge operand pin establishes that this
/// particular lowerer error records no refusal.
#[test]
fn scalar_join_feedback_does_not_retry_unmarked_recursive_backedge() {
    let mut entered = 0;
    let (result, observed) = with_scalar_join_feedback_attempts(|| {
        compile_with_scalar_join_feedback(|words, refused| {
            entered += 1;
            assert!(words.refused.is_empty());
            assert!(refused.borrow().origins().is_empty());
            Err::<(), _>(crate::cranelift_backend::surface::unsupported(LoweringCause::PlannerInvariant,
                "RecursiveBackedge",
                "a carried word cannot mint a recursive-backedge control marker",
            ))
        })
    });
    assert_eq!(entered, 1);
    assert!(matches!(
        result,
        Err(CraneliftBackendError::Unsupported(_))
    ));
    assert_eq!(observed.len(), 1);
    assert_eq!(observed[0].attempts, 1);
    assert!(observed[0].forced_origins.is_empty());
    assert!(observed[0].refused_origins.is_empty());
}

/// Promise: durable invariant. SOURCE: the driver's own contract. MEASURED: the attempts
/// that the driver makes, and its answer, when foresight changed the plan and the attempt
/// then ends in an error without a refused join. CLAIMED: foresight cannot cost a program
/// its build or change the text of its refusal. GAP: the attempts are stand-ins; no Ken
/// program is known that needs the second one.
#[test]
fn foresight_is_given_up_when_the_build_ends_in_an_error() {
    let refusal = |reason: &'static str| {
        crate::cranelift_backend::surface::unsupported(
            LoweringCause::PlannerInvariant,
            "Join",
            reason,
        )
    };
    for builds_without in [true, false] {
        let mut told = Vec::new();
        let result = compile_with_scalar_join_feedback(|words, _| {
            told.push(words.foresees);
            assert!(words.refused.is_empty());
            if words.foresees {
                words.changed.set(true);
                return Err(refusal("with foresight"));
            }
            if builds_without {
                Ok(())
            } else {
                Err(refusal("without it"))
            }
        });
        assert_eq!(told, [true, false]);
        match result {
            Ok(()) => assert!(builds_without),
            Err(error) => {
                assert!(!builds_without);
                assert!(error.to_string().contains("without it"), "{error}");
            }
        }
    }
}

/// What each attempt was told: whether it foresees refusals, and the joins planned as words.
type Told = Vec<(bool, Vec<u32>)>;

/// Runs the driver over the stand-in `attempt` and lists what each attempt was told. The
/// attempt gets its number, from 1.
fn attempts_of(
    mut attempt: impl FnMut(
        usize,
        &WordJoins,
        &mut ScalarJoinRefusals,
    ) -> Result<(), CraneliftBackendError>,
) -> (Told, Result<(), CraneliftBackendError>) {
    let mut told = Told::new();
    let result = compile_with_scalar_join_feedback(|words, refusals| {
        let joins = words.refused.iter().map(|join| join.ticket_body_ordinal());
        told.push((words.foresees, joins.collect()));
        assert!(
            told.len() < 9,
            "the driver does not come to an end: {told:?}"
        );
        attempt(told.len(), words, &mut refusals.borrow_mut())
    });
    (told, result)
}

fn refused_shape(reason: &'static str) -> CraneliftBackendError {
    crate::cranelift_backend::surface::unsupported(LoweringCause::PlannerInvariant, "Join", reason)
}

/// Promise: durable invariant, for this row and the three after it. SOURCE: the driver's own
/// contract. MEASURED: what each attempt is told and the driver's answer, where an attempt
/// names a branch as its last resort. CLAIMED: a program that builds without that branch
/// makes the attempts that it made before, and a refusal is final only after the branch was
/// joined first. GAP: the attempts are stand-ins. `rt_native_fold_over_a_runtime_tree`
/// has the programs, in `a_computed_number_under_a_chosen_list`.
#[test]
fn a_last_resort_is_not_read_when_the_attempt_succeeds() {
    let (told, result) = attempts_of(|_, _, refusals| {
        refusals.record_last_resort(StaticOriginId::for_test(5));
        Ok(())
    });
    assert_eq!(told, [(true, vec![])]);
    result.expect("the attempt succeeded");
}

/// The attempt that refused a join has emitted stand-ins, so the branch that it met after
/// them names nothing: not for the next attempt, and not when the same join is refused again.
#[test]
fn a_last_resort_counts_for_nothing_beside_a_refused_join() {
    let (told, result) = attempts_of(|_, _, refusals| {
        refusals.record(StaticOriginId::for_test(3), refused_shape("the join"));
        refusals.record_last_resort(StaticOriginId::for_test(5));
        Err(refused_shape("the branch"))
    });
    assert_eq!(told, [(true, vec![]), (true, vec![3])]);
    let error = result
        .expect_err("the join is refused in both attempts")
        .to_string();
    assert!(error.contains("the join"), "{error}");
}

/// A plan without foresight may build the program as it is, so that is tried first.
#[test]
fn a_last_resort_waits_until_foresight_is_given_up() {
    let (told, result) = attempts_of(|number, words, refusals| {
        if number == 3 {
            return Ok(());
        }
        words.changed.set(words.foresees);
        refusals.record_last_resort(StaticOriginId::for_test(5));
        Err(refused_shape("the branch"))
    });
    assert_eq!(told, [(true, vec![]), (false, vec![]), (false, vec![5])]);
    result.expect("the third attempt succeeded");
}

#[test]
fn a_last_resort_that_was_joined_already_leaves_the_refusal() {
    let (told, result) = attempts_of(|_, _, refusals| {
        refusals.record_last_resort(StaticOriginId::for_test(5));
        Err(refused_shape("the branch"))
    });
    assert_eq!(told, [(true, vec![]), (true, vec![5])]);
    let error = result.expect_err("both attempts are refused").to_string();
    assert!(error.contains("the branch"), "{error}");
}

/// Promise: durable invariant. SOURCE: `refuses_the_program`. MEASURED: the attempts and
/// the answer after an error of every kind in the first attempt, and after every cause that
/// the rule looks at. Foresight changed the plan, and a second attempt would succeed.
/// CLAIMED: foresight costs no program its build, and a second start hides no error of
/// the compiler, of its target or of a resource. GAP: the attempts are stand-ins, and the
/// last three kinds come only from running a program, so no attempt gives them today.
/// `rt_parity_native` puts real faults into finished bodies.
#[test]
fn only_a_refusal_of_the_program_begins_again_without_foresight() {
    use crate::cranelift_backend::surface::{backend_module, unsupported};
    use LoweringCause::{
        Admission, Backend, Capacity, FinishedCode, Fragment, PlannerInvariant, ResourceEnforcement,
    };
    let text = || "the first attempt".to_string();
    let module = |cause| backend_module(cause, text());
    let shape = |cause| unsupported(cause, "Join", text());
    let cases = [
        (shape(Fragment), true),
        (shape(Capacity), true),
        (shape(PlannerInvariant), true),
        (CraneliftBackendError::ResidualRepresentationRequired { site: "Join" }, true),
        (module(Fragment), true),
        (module(Capacity), true),
        (module(PlannerInvariant), false),
        (module(FinishedCode), false),
        (module(Admission), false),
        (module(Backend), false),
        (module(ResourceEnforcement), false),
        (backend(BackendFailure::PlannerInvariant(text())), false),
        (backend(BackendFailure::Verifier(text())), false),
        (backend(BackendFailure::Target(text())), false),
        (backend(BackendFailure::NativeResultDecode { token: 7 }), false),
        (
            CraneliftBackendError::CapacityExhausted(ken_host::CapacityExhaustedV1 {
                scope: ken_host::CapacityScopeV1::Runtime,
                resource: ken_host::CapacityResourceV1::InvocationEpochs,
                limit: 1,
                requested: 2,
            }),
            false,
        ),
        (
            CraneliftBackendError::SelectedCallIntegrity(
                ken_host::SelectedCallIntegrityFaultV1::Spent,
            ),
            false,
        ),
        (
            CraneliftBackendError::ProfileMismatch(
                crate::boundary_activation::InvocationEpochProfileMismatchV2 {
                    authorized: 1,
                    attempted: 2,
                },
            ),
            false,
        ),
    ];
    let mut wrong = Vec::new();
    for (error, begins_again) in cases {
        let mut attempts = 0;
        let result = compile_with_scalar_join_feedback(|words, _| {
            attempts += 1;
            if words.foresees {
                words.changed.set(true);
                return Err(error.clone());
            }
            Ok(())
        });
        let expected = if begins_again { (2, Ok(())) } else { (1, Err(error.clone())) };
        if (attempts, result) != expected {
            wrong.push(format!("{error:?}: {attempts} attempts, expected {}", expected.0));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn px8i_jit_and_object_construct_identical_local_helper_clif() {
    let mut jit = new_jit_module().expect("JIT module constructs");
    let jit_clif = crate::native_int_clif::capture_native_int_local_graph(&mut jit)
        .expect("JIT local helper graph emits");
    let mut object =
        new_object_module("px8i-local-helper-identity").expect("object module constructs");
    let object_clif = crate::native_int_clif::capture_native_int_local_graph(&mut object)
        .expect("object local helper graph emits");
    assert_eq!(jit_clif, object_clif);
    assert!(!jit_clif.is_empty());
    // Rework (Q-RESIDUE, 2026-07-21): the bare `5` was unverified
    // provenance. Grounded against `emit_native_int_local_graph`, which
    // calls exactly eight `define_*` helpers (resolve, grow, intern, compare,
    // narrow, export, export-parts, binop); `capture_native_int_local_graph` joins
    // their captured CLIF bodies with "-- helper --", so N helpers yield
    // N-1 separators. This is a fixed property of the compiler's own
    // small, deliberately-enumerated local-helper set, not an external or
    // growable corpus -- pinning it here catches a helper silently
    // failing to emit a body.
    const LOCAL_HELPER_COUNT: usize = 8;
    assert_eq!(
        jit_clif.matches("-- helper --").count(),
        LOCAL_HELPER_COUNT - 1,
        "expected all {LOCAL_HELPER_COUNT} native-Int local helpers (resolve, grow, intern, compare, narrow, export, export-parts, binop) to emit a captured CLIF body"
    );
}

/// **`RT-FNSPLIT-B2F` `AC-8`(b) — the native-`Int` module's DECLARED inventory
/// is exactly ten functions, pinned as a SET rather than as a count.**
///
/// ⭐ **The completed carrier export path measures *"8 definitions / 10
/// declarations,
/// Θ(1) per native module"* and says the definitions are already pinned
/// (`LOCAL_HELPER_COUNT`, above) while ⛔ **the declarations are genuinely
/// unpinned.** This is that pin.
///
/// ## Why a set and not the number 10
///
/// ⛔ A count is satisfied by any ten names, so swapping a helper for a
/// different import keeps it green. `pin-a-property` §5: assert the **exact
/// permitted inventory**, so that *any* addition reddens — including one nobody
/// imagined — and so that a removal reddens as the same failure rather than as a
/// different one.
///
/// ⚠ **And the two linkages are asserted separately on purpose.** `malloc` and
/// `free` are `Import`s the host supplies; the eight helpers are `Local`
/// definitions this module owns. Collapsing them into one name set would accept
/// a helper silently demoted to an import — which is precisely how a body that
/// stopped being emitted would look from a name census.
///
/// **MEASURED:** the `(name, linkage)` pairs `ModuleDeclarations::get_functions`
/// reports for a module that has had the native-`Int` local graph emitted into
/// it, and nothing else.
/// **CLAIMED:** `emit_native_int_local_graph` declares exactly this inventory.
/// **THE GAP:** ⚠ that the population is **program-independent** is *not*
/// measured here — it is the structural guarantee `AC-8`(c) records, namely that
/// `emit_native_int_local_graph` takes no program-derived parameter, so the
/// compiler forbids that growth mode. ⛔ `AC-8` explicitly says to add no test
/// for it, and this is not one.
///
/// Promise class: **normative compatibility vector** — these are the symbols the
/// native-`Int` ABI publishes into every module, and changing one is a contract
/// decision, not a refactor.
#[test]
fn b2f_ac8_the_native_int_module_declares_exactly_its_ten_functions() {
    let mut module = new_jit_module().expect("JIT module constructs");
    crate::native_int_clif::emit_native_int_local_graph(&mut module, false)
        .expect("local helper graph emits");

    let declared = native_int_declared_inventory(&module);

    assert_eq!(
        declared,
        vec![
            ("free".to_string(), Linkage::Import),
            ("ken_native_int_binop_local".to_string(), Linkage::Local),
            ("ken_native_int_compare_local".to_string(), Linkage::Local),
            ("ken_native_int_export_local".to_string(), Linkage::Local),
            (
                "ken_native_int_export_parts_local".to_string(),
                Linkage::Local,
            ),
            ("ken_native_int_grow_local".to_string(), Linkage::Local),
            ("ken_native_int_intern_local".to_string(), Linkage::Local),
            ("ken_native_int_narrow_local".to_string(), Linkage::Local),
            ("ken_native_int_resolve_local".to_string(), Linkage::Local),
            ("malloc".to_string(), Linkage::Import),
        ],
        "the native-Int module's declared inventory moved; the `10 declarations` \
         is a claim about THIS set, not about the number"
    );
}

/// ⭐ **The positive control for the inventory pin — it proves the enumeration
/// OBSERVES declarations rather than returning a constant.**
///
/// ⚠ **A negative check passes for any reason** (`pin-a-property` §6), and an
/// inventory assertion is a negative check: "nothing else is declared" is green
/// on a harness that reports nothing at all. So feed the same enumerator a
/// module that genuinely has more in it — the boundary-value graph emitted
/// beside the native-`Int` one — and require it to **see the difference**.
///
/// ⛔ This is deliberately not a second copy of the expected list: it asserts a
/// **relation** (strict superset, and strictly larger) so it stays true when
/// either emitter legitimately changes its own population. ⚠ It therefore says
/// nothing about *which* extra symbols appeared, which is the sibling emitter's
/// obligation and not this file's.
#[test]
fn b2f_ac8_the_inventory_enumerator_sees_a_second_emitters_declarations() {
    let mut native_only = new_jit_module().expect("JIT module constructs");
    crate::native_int_clif::emit_native_int_local_graph(&mut native_only, false)
        .expect("local helper graph emits");
    let native_inventory = native_int_declared_inventory(&native_only);

    let mut both = new_jit_module().expect("JIT module constructs");
    let graph = crate::native_int_clif::emit_native_int_local_graph(&mut both, false)
        .expect("local helper graph emits");
    let plan = crate::boundary_emission_plan::BoundaryEmissionPlan::derive();
    crate::boundary_value_clif::emit_boundary_value_local_graph(&mut both, &graph, &plan)
        .expect("boundary-value graph emits");
    let both_inventory = native_int_declared_inventory(&both);

    // Non-vacuity, stated before the comparison: the instrument reported
    // something at all, and the two runs are not the same run.
    assert!(!native_inventory.is_empty());
    assert!(
        both_inventory.len() > native_inventory.len(),
        "the enumerator did not see the second emitter's declarations, so the \
         inventory pin above is green for an unknown reason"
    );
    for entry in &native_inventory {
        assert!(
            both_inventory.contains(entry),
            "emitting a second graph dropped `{}` from the declared inventory",
            entry.0
        );
    }
}

/// Every function a module declares, as sorted `(name, linkage)` pairs.
///
/// ⛔ Read from `ModuleDeclarations`, which is what the module actually holds —
/// ⛔ **not** from the source text of the emitter, and not from the `FuncId`s
/// the emitter happened to return. An emitter that declared an eleventh function and
/// forgot to mention it in its return type is exactly the case this must catch.
fn native_int_declared_inventory<M: Module>(module: &M) -> Vec<(String, Linkage)> {
    let mut declared = module
        .declarations()
        .get_functions()
        .map(|(id, decl)| (decl.linkage_name(id).into_owned(), decl.linkage))
        .collect::<Vec<_>>();
    // ⚠ Sorted by NAME only — `Linkage` is not `Ord`, and sorting on it would
    // make the expected order depend on a foreign enum's declaration order.
    declared.sort_by(|left, right| left.0.cmp(&right.0));
    declared
}

#[test]
fn px8i_local_helpers_reject_invalid_zero_stale_and_wrong_arena_slots() {
    let mut module = new_jit_module().expect("JIT module constructs");
    let helpers = crate::native_int_clif::emit_native_int_local_graph(&mut module, false)
        .expect("local helper graph emits");
    let pointer = module.target_config().pointer_type();

    let mut mint_signature = module.make_signature();
    mint_signature.params.push(AbiParam::new(pointer));
    mint_signature.returns.push(AbiParam::new(types::I64));
    let mint_id = module
        .declare_function("px8i_mint_probe", Linkage::Local, &mint_signature)
        .expect("mint probe declares");
    let mut mint_context = module.make_context();
    mint_context.func =
        Function::with_name_signature(UserFuncName::user(2, mint_id.as_u32()), mint_signature);
    let intern = module.declare_func_in_func(helpers.intern, &mut mint_context.func);
    let mut frontend = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut mint_context.func, &mut frontend);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let arena = builder.block_params(entry)[0];
        let limbs =
            builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 3));
        let zero = builder.ins().iconst(types::I64, 0);
        let one = builder.ins().iconst(types::I64, 1);
        builder.ins().stack_store(zero, limbs, 0);
        builder.ins().stack_store(one, limbs, 8);
        let output =
            builder.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 16, 3));
        let limbs = builder.ins().stack_addr(pointer, limbs, 0);
        let output_pointer = builder.ins().stack_addr(pointer, output, 0);
        let two = builder.ins().iconst(types::I64, 2);
        let call = builder
            .ins()
            .call(intern, &[arena, zero, limbs, two, output_pointer]);
        let status = builder.inst_results(call)[0];
        require_i64_for_artifact_tests(&mut builder, status, 0);
        let slot = builder.ins().stack_load(types::I64, output, 8);
        builder.ins().return_(&[slot]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    verify_cranelift_function(&mint_context.func, module.isa()).expect("mint verifies");
    module
        .define_function(mint_id, &mut mint_context)
        .expect("mint defines");

    let mut check_signature = module.make_signature();
    check_signature.params.push(AbiParam::new(pointer));
    check_signature.params.push(AbiParam::new(types::I64));
    check_signature.params.push(AbiParam::new(types::I64));
    check_signature.returns.push(AbiParam::new(types::I64));
    let check_id = module
        .declare_function("px8i_slot_probe", Linkage::Local, &check_signature)
        .expect("slot probe declares");
    let mut check_context = module.make_context();
    check_context.func =
        Function::with_name_signature(UserFuncName::user(2, check_id.as_u32()), check_signature);
    let compare = module.declare_func_in_func(helpers.compare, &mut check_context.func);
    let mut frontend = FunctionBuilderContext::new();
    {
        let mut builder = FunctionBuilder::new(&mut check_context.func, &mut frontend);
        let entry = builder.create_block();
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);
        let params = builder.block_params(entry).to_vec();
        let eq = builder.ins().iconst(types::I64, 0);
        let call = builder.ins().call(
            compare,
            &[params[0], eq, params[1], params[2], params[1], params[2]],
        );
        let status = builder.inst_results(call)[0];
        builder.ins().return_(&[status]);
        builder.seal_all_blocks();
        builder.finalize();
    }
    verify_cranelift_function(&check_context.func, module.isa()).expect("check verifies");
    module
        .define_function(check_id, &mut check_context)
        .expect("check defines");
    module
        .finalize_definitions()
        .expect("probe module finalizes");

    let mint = module.get_finalized_function(mint_id);
    let check = module.get_finalized_function(check_id);
    let mint =
        unsafe { mem::transmute::<_, extern "C" fn(*mut crate::NativeIntArenaV1) -> u64>(mint) };
    let check = unsafe {
        mem::transmute::<_, extern "C" fn(*mut crate::NativeIntArenaV1, u64, u64) -> i64>(check)
    };
    let mut first = crate::NativeIntArenaV1::default();
    let mut second = crate::NativeIntArenaV1::default();
    let slot = mint(&mut first);
    assert_ne!(slot, 0);
    assert_eq!(check(&mut first, crate::NATIVE_INT_BIG_TAG_V1, slot), 1);
    assert_eq!(check(&mut first, crate::NATIVE_INT_BIG_TAG_V1, 0), -1);
    assert_eq!(check(&mut second, crate::NATIVE_INT_BIG_TAG_V1, slot), -1);
    assert_eq!(check(&mut first, 9, slot), -1);
}

/// The arena's header, and the word behind it in which the counting graph counts.
#[repr(C)]
#[derive(Default)]
struct CountingArena {
    header: crate::NativeIntArenaV1,
    buckets: u64,
}

/// Interning looks at a number of buckets that does not grow with the integers
/// already there, for three kinds of sequences. In two of them the integers differ
/// only in the high bits of their last limb.
///
/// Promise class: durable invariant. The bounds hold for any table that is at most
/// half full and any hash that spreads these sequences; they do not state the
/// counts of this one. MEASURED: buckets looked at by the emitted search and by the
/// emitted growth. CLAIMED: a loop over large integers takes a time that grows with
/// its steps. GAP: a sequence chosen against the hash is outside.
#[test]
fn interning_looks_at_few_buckets_however_many_integers_there_are() {
    const MANY: u64 = 8_192;
    let mut module = new_jit_module().expect("JIT module constructs");
    let helpers =
        crate::native_int_clif::emit_native_int_local_graph_that_counts_buckets(&mut module)
            .expect("counting helper graph emits");
    module
        .finalize_definitions()
        .expect("counting module finalizes");
    type Intern = extern "C" fn(*mut CountingArena, u64, *const u64, u64, *mut [u64; 2]) -> i64;
    type Resolve = extern "C" fn(*mut CountingArena, u64, u64, *mut [u64; 4]) -> i64;
    let intern: Intern = unsafe { mem::transmute(module.get_finalized_function(helpers.intern)) };
    let resolve: Resolve =
        unsafe { mem::transmute(module.get_finalized_function(helpers.resolve)) };
    let slot_of = |arena: &mut CountingArena, (sign, limbs): &(u64, Vec<u64>)| {
        let mut pair = [u64::MAX; 2];
        let len = limbs.len() as u64;
        assert_eq!(intern(arena, *sign, limbs.as_ptr(), len, &mut pair), 0);
        assert_eq!(pair[0], crate::NATIVE_INT_BIG_TAG_V1);
        pair[1]
    };

    let families: [(&str, fn(u64) -> (u64, Vec<u64>)); 3] = [
        ("consecutive from 2^64", |at| (0, vec![at, 1])),
        ("step 2^104", |at| (0, vec![0, (at + 1) << 40])),
        ("step -2^172", |at| (1, vec![0, 0, (at + 1) << 44])),
    ];
    let mut slow = Vec::new();
    for (family, integer) in families {
        let fill = |many: u64| {
            let mut arena = CountingArena::default();
            for at in 0..many {
                assert_eq!(slot_of(&mut arena, &integer(at)), at + 1, "{family}");
            }
            arena
        };
        let half = fill(MANY / 2).buckets;
        let mut arena = fill(MANY);
        let whole = arena.buckets;
        assert!(half >= MANY / 2, "{family}: {half} buckets are too few");
        if 2 * whole > 5 * half || whole > 6 * MANY {
            slow.push((family, half, whole));
        }

        for at in 0..MANY {
            let (sign, limbs) = integer(at);
            let mut view = [u64::MAX; 4];
            let tag = crate::NATIVE_INT_BIG_TAG_V1;
            assert_eq!(resolve(&mut arena, tag, at + 1, &mut view), 0);
            assert_eq!(view[..2], [sign, limbs.len() as u64], "{family}");
            // SAFETY: the view names the limbs of an entry that the arena still owns.
            let stored =
                unsafe { std::slice::from_raw_parts(view[2] as *const u64, limbs.len()) };
            assert_eq!(stored, limbs, "{family}");
            assert_eq!(slot_of(&mut arena, &(sign, limbs)), at + 1, "{family}");
        }
        assert_eq!(arena.header.len() as u64, MANY, "{family}");
    }
    assert!(
        slow.is_empty(),
        "buckets for {} and for {MANY} integers: {slow:?}",
        MANY / 2
    );
}

/// The emitted comparison reads the integers and not their slots.
///
/// Compiled code interns a large integer again when it reads one from a boundary
/// word, so equal operands of a program have one slot. Here an entry is overwritten
/// after its slot was given, which puts the operands into two.
///
/// Promise class: durable invariant. MEASURED: the answers of the emitted helper for
/// `eq_int` and `leq_int` on every ordered pair of a few large integers, whose two
/// payloads are asserted to differ. CLAIMED: its order is that of the integers,
/// whatever slots hold them. GAP: a fixed set of integers of up to three limbs.
#[test]
fn a_comparison_of_two_slots_reads_the_integers_in_them() {
    use crate::{RuntimeIntV1, Sign};

    type Arena = crate::NativeIntArenaV1;
    type Intern = extern "C" fn(*mut Arena, u64, *const u64, u64, *mut [u64; 2]) -> i64;
    type Resolve = extern "C" fn(*mut Arena, u64, u64, *mut [u64; 4]) -> i64;
    type Compare = extern "C" fn(*mut Arena, u64, u64, u64, u64, u64) -> i64;

    let mut module = new_jit_module().expect("JIT module constructs");
    let helpers = crate::native_int_clif::emit_native_int_local_graph(&mut module, false)
        .expect("local helper graph emits");
    module.finalize_definitions().expect("helpers finalize");
    let intern: Intern = unsafe { mem::transmute(module.get_finalized_function(helpers.intern)) };
    let resolve: Resolve =
        unsafe { mem::transmute(module.get_finalized_function(helpers.resolve)) };
    let compare: Compare =
        unsafe { mem::transmute(module.get_finalized_function(helpers.compare)) };

    let integers = [Sign::NonNegative, Sign::Negative].into_iter().flat_map(|sign| {
        let magnitudes = [vec![5, 1], vec![6, 1], vec![5, 2], vec![5, 1, 1]];
        magnitudes.map(|limbs| RuntimeIntV1::from_canonical_parts(sign, limbs))
    });
    let integers = integers.collect::<Vec<_>>();
    let big = crate::NATIVE_INT_BIG_TAG_V1;
    for a in &integers {
        for b in &integers {
            let mut arena = Arena::default();
            let mut slot_of = |integer: &RuntimeIntV1, first_limb: u64| {
                let (sign, mut limbs) = integer.canonical_sign_and_limbs();
                let own = std::mem::replace(&mut limbs[0], first_limb);
                let (len, mut pair) = (limbs.len() as u64, [u64::MAX; 2]);
                assert_eq!(intern(&mut arena, sign, limbs.as_ptr(), len, &mut pair), 0);
                let mut view = [u64::MAX; 4];
                assert_eq!(resolve(&mut arena, pair[0], pair[1], &mut view), 0);
                assert_eq!((pair[0], &view[..2]), (big, &[sign, len][..]));
                // SAFETY: the view names the limbs of an entry that the arena owns.
                unsafe { *(view[2] as *mut u64) = own };
                pair[1]
            };
            // No integer above has these first limbs, so neither slot is found again.
            let (left, right) = (slot_of(a, 1), slot_of(b, 2));
            assert_ne!(left, right, "{a} and {b} are in two slots");
            let order = a.exact_cmp(b);
            let answers = [0, 1].map(|op| compare(&mut arena, op, big, left, big, right));
            let expected = [order.is_eq(), order.is_le()].map(i64::from);
            assert_eq!(answers, expected, "{a} = {b} and {a} <= {b}");
        }
    }
}

/// The emitted `binop` division, called directly on exact operand pairs.
///
/// Promise class: durable invariant. The law holds for any division algorithm
/// that truncates toward zero.
///
/// MEASURED: for each pair `(a, b)` with `b` nonzero, `q` and `r` from the
/// emitted helper satisfy `q * b + r = a`, `|r| < |b|`, and `r` is zero or has
/// the sign of `a`. For `b = 0` both operations return the status of a division
/// by zero, an unknown operation returns -1, and each leaves the output words
/// untouched.
/// CLAIMED: the helper computes division truncated toward zero on every
/// magnitude; those three facts determine `q` and `r` uniquely.
/// THE GAP: the law is checked on a fixed boundary set and a fixed
/// pseudo-random sweep up to five limbs, not on all integers.
#[test]
fn emitted_division_satisfies_the_truncated_division_law() {
    use crate::{RuntimeIntV1, Sign};
    use std::cmp::Ordering;

    type Pair = [u64; 2];
    type Intern =
        extern "C" fn(*mut crate::NativeIntArenaV1, u64, *const u64, u64, *mut Pair) -> i64;
    type Binop =
        extern "C" fn(*mut crate::NativeIntArenaV1, u64, u64, u64, u64, u64, *mut Pair) -> i64;
    type Export = extern "C" fn(*mut crate::NativeIntArenaV1, u64, u64) -> i64;

    let mut module = new_jit_module().expect("JIT module constructs");
    let helpers = crate::native_int_clif::emit_native_int_local_graph(&mut module, false)
        .expect("local helper graph emits");
    module.finalize_definitions().expect("helpers finalize");
    let intern: Intern = unsafe { mem::transmute(module.get_finalized_function(helpers.intern)) };
    let binop: Binop = unsafe { mem::transmute(module.get_finalized_function(helpers.binop)) };
    let export: Export = unsafe { mem::transmute(module.get_finalized_function(helpers.export)) };

    let divide = |a: &RuntimeIntV1, b: &RuntimeIntV1, op: i64| -> Result<RuntimeIntV1, i64> {
        let mut arena = crate::NativeIntArenaV1::default();
        let mut word = |value: &RuntimeIntV1| {
            let (sign, limbs) = value.canonical_sign_and_limbs();
            let mut pair = [u64::MAX; 2];
            let status = intern(&mut arena, sign, limbs.as_ptr(), limbs.len() as u64, &mut pair);
            assert_eq!(status, 0);
            pair
        };
        let (a, b) = (word(a), word(b));
        let mut output = [u64::MAX; 2];
        let status = binop(&mut arena, op as u64, a[0], a[1], b[0], b[1], &mut output);
        if status != 0 {
            assert_eq!(output, [u64::MAX; 2], "a refusal writes no value");
            return Err(status);
        }
        assert_eq!(export(&mut arena, output[0], output[1]), 0);
        Ok(arena
            .decode_final_export()
            .expect("the result is canonical"))
    };

    let int = |negative: bool, limbs: Vec<u64>| {
        let sign = if negative { Sign::Negative } else { Sign::NonNegative };
        RuntimeIntV1::from_canonical_parts(sign, limbs)
    };
    let zero = RuntimeIntV1::Small(0);
    let magnitude = |value: &RuntimeIntV1| int(false, value.canonical_sign_and_limbs().1);

    let mut values = [0, 1, 2, 3, 7, 10, i64::MAX, i64::MIN]
        .into_iter()
        .flat_map(|value: i64| [value, value.wrapping_neg()])
        .map(RuntimeIntV1::Small)
        .collect::<Vec<_>>();
    for negative in [false, true] {
        for limbs in [
            vec![1 << 63],
            vec![u64::MAX],
            vec![0, 1],
            vec![u64::MAX, u64::MAX],
            vec![0, 0, 1],
            vec![1, 0, 1 << 63],
        ] {
            values.push(int(negative, limbs));
        }
    }
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for round in 0..40 {
        let limbs = (0..round % 5 + 1).map(|_| next()).collect::<Vec<_>>();
        values.push(int(next() & 1 == 1, limbs));
    }

    for a in &values {
        for b in &values {
            let quotient = divide(a, b, crate::native_int_clif::BINOP_DIV);
            let remainder = divide(a, b, crate::native_int_clif::BINOP_MOD);
            if b.exact_cmp(&zero) == Ordering::Equal {
                let refused = Err(ken_host::DIVISION_BY_ZERO_STATUS_V1);
                assert_eq!(
                    (quotient, remainder),
                    (refused.clone(), refused),
                    "{a} by zero"
                );
                let unknown = crate::native_int_clif::BINOP_MOD + 1;
                assert_eq!(divide(a, b, unknown), Err(-1), "an unknown operation");
                continue;
            }
            let (Ok(q), Ok(r)) = (quotient, remainder) else {
                panic!("{a} divided by {b} was refused");
            };
            assert_eq!(&q.mul(b).add(&r), a, "{a} = {q} * {b} + {r}");
            assert_eq!(
                magnitude(&r).exact_cmp(&magnitude(b)),
                Ordering::Less,
                "|{r}| < |{b}|"
            );
            assert!(
                r == zero || r.canonical_sign_and_limbs().0 == a.canonical_sign_and_limbs().0,
                "{r} has the sign of {a}"
            );
        }
    }
    assert_eq!(
        divide(
            &RuntimeIntV1::Small(i64::MIN),
            &RuntimeIntV1::Small(-1),
            crate::native_int_clif::BINOP_DIV,
        ),
        Ok(int(false, vec![1 << 63])),
        "the one Small quotient outside i64 is promoted, not refused"
    );
}
