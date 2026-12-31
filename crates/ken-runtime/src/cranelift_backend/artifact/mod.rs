//! ISA/module setup and the private JIT/object compilation and
//! materialization machinery (RT-SPLIT §10.1 row 7).
//!
//! Slice 6 created this module as a namespace scaffold so `artifact::api`
//! could be cut as a DESCENDANT before these internals moved down. Slice 7
//! completes it: the nine private operations below arrived from the residual
//! facade, and the six transitional scaffold imports are DELETED. `api.rs`
//! reaches them through the same `use super::{…}` it already had, so that file
//! is unchanged by this slice (§10.5 — if it changed, the scaffold was wrong).
//!
//! `api` is a child of this module, so it consumes these private operations
//! with ZERO visibility widening. Production seam budget for this slice: 0.

#[cfg(test)]
mod tests;

pub(super) mod api;

use crate::cranelift_backend::surface::LoweringCause;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::cranelift_backend::lowering::joins::ScalarJoinRefusals;
use crate::cranelift_backend::planning::{StaticOriginId, WordJoins};

#[cfg(any(test, feature = "px8-ds-test-support"))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScalarJoinFeedbackObservation {
    pub attempts: usize,
    pub forced_origins: BTreeSet<u32>,
    pub refused_origins: Vec<u32>,
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static SCALAR_JOIN_FEEDBACK_OBSERVATIONS:
        std::cell::RefCell<Option<Vec<ScalarJoinFeedbackObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Collect all bound compiler attempts, including a terminal failed attempt.
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub fn with_scalar_join_feedback_attempts<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<ScalarJoinFeedbackObservation>) {
    struct Restore(Option<Vec<ScalarJoinFeedbackObservation>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            SCALAR_JOIN_FEEDBACK_OBSERVATIONS.with(|cell| *cell.borrow_mut() = self.0.take());
        }
    }
    let prior = SCALAR_JOIN_FEEDBACK_OBSERVATIONS.with(|cell| cell.replace(Some(Vec::new())));
    let _restore = Restore(prior);
    let result = operation();
    let observed = SCALAR_JOIN_FEEDBACK_OBSERVATIONS.with(|cell| {
        cell.replace(None).expect("feedback recorder was installed")
    });
    (result, observed)
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
thread_local! {
    static WITHOUT_FORESIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `operation` with builds whose planner foresees no refusal, for a comparison.
#[cfg(any(test, feature = "px8-ds-test-support"))]
pub fn without_join_foresight<T>(operation: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            WITHOUT_FORESIGHT.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(WITHOUT_FORESIGHT.with(|cell| cell.replace(true)));
    operation()
}

/// Lowering decides scalar admission, the planner decides representation, and
/// a retry transfers only the refused joins' identities to a fresh module.
///
/// The planner foresees most refusals and takes a word at once, which saves an attempt.
/// That may not cost a program its build: an attempt can end at an error before it
/// refuses a join, and then there is nothing to retry with. If the attempts end in a
/// refusal of the program and foresight changed the plan, they begin again without it. So
/// a program builds, or is refused with the text, that it has without foresight. An error
/// of the compiler itself ends the build: a second start would hide it.
///
/// If the attempts still end in a refusal, and it names a run-time branch that could be
/// joined first, one more attempt joins it.
fn compile_with_scalar_join_feedback<T>(
    mut attempt: impl FnMut(
        &WordJoins,
        &RefCell<ScalarJoinRefusals>,
    ) -> Result<T, CraneliftBackendError>,
) -> Result<T, CraneliftBackendError> {
    let mut words = WordJoins::first();
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    if WITHOUT_FORESIGHT.with(std::cell::Cell::get) {
        words = WordJoins::only_refused();
    }
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    let mut attempts = 0;
    #[cfg(any(test, feature = "px8-ds-test-support"))]
    let mut refused_origins = Vec::new();
    loop {
        let refusals = RefCell::new(ScalarJoinRefusals::default());
        let outcome = attempt(&words, &refusals);
        let refusals = refusals.into_inner();
        let known = words.refused.len();
        words.refused.extend(refusals.origins().iter().copied());
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        {
            attempts += 1;
            refused_origins
                .extend(refusals.origins().iter().map(|origin| origin.ticket_body_ordinal()));
        }
        if words.refused.len() > known {
            continue;
        }
        let outcome = refusals.outcome(outcome);
        let refused = outcome.as_ref().is_err_and(CraneliftBackendError::refuses_the_program);
        if refused && words.changed.get() {
            words = WordJoins::only_refused();
            continue;
        }
        // Nothing else is left to try. If the refusal names a branch that is not a
        // word yet, that branch is joined first.
        if refused {
            if let Some(branch) = refusals.last_resort() {
                if words.refused.insert(branch) {
                    continue;
                }
            }
        }
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        record_scalar_join_feedback(attempts, &words.refused, &refused_origins);
        return outcome;
    }
}

#[cfg(any(test, feature = "px8-ds-test-support"))]
fn record_scalar_join_feedback(
    attempts: usize,
    forced: &BTreeSet<StaticOriginId>,
    refused_origins: &[u32],
) {
    let record = ScalarJoinFeedbackObservation {
        attempts,
        forced_origins: forced.iter().map(|origin| origin.ticket_body_ordinal()).collect(),
        refused_origins: refused_origins.to_vec(),
    };
    SCALAR_JOIN_FEEDBACK_OBSERVATIONS.with(|cell| {
        if let Some(records) = cell.borrow_mut().as_mut() {
            records.push(record.clone());
        }
    });
    if std::env::var_os("RT_SCALAR_FEEDBACK_LOG").is_some() {
        eprintln!("SCALAR_FEEDBACK {record:?}");
    }
}

use cranelift_codegen::isa::OwnedTargetIsa;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, Linkage};
use cranelift_object::{ObjectBuilder, ObjectModule};

use crate::{RuntimeDeclaration, RuntimeExpr, RuntimeProgram, RuntimeValue};

// Owner-named sibling imports (§10.3: `artifact -> compiled, lowering::core,
// planning, surface`). Never through the facade.
use crate::cranelift_backend::compiled::{CompiledExpr, CompiledModule};
use crate::cranelift_backend::lowering::core::{
    compile_expr_into_module, compile_expr_into_object_module, compile_program_expr_into_module,
    compile_program_expr_into_object_module, RootAdapter,
};
use crate::cranelift_backend::planning::{
    native_join_plan_for_program, oriented_subcontinuation_plan_for_program,
};
use crate::cranelift_backend::surface::{
    backend, backend_module, BackendFailure, CraneliftBackendError, NativeSeedEnvironment,
};

fn compile_expr(
    expr: &RuntimeExpr,
    seed_env: &NativeSeedEnvironment,
) -> Result<CompiledExpr, CraneliftBackendError> {
    compile_expr_with_declarations(expr, seed_env, BTreeMap::new())
}

/// `RT-DYNAMIC-ARM-SCALAR-MERGE` `D1b-role-c1` — the fail-closed authority gate.
///
/// Package-backed compilation resolves its constructor identities through the
/// named validation lane and **refuses** when they are missing, malformed,
/// duplicated, or inconsistent with the package's own metadata. ⛔ There is no
/// fallback branch here: a package that cannot produce an authority does not
/// compile, rather than compiling against legacy prelude spellings its own
/// checked package never recorded.
///
/// This is the **only** production producer of a package-backed authority, and
/// every production entrypoint calls it before it can reach the functions
/// below. They take the resolved value and have no `None` to fill, so the
/// refusal cannot be routed around by an intermediate layer.
pub(super) fn program_admission(
    program: &RuntimeProgram,
) -> Result<crate::NativeProgramAdmission, CraneliftBackendError> {
    crate::native_program_admission(program).map_err(|err| {
        crate::cranelift_backend::surface::unsupported(LoweringCause::Admission, "checked-role-authority", err.to_string())
    })
}

/// Package-backed JIT compilation against an authority the caller resolved.
///
/// The authority is a **required** parameter, not an `Option`. Package-backed
/// callers obtain it from `program_admission`, which fails closed. That
/// no-fallback property rests on the package-backed call graph, not on this
/// parameter's non-`Option` type: `seed_only_legacy_authority` is a separate,
/// real production producer for the seed-only lane, and the `#[cfg(test)]`
/// synthetic entrypoint is another explicit producer. Neither is reachable
/// from package-backed compilation.
fn compile_program_expr(
    program: &RuntimeProgram,
    expr: &RuntimeExpr,
    seed_env: &NativeSeedEnvironment,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> Result<CompiledExpr, CraneliftBackendError> {
    let mut source_exprs = BTreeMap::new();
    compile_with_scalar_join_feedback(|words, refused| {
        compile_program_expr_into_module(
            new_jit_module()?,
            "ken_nc6_seed",
            Linkage::Local,
            expr,
            seed_env,
            program
                .declarations
                .iter()
                .map(|declaration| (declaration.symbol.as_str(), declaration))
                .collect(),
            None,
            false,
            admitted.authority(),
            admitted.binder_ih_fields(),
            None,
            None,
            words,
            refused,
            &mut source_exprs,
        )
    })
}

fn compile_expr_with_declarations<'a>(
    expr: &RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
) -> Result<CompiledExpr, CraneliftBackendError> {
    compile_expr_with_declarations_and_process_input(expr, seed_env, declarations, None)
}

fn compile_expr_with_declarations_and_process_input<'a>(
    expr: &RuntimeExpr,
    seed_env: &'a NativeSeedEnvironment,
    declarations: BTreeMap<&'a str, &'a RuntimeDeclaration>,
    staged_process_input: Option<&RuntimeValue>,
) -> Result<CompiledExpr, CraneliftBackendError> {
    compile_expr_into_module(
        new_jit_module()?,
        "ken_nc6_seed",
        Linkage::Local,
        expr,
        seed_env,
        declarations,
        staged_process_input,
        false,
        None,
        None,
        None,
    )
}

/// Package-backed object compilation against a resolved authority. See above.
fn compile_program_expr_object(
    program: &RuntimeProgram,
    expr: &RuntimeExpr,
    seed_env: &NativeSeedEnvironment,
    entry_symbol: &str,
    admitted: crate::AdmittedNativeCompilation<'_>,
) -> Result<CompiledModule<ObjectModule>, CraneliftBackendError> {
    let native_join_plan = native_join_plan_for_program(program)?;
    let oriented_subcontinuation_plan = oriented_subcontinuation_plan_for_program(program)?;
    let mut source_exprs = BTreeMap::new();
    compile_with_scalar_join_feedback(|words, refused| {
        compile_program_expr_into_object_module(
            new_object_module("ken-runtime-cranelift-object")?,
            entry_symbol,
            Linkage::Export,
            expr,
            seed_env,
            program
                .declarations
                .iter()
                .map(|declaration| (declaration.symbol.as_str(), declaration))
                .collect(),
            None,
            RootAdapter::Value { public_scalar: true },
            admitted.authority(),
            admitted.binder_ih_fields(),
            native_join_plan.clone(),
            oriented_subcontinuation_plan.clone(),
            words,
            refused,
            &mut source_exprs,
        )
    })
}

fn native_isa() -> Result<OwnedTargetIsa, CraneliftBackendError> {
    let mut flag_builder = settings::builder();
    flag_builder
        .set("use_colocated_libcalls", "false")
        .map_err(|err| backend(BackendFailure::Target(err.to_string())))?;
    flag_builder
        .set("is_pic", "true")
        .map_err(|err| backend(BackendFailure::Target(err.to_string())))?;
    // A frame of 512 KiB or more touches its pages in steps of that size, so that
    // it cannot step over the guard of 1 MiB below a program's stack. A smaller
    // frame gets no such code.
    for (flag, value) in [
        ("enable_probestack", "true"),
        ("probestack_strategy", "inline"),
        ("probestack_size_log2", "19"),
    ] {
        flag_builder
            .set(flag, value)
            .map_err(|err| backend(BackendFailure::Target(err.to_string())))?;
    }
    let isa_builder = cranelift_native::builder()
        .map_err(|err| backend(BackendFailure::Target(err.to_string())))?;
    isa_builder
        .finish(settings::Flags::new(flag_builder))
        .map_err(|err| backend(BackendFailure::Target(err.to_string())))
}

fn new_jit_module() -> Result<JITModule, CraneliftBackendError> {
    let isa = native_isa()?;
    let mut builder = JITBuilder::with_isa(isa, default_libcall_names());
    builder.symbol(
        "ken_selected_call_v1_issue",
        crate::activation_abi::ken_selected_call_v1_issue as *const u8,
    );
    builder.symbol(
        "ken_selected_call_v1_consume",
        crate::activation_abi::ken_selected_call_v1_consume as *const u8,
    );
    builder.symbol(
        "ken_activation_v1_record_region_capacity",
        crate::activation_abi::ken_activation_v1_record_region_capacity as *const u8,
    );
    builder.symbol(
        "ken_activation_v1_cstack_push",
        crate::activation_abi::ken_activation_v1_cstack_push as *const u8,
    );
    builder.symbol(
        "ken_activation_v1_cstack_top",
        crate::activation_abi::ken_activation_v1_cstack_top as *const u8,
    );
    builder.symbol(
        "ken_activation_v1_cstack_pop",
        crate::activation_abi::ken_activation_v1_cstack_pop as *const u8,
    );
    builder.symbol(
        "ken_text_v1_nfc",
        ken_runtime_support::text::ken_text_v1_nfc as *const u8,
    );
    builder.symbol(
        "ken_activation_v1_loop_head",
        crate::loop_release::ken_activation_v1_loop_head as *const u8,
    );
    Ok(JITModule::new(builder))
}

fn new_object_module(name: &str) -> Result<ObjectModule, CraneliftBackendError> {
    let isa = native_isa()?;
    let builder = ObjectBuilder::new(isa, name.as_bytes().to_vec(), default_libcall_names())
        .map_err(|err| backend_module(LoweringCause::Backend, err.to_string()))?;
    Ok(ObjectModule::new(builder))
}

fn native_platform_target_name() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

// ── Owner-adjacent test adapters (§10.5a′) ──────────────────────────────────
//
// One adapter per private operation whose TESTS cross the ownership boundary,
// each beside the private original it exposes. Zero production visibility is
// spent: every body is a single delegating call, and `#[cfg(test)]` keeps them
// out of production builds entirely (§10.2a rule 7 — the predicate is bare
// `cfg(test)`, so "absent from production" is licensed here).
//
// ⛔ THE POPULATION IS THE ITEM-AXIS CENSUS OUTPUT, NOT A FIXED CARDINALITY.
// It EXTENDS the §10.5a′ table from three to five, which that clause
// explicitly sanctions ("a later item-axis census may extend the table without
// contradicting the rule"). The additions are `native_isa` and
// `native_platform_target_name` — operations the cf91ec5a census could not
// range over, because they had not yet moved below the facade.
//
// ⛔ DERIVED **AFTER** THE RULE-8 PLACEMENT FOLD, WHICH IS THE BINDING ORDER:
// an adapter must not be justified by a helper that should itself have moved
// lower. That is not hypothetical here — pre-fold, `native_isa`'s only
// crossing consumer was the facade fixture `run_px8n_arm_fixture`, and the
// fold moved that fixture to `effects.rs`. Deriving first and folding second
// would have left this adapter named for a caller that no longer exists.
// All five crossing consumers are now genuine lowering subject tests, so the
// ruled `_for_lowering_tests` naming is accurate for every one of them;
// `new_object_module` and `native_platform_target_name` additionally serve the
// two facade fixtures that rule 8 correctly retains at facade scope.

#[cfg(test)]
pub(super) fn new_jit_module_for_lowering_tests() -> Result<JITModule, CraneliftBackendError> {
    new_jit_module()
}

#[cfg(test)]
pub(super) fn new_object_module_for_lowering_tests(
    name: &str,
) -> Result<ObjectModule, CraneliftBackendError> {
    new_object_module(name)
}

#[cfg(test)]
pub(super) fn compile_expr_for_lowering_tests(
    expr: &RuntimeExpr,
    seed_env: &NativeSeedEnvironment,
) -> Result<CompiledExpr, CraneliftBackendError> {
    compile_expr(expr, seed_env)
}

#[cfg(test)]
pub(super) fn native_isa_for_lowering_tests() -> Result<OwnedTargetIsa, CraneliftBackendError> {
    native_isa()
}

#[cfg(test)]
pub(super) fn native_platform_target_name_for_lowering_tests() -> String {
    native_platform_target_name()
}
