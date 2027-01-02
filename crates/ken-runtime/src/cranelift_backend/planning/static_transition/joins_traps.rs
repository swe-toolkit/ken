//! The planner-owned Joins-and-traps domain -- join disposition and trap
//! identity.
//!
//! `RT-PLANNER-JOINS-TRAPS-SPLIT` `D1` -- this module owns which result
//! representation (`NativeScalarPair` vs `CarrierWord`) a source join takes,
//! derived by `summarize_result_phase`'s recursive walk and consumed as
//! `JoinPlanToken`; and the value-keyed trap identity catalog
//! (`PlannedTrapIdentity`), a pure dedup index with no source-origin
//! involvement at all. `StaticTransitionPlan` and `Planner` both stay in the
//! parent; the impl fragments here read their ancestor-private root state
//! under the standing child-module pattern (item 4's `units.rs` precedent).
//!
//! The emitter-owned half -- `Px8trTrapProvenanceEvent` and
//! `PlannedTrapSeat` -- is a DIFFERENT thing entirely and already lives in
//! `lowering/mod.rs` (item 14's territory); see the `D0` ledger's frozen-
//! predicate application in `docs/program/issues/RT-PLANNER-JOINS-TRAPS-SPLIT.md`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use super::{
    planner_capacity_error, planner_error, AbiSchedulingIngress, AbiSlotKind, AbiUnitDefinition,
    CraneliftBackendError, DeclarationCallTargetClass, EdgeKind, PredeclaredFunctionId,
    StaticOriginId, StaticTransitionPlan,
};
use super::construction::Planner;
use super::units::EmittableUnit;
use super::foreseen_joins::{foreseen_refusals, makes_data};
use crate::{RuntimeExpr, RuntimePartiality, RuntimeTrap, RuntimeTrapCode, RuntimeValue};

/// The exact catalog value for a generated dynamic-constructor table whose
/// runtime discriminator selects none of its planner-authorized alternatives.
pub(in crate::cranelift_backend) fn malformed_dynamic_constructor_trap() -> RuntimeTrap {
    RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: "compiler-generated dynamic constructor selected no planned alternative"
            .to_string(),
    }
}

/// Whether a branch that chooses the scrutinee of a match is joined before the match, if
/// it has a word (`feeding_branch_has_word`). A recursion takes its arms one by one,
/// unless it settles here or the join is forced.
pub(in crate::cranelift_backend) fn joins_before_match(
    is_recursion: bool,
    settles_here: bool,
    is_forced: bool,
) -> bool {
    !is_recursion || settles_here || is_forced
}

/// Whether `value`, which a `let` binds, is a match that is joined before the body of the
/// `let`, so that the body stands once behind it and not once behind each end.
///
/// The ends of a match all have one type, and no type is at hand here, so one end that shows
/// it decides: a number, a truth value, the result of a primitive, or a finished piece of data.
/// No primitive answers a function or a host computation. A match that answers a function is
/// not joined, since no word can carry one, nor is one that answers a host computation or an
/// exit code, which have lanes of their own.
pub(in crate::cranelift_backend) fn match_joins_before_let_body(
    symbols: &crate::NativeProcessSymbols,
    value: &RuntimeExpr,
) -> bool {
    use crate::RuntimeValue as V;
    if !matches!(value, RuntimeExpr::If { .. } | RuntimeExpr::Match { .. }) {
        return false;
    }
    let is_data = |constructor: &crate::RuntimeSymbol| {
        ![
            &symbols.itree_ret,
            &symbols.itree_vis,
            &symbols.exit_success,
            &symbols.exit_failure,
        ]
        .contains(&constructor)
    };
    let holds_no_function = || !may_hold_a_function(value);
    any_end(value, &mut |end| match end {
        RuntimeExpr::PrimitiveCall { .. } | RuntimeExpr::Value(V::Int(_) | V::Bool(_)) => true,
        RuntimeExpr::Value(V::Bytes(_) | V::String(_) | V::Record { .. })
        | RuntimeExpr::Record { .. } => holds_no_function(),
        RuntimeExpr::Construct { constructor, .. }
        | RuntimeExpr::Value(V::Constructor { constructor, .. }) => {
            is_data(constructor) && holds_no_function()
        }
        _ => false,
    })
}

/// Whether `shows` holds for an end of `expr`: of what its value is, behind the `let`s and
/// matches around it.
fn any_end(expr: &RuntimeExpr, shows: &mut dyn FnMut(&RuntimeExpr) -> bool) -> bool {
    match expr {
        RuntimeExpr::Let { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. } => any_end(body, shows),
        RuntimeExpr::If {
            then_expr,
            else_expr,
            ..
        } => any_end(then_expr, shows) || any_end(else_expr, shows),
        RuntimeExpr::Match { cases, .. } => cases.iter().any(|case| any_end(&case.body, shows)),
        RuntimeExpr::ComputationalMatch { cases, .. } => {
            cases.iter().any(|case| any_end(&case.body, shows))
        }
        end => shows(end),
    }
}

/// The complete, pre-emission result representation of one source join.
///
/// This is deliberately a two-way type rather than a phase bit threaded through
/// lowering.  In particular, lowering cannot add a third representation or
/// select one from an emitted predecessor.
/// **`RT-DEAD-ARM-EFFECT-LOWERING` `D1` -- the ONE dead-arm trap, built by the
/// one function both sides call.**
///
/// A `RuntimeTrap` is only emittable if the planner INTERNED it, and identity
/// is by VALUE (`trap_identity` searches the catalog for an equal trap). So the
/// planner and the lowering must produce a byte-identical trap for the same
/// occurrence, and the only way to guarantee that is for neither to spell it.
/// Two copies of this message would compile, intern one value, look up another,
/// and fail as "no planner-bound identity" -- at emission, on a program that
/// had already passed every earlier gate.
pub(in crate::cranelift_backend) fn dead_arm_effect_trap(
    family: &str,
    operation: ken_host::HostOpV1,
) -> RuntimeTrap {
    RuntimeTrap {
        code: RuntimeTrapCode::PatternMatchFailure,
        message: format!(
            "unreachable {family}.{} arm: this arm's request constructor is neither constructed \
             by the program nor producible by the runtime, so no execution selects it",
            operation as u16
        ),
    }
}

pub(in crate::cranelift_backend) fn sleep_deadline_domain_trap() -> RuntimeTrap {
    RuntimeTrap {
        code: RuntimeTrapCode::ExplicitTrap,
        message: "Clock.sleep_until deadline is outside 0 <= d < 2^64 (38 §1.15)".to_string(),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum JoinResultRepresentation {
    NativeScalarPair,
    /// A boundary value (K), not a recursive-position residual (R).
    /// A planned source join refuses R rather than decoding it without
    /// planner evidence about the result's subsequent consumers.
    CarrierWord,
}

/// Whether a specialized join's stored scalar can spill to a persistent node.
/// `SpillFree` only on proof; every unproven form is `MaySpill`.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) enum JoinScalarSpill {
    SpillFree,
    MaySpill,
}

/// Move-only evidence that a particular source join was planned.
///
/// Fields and construction stay in the planner.  Lowering can consume the
/// token and inspect the closed representation, but cannot manufacture a token
/// from an origin or a diagnostic label.
#[derive(Debug)]
pub(in crate::cranelift_backend) struct JoinPlanToken {
    pub(in crate::cranelift_backend) origin: StaticOriginId,
    /// The join that `representation` was planned for: this one, or the match around it
    /// that its arms go on into.
    pub(in crate::cranelift_backend) lanes_of: StaticOriginId,
    pub(in crate::cranelift_backend) representation: JoinResultRepresentation,
    pub(in crate::cranelift_backend) has_continuing_predecessor: bool,
}

/// A test-only declared K join: the planner owns token construction even for
/// controls that deliberately supply an R predecessor after planning.
#[cfg(test)]
impl JoinPlanToken {
    pub(in crate::cranelift_backend) fn test_only_carrier_word(origin: StaticOriginId) -> Self {
        Self {
            origin,
            lanes_of: origin,
            representation: JoinResultRepresentation::CarrierWord,
            has_continuing_predecessor: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PlannedJoinResult {
    pub(super) representation: JoinResultRepresentation,
    pub(super) scalar_spill: JoinScalarSpill,
    has_continuing_predecessor: bool,
    /// Whether an arm returns a value that no scalar lane takes.
    pub(super) is_data: bool,
}

/// A nonzero identity for one exact trap value interned by the planner.
///
/// The word travels only through [`AbiCarrier::TrapWord`]. It is not a source
/// value and cannot be constructed by lowering.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[repr(transparent)]
pub(in crate::cranelift_backend) struct PlannedTrapIdentity(u32);

impl PlannedTrapIdentity {
    pub(in crate::cranelift_backend) fn abi_word(self) -> i64 {
        i64::from(self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ResultPhase {
    SpecializedOnly,
    CarrierRequired,
}

#[cfg(test)]
thread_local! {
    static D8_FORCE_VARIABLE_SPECIALIZED: Cell<bool> = const { Cell::new(false) };
    static D8_REMOVE_VARIABLE_CALLABLE_SUMMARY: Cell<bool> = const { Cell::new(false) };
}

// Test-only forced-representation probe. The guard scopes one compilation to
// the calling test thread; the count proves that planning used the hook.
#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static FORCE_CARRIER_MATCH_JOINS: Cell<bool> = const { Cell::new(false) };
    static FORCED_CARRIER_MATCH_JOINS: Cell<usize> = const { Cell::new(0) };
}

#[cfg(feature = "px8-ds-test-support")]
pub fn with_forced_carrier_match_joins<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            FORCE_CARRIER_MATCH_JOINS.with(|enabled| enabled.set(false));
        }
    }
    FORCE_CARRIER_MATCH_JOINS.with(|enabled| assert!(!enabled.replace(true)));
    FORCED_CARRIER_MATCH_JOINS.with(|count| count.set(0));
    let _reset = Reset;
    let result = operation();
    let count = FORCED_CARRIER_MATCH_JOINS.with(Cell::get);
    (result, count)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ResultPhaseSummary {
    /// Representation of this value itself. This is the earlier bound-value
    /// seed: inserting the summary into an environment preserves a carried
    /// value recovered through `Var`.
    phase: ResultPhase,
    continues: bool,
    /// Representation produced by invoking this value, when it is callable.
    /// Keeping this orthogonal to `phase` closes the bound-lexical-closure form
    /// without weakening the value's specialized closure representation.
    callable_result: Option<ResultPhase>,
    scalar_spill: JoinScalarSpill,
    /// The value is known to be one that no scalar lane takes (`makes_data`).
    is_data: bool,
}

impl ResultPhaseSummary {
    const TRAP: Self = Self {
        phase: ResultPhase::SpecializedOnly,
        continues: false,
        callable_result: None,
        scalar_spill: JoinScalarSpill::SpillFree,
        is_data: false,
    };

    const SPECIALIZED: Self = Self {
        phase: ResultPhase::SpecializedOnly,
        continues: true,
        callable_result: None,
        scalar_spill: JoinScalarSpill::MaySpill,
        is_data: false,
    };

    fn carrier() -> Self {
        Self {
            phase: ResultPhase::CarrierRequired,
            continues: true,
            callable_result: None,
            scalar_spill: JoinScalarSpill::MaySpill,
            is_data: false,
        }
    }

    fn callable(result: ResultPhase) -> Self {
        Self {
            phase: ResultPhase::SpecializedOnly,
            continues: true,
            callable_result: Some(result),
            scalar_spill: JoinScalarSpill::MaySpill,
            is_data: false,
        }
    }

    fn join(self, other: Self) -> Self {
        Self {
            phase: self.phase.max(other.phase),
            continues: self.continues || other.continues,
            callable_result: self.callable_result.max(other.callable_result),
            scalar_spill: self.scalar_spill.max(other.scalar_spill),
            is_data: self.is_data || other.is_data,
        }
    }

    fn sequence(self, other: Self) -> Self {
        Self {
            phase: self.phase.max(other.phase),
            continues: self.continues && other.continues,
            // A sequence returns its right-hand value. Callable provenance is
            // therefore not an effect to accumulate from the left.
            callable_result: other.callable_result,
            scalar_spill: other.scalar_spill,
            is_data: other.is_data,
        }
    }
}

/// Whether this callable body belongs to the source unit containing a
/// reconciled checked-IH recursor transfer.
///
/// The query is per body owner and reads the reconciled edge kind; it does not
/// classify a source spelling, a runtime predecessor, or the plan-wide presence
/// of some unrelated checked computation. The negative c2 fixture and positive
/// LiftRose fixture make both directions observable.
fn body_owner_contains_realized_recursor(
    plan: &StaticTransitionPlan<'_>,
    body_origin: StaticOriginId,
) -> Result<bool, CraneliftBackendError> {
    let Some(owner) = plan.semantic.function_owner(body_origin)? else {
        return Ok(false);
    };
    for edge in &plan.edges {
        if edge.kind == EdgeKind::RealizedRecursorTransfer
            && plan
                .semantic
                .function_owner(StaticOriginId(edge.from.0))?
                == Some(owner)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_source_join(expr: &RuntimeExpr) -> bool {
    matches!(
        expr,
        RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::If { .. }
            | RuntimeExpr::Match { .. }
            | RuntimeExpr::ComputationalMatch { .. }
            | RuntimeExpr::Call { .. }
    )
}

/// Gives every planned join in a result position of `producer` the word lane.
fn carry_result_joins(
    plan: &StaticTransitionPlan<'_>,
    producer: StaticOriginId,
    joins: &mut [Option<PlannedJoinResult>],
) -> Result<(), CraneliftBackendError> {
    for origin in plan.source_result_origins_in_owner_subtree(producer)? {
        if let Some(join) = joins.get_mut(origin.0 as usize).and_then(Option::as_mut) {
            join.representation = JoinResultRepresentation::CarrierWord;
        }
    }
    Ok(())
}

/// Whether two result leaves of a pure match have the same constructor, so that
/// one case of the match over it would be lowered twice. Not if a leaf is a host
/// computation or an exit code, which have lanes of their own, or if it holds a
/// function, which no word can carry.
fn repeats_a_constructor(symbols: &crate::NativeProcessSymbols, producer: &RuntimeExpr) -> bool {
    let mut leaves = Vec::new();
    if !matches!(producer, RuntimeExpr::Match { .. })
        || !constructor_leaves(symbols, producer, &mut leaves)
    {
        return false;
    }
    let mut seen = BTreeSet::new();
    leaves.into_iter().any(|constructor| !seen.insert(constructor))
}

/// Collects the constructors at the result leaves of `expr`. False if a leaf is
/// anything else, or a constructor that may not be joined as a word.
fn constructor_leaves<'e>(
    symbols: &crate::NativeProcessSymbols,
    expr: &'e RuntimeExpr,
    leaves: &mut Vec<&'e crate::RuntimeSymbol>,
) -> bool {
    match expr {
        RuntimeExpr::Construct { constructor, args } => {
            leaves.push(constructor);
            ![&symbols.itree_ret, &symbols.itree_vis, &symbols.exit_success, &symbols.exit_failure]
                .contains(&constructor)
                && !args.iter().any(may_hold_a_function)
        }
        RuntimeExpr::Let { body, .. } | RuntimeExpr::CheckedJoinSite { body, .. } => {
            constructor_leaves(symbols, body, leaves)
        }
        RuntimeExpr::If { then_expr, else_expr, .. } => {
            constructor_leaves(symbols, then_expr, leaves)
                && constructor_leaves(symbols, else_expr, leaves)
        }
        RuntimeExpr::Match { cases, .. } => {
            cases.iter().all(|case| constructor_leaves(symbols, &case.body, leaves))
        }
        RuntimeExpr::Trap(_) => true,
        _ => false,
    }
}

/// Whether the value of `expr` is a function or shows one in a part of it. A
/// function reached only through a variable, a projection or a call is not seen.
/// The match is exhaustive, so that a new form of expression is decided here.
fn may_hold_a_function(expr: &RuntimeExpr) -> bool {
    match expr {
        RuntimeExpr::Closure { .. }
        | RuntimeExpr::LexicalClosure { .. }
        | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. } => true,
        RuntimeExpr::Construct { args, .. } => args.iter().any(may_hold_a_function),
        RuntimeExpr::Record { fields } => {
            fields.iter().any(|(_, field)| may_hold_a_function(field))
        }
        RuntimeExpr::Let { value, body } => {
            may_hold_a_function(value) || may_hold_a_function(body)
        }
        RuntimeExpr::If { then_expr, else_expr, .. } => {
            may_hold_a_function(then_expr) || may_hold_a_function(else_expr)
        }
        RuntimeExpr::Match { cases, .. } => {
            cases.iter().any(|case| may_hold_a_function(&case.body))
        }
        RuntimeExpr::ComputationalMatch { cases, .. } => {
            cases.iter().any(|case| may_hold_a_function(&case.body))
        }
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => may_hold_a_function(body),
        RuntimeExpr::Var(_)
        | RuntimeExpr::Value(_)
        | RuntimeExpr::PrimitiveCall { .. }
        | RuntimeExpr::Project { .. }
        | RuntimeExpr::Call { .. }
        | RuntimeExpr::Effect { .. }
        | RuntimeExpr::Trap(_) => false,
    }
}

pub(in crate::cranelift_backend) fn planned_partiality_trap(
    primitive: &crate::RuntimePrimitive,
) -> Option<RuntimeTrap> {
    match &primitive.partiality {
        RuntimePartiality::CheckedTrap { obligation } => {
            let message = if obligation.ends_with(".bounds") {
                format!("{} bounds obligation failed", primitive.symbol)
            } else {
                format!("{} checked partiality trapped", primitive.symbol)
            };
            Some(RuntimeTrap {
                code: RuntimeTrapCode::ExplicitTrap,
                message,
            })
        }
        RuntimePartiality::TrustedTrap { .. } => Some(RuntimeTrap {
            code: RuntimeTrapCode::ExplicitTrap,
            message: format!("{} trusted partiality trapped", primitive.symbol),
        }),
        RuntimePartiality::Total
        | RuntimePartiality::SafeOption { .. }
        | RuntimePartiality::SafeResult { .. } => None,
    }
}

/// Compute the result phase from semantic result edges, never from arm order or
/// an emitted operand.  The match is intentionally exhaustive: a new source
/// form cannot silently inherit `SpecializedOnly`.
fn summarize_result_phase(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    functionized_units: bool,
    forced_carrier_joins: &BTreeSet<StaticOriginId>,
    visits_operands: bool,
    environment: &[ResultPhaseSummary],
    joins: &mut [Option<PlannedJoinResult>],
) -> Result<ResultPhaseSummary, CraneliftBackendError> {
    let occurrence = plan
        .source_occurrences
        .get(origin.0 as usize)
        .and_then(Option::as_ref)
        .ok_or_else(|| planner_error("phase plan names no source occurrence"))?;
    if occurrence.static_origin != origin {
        return Err(planner_error(
            "phase plan occurrence disagrees with its preallocated origin",
        ));
    }
    let expr = occurrence.expr;
    let child = |position| plan.semantic.child_origin(origin, position);
    let summarize_child = |position: usize,
                           environment: &[ResultPhaseSummary],
                           joins: &mut [Option<PlannedJoinResult>]|
     -> Result<ResultPhaseSummary, CraneliftBackendError> {
        let child_origin = child(position)?;
        let crosses_owner = plan.semantic.crosses_function_owner(origin, child_origin)?;
        let child_environment = if crosses_owner {
            result_phase_environment_for_owner(plan, child_origin, functionized_units)?
        } else {
            environment.to_vec()
        };
        let mut summary = summarize_result_phase(
            plan,
            child_origin,
            functionized_units,
            forced_carrier_joins,
            visits_operands,
            &child_environment,
            joins,
        )?;
        if functionized_units && summary.continues && crosses_owner {
            summary.phase = ResultPhase::CarrierRequired;
        }
        Ok(summary)
    };
    let mut summary = match expr {
        RuntimeExpr::Trap(_) => ResultPhaseSummary::TRAP,
        RuntimeExpr::CheckedBracketFinalizer { .. }
        | RuntimeExpr::CheckedJoinSite { .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { .. }
        | RuntimeExpr::CheckedComputationalIHSlots { .. } => {
            summarize_child(0, environment, joins)?
        }
        // These markers are the static call-template seeds consumed by the
        // functionized emitter. Their result is a declared-unit carrier even
        // when the wrapped source spelling itself is specialized.
        RuntimeExpr::CheckedRecursiveInvocation { .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { .. } => {
            let nested = summarize_child(0, environment, joins)?;
            if functionized_units && nested.continues {
                ResultPhaseSummary::carrier()
            } else {
                nested
            }
        }
        RuntimeExpr::Let { .. } => {
            let value = summarize_child(0, environment, joins)?;
            let mut body_environment = Vec::with_capacity(1 + environment.len());
            body_environment.push(ResultPhaseSummary {
                continues: true,
                ..value
            });
            body_environment.extend_from_slice(environment);
            value.sequence(summarize_child(1, &body_environment, joins)?)
        }
        RuntimeExpr::If { .. } => {
            summarize_child(1, environment, joins)?.join(summarize_child(2, environment, joins)?)
        }
        RuntimeExpr::Match { scrutinee: producer, cases, .. } => {
            let mut scrutinee = summarize_child(0, environment, joins)?;
            // As plain constructors, each arm of the producer takes the case it
            // selects with it, and all that follows. As a word, the answer is
            // joined first, and what follows is lowered once.
            if functionized_units
                && scrutinee.phase == ResultPhase::SpecializedOnly
                && repeats_a_constructor(&plan.process_symbols, producer)
            {
                carry_result_joins(plan, child(0)?, joins)?;
                scrutinee.phase = ResultPhase::CarrierRequired;
            }
            let mut result = ResultPhaseSummary::TRAP;
            for (index, case) in cases.iter().enumerate() {
                // A case projection preserves the scrutinee's representation:
                // fields of a carried constructor remain carried, while native
                // and borrowed specialized scrutinees yield specialized fields.
                let mut case_environment = Vec::with_capacity(case.binders + environment.len());
                case_environment.extend((0..case.binders).map(|_| ResultPhaseSummary {
                    continues: true,
                    scalar_spill: JoinScalarSpill::MaySpill,
                    is_data: false,
                    ..scrutinee
                }));
                case_environment.extend_from_slice(environment);
                let mut case_result =
                    summarize_child(1 + index, &case_environment, joins)?;
                if scrutinee.phase == ResultPhase::SpecializedOnly
                    && matches!(
                        &case.body,
                        RuntimeExpr::LexicalClosure { params, .. }
                            if params.len() == case.binders
                    )
                {
                    // The specialized Match emitter applies this exact closure
                    // to the matched fields instead of returning the closure as
                    // the arm value. A carried scrutinee cannot take that static
                    // path, so its closure result remains CarrierRequired. This
                    // is an emission-phase distinction, not a source-wide union.
                    case_result.phase = ResultPhase::SpecializedOnly;
                    case_result.callable_result = None;
                }
                result = result.join(case_result);
            }
            result
        }
        RuntimeExpr::ComputationalMatch {
            scrutinee, cases, ..
        } => {
            let scrutinee_summary = summarize_child(0, environment, joins)?;
            let mut result = ResultPhaseSummary::TRAP;
            for (index, case) in cases.iter().enumerate() {
                let case_binders = case
                    .argument_binders
                    .checked_add(case.ih_binder_count())
                    .ok_or_else(|| planner_capacity_error("phase-plan case arity exhausted"))?;
                let mut case_environment = Vec::with_capacity(case_binders + environment.len());
                // Lowering installs `[IHs, argument binders, outer env]`.
                // Functionized IHs are declared-unit results; argument binders
                // preserve the scrutinee's representation.
                case_environment.extend(case.ih_positions().map(|_| {
                    if functionized_units {
                        ResultPhaseSummary::carrier()
                    } else {
                        ResultPhaseSummary::SPECIALIZED
                    }
                }));
                case_environment.extend((0..case.argument_binders).map(|_| ResultPhaseSummary {
                    phase: scrutinee_summary.phase,
                    continues: true,
                    callable_result: scrutinee_summary.callable_result,
                    scalar_spill: JoinScalarSpill::MaySpill,
                    is_data: false,
                }));
                case_environment.extend_from_slice(environment);
                result = result.join(summarize_child(1 + index, &case_environment, joins)?);
            }
            let scrutinee_origin = child(0)?;
            if let RuntimeExpr::Construct { args, .. } = scrutinee.as_ref() {
                let mut carries_recursive_unit = false;
                'cases: for case in cases {
                    for position in case.recursive_positions.iter().copied() {
                        let Some(RuntimeExpr::LexicalClosure { captures, .. }) = args.get(position)
                        else {
                            continue;
                        };
                        if !captures.is_empty() {
                            continue;
                        }
                        let argument_origin =
                            plan.semantic.child_origin(scrutinee_origin, position)?;
                        let body_origin = plan.semantic.child_origin(argument_origin, 0)?;
                        if plan.semantic.crosses_function_owner(origin, body_origin)? {
                            carries_recursive_unit = true;
                            break 'cases;
                        }
                    }
                }
                if functionized_units && result.continues && carries_recursive_unit {
                    result.phase = ResultPhase::CarrierRequired;
                }
            }
            // Producer-local result joins forward the value after this
            // computational eliminator has run, not the raw producer syntax.
            // Raise only the shared result-position population; argument and
            // let-value joins still carry their own independently summarized
            // representation.
            if functionized_units {
                carry_result_joins(plan, scrutinee_origin, joins)?;
            }
            result
        }
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            let mut result = (0..args.len()).try_fold(
                ResultPhaseSummary::SPECIALIZED,
                |summary, position| {
                    Ok(summary.sequence(summarize_child(position, environment, joins)?))
                },
            )?;
            result.callable_result = None;
            // A planned continuation-call producer is replaced in lowering by the
            // call's declared-unit result (core.rs claim / fused outer realization),
            // so the frame consuming this position receives a carrier word. Arguments
            // are still summarized above: lowering lowers them before it claims.
            if functionized_units
                && result.continues
                && matches!(expr, RuntimeExpr::Construct { .. })
                && plan.is_continuation_call_producer(origin)?
            {
                result.phase = ResultPhase::CarrierRequired;
            }
            result.is_data = makes_data(&plan.process_symbols, expr);
            result.scalar_spill = if args.is_empty()
                && matches!(expr, RuntimeExpr::Construct { .. })
                && plan.semantic.is_bool_constructor(origin)?
            {
                JoinScalarSpill::SpillFree
            } else {
                JoinScalarSpill::MaySpill
            };
            result
        }
        RuntimeExpr::Record { fields } => {
            let mut result = (0..fields.len()).try_fold(
                ResultPhaseSummary::SPECIALIZED,
                |summary, position| {
                    Ok(summary.sequence(summarize_child(position, environment, joins)?))
                },
            )?;
            result.callable_result = None;
            result.scalar_spill = JoinScalarSpill::MaySpill;
            result.is_data = true;
            result
        }
        RuntimeExpr::Project { .. } => ResultPhaseSummary {
            is_data: false,
            ..summarize_child(0, environment, joins)?
        },
        RuntimeExpr::Call { args, .. } => {
            let callee = summarize_child(0, environment, joins)?;
            let mut result = callee;
            for position in 0..args.len() {
                result = result.sequence(summarize_child(1 + position, environment, joins)?);
            }
            if functionized_units && callee.callable_result == Some(ResultPhase::CarrierRequired) {
                result.phase = ResultPhase::CarrierRequired;
            }
            // This planner tracks the representation of the call result, not
            // higher-order provenance of values returned by an opaque call.
            result.callable_result = None;
            result.scalar_spill = JoinScalarSpill::MaySpill;
            result.is_data = false;
            result
        }
        RuntimeExpr::Var(index) => {
            let phase = environment
                .get(*index as usize)
                .copied()
                .unwrap_or(ResultPhaseSummary::SPECIALIZED);
            #[cfg(test)]
            if D8_FORCE_VARIABLE_SPECIALIZED.with(Cell::get) {
                ResultPhaseSummary::SPECIALIZED
            } else {
                if D8_REMOVE_VARIABLE_CALLABLE_SUMMARY.with(Cell::get)
                    && phase.callable_result.is_some()
                {
                    ResultPhaseSummary::SPECIALIZED
                } else {
                    phase
                }
            }
            #[cfg(not(test))]
            phase
        }
        RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } => {
            let body_origin = child(0)?;
            let crosses_owner = plan.semantic.crosses_function_owner(origin, body_origin)?;
            let callable_result = if functionized_units && crosses_owner {
                ResultPhase::CarrierRequired
            } else {
                ResultPhase::SpecializedOnly
            };
            let mut summary = ResultPhaseSummary::callable(callable_result);
            // A closure whose body is emitted as another function is itself a
            // boundary value when a source join returns it. This is independent
            // of the representation produced when the closure is invoked.
            if functionized_units
                && crosses_owner
                && body_owner_contains_realized_recursor(plan, body_origin)?
            {
                summary.phase = ResultPhase::CarrierRequired;
            }
            summary
        }
        RuntimeExpr::DeclarationRef { .. } => {
            // A reference targeting the declaration-owned callable unit returns
            // its boundary word. Read the planned entry-point class validated by
            // lowering, not the reference's source spelling.
            if plan.declaration_call_target_class(origin)
                == Some(DeclarationCallTargetClass::CallableDeclaration)
            {
                ResultPhaseSummary::callable(ResultPhase::CarrierRequired)
            } else {
                ResultPhaseSummary::SPECIALIZED
            }
        }
        RuntimeExpr::Value(RuntimeValue::Bool(_)) => ResultPhaseSummary {
            scalar_spill: JoinScalarSpill::SpillFree,
            ..ResultPhaseSummary::SPECIALIZED
        },
        RuntimeExpr::Effect { capability, args, .. } => {
            // Only here are the binders around the operation known. Without them a join
            // in an operand passes for one over plain values, and lowering refuses it.
            if visits_operands {
                for position in 0..usize::from(capability.is_some()) + args.len() {
                    summarize_child(position, environment, joins)?;
                }
            }
            ResultPhaseSummary {
                is_data: makes_data(&plan.process_symbols, expr),
                ..ResultPhaseSummary::SPECIALIZED
            }
        }
        RuntimeExpr::Value(_) => ResultPhaseSummary {
            is_data: makes_data(&plan.process_symbols, expr),
            ..ResultPhaseSummary::SPECIALIZED
        },
        RuntimeExpr::ImportedDeclarationRef { .. } => ResultPhaseSummary::SPECIALIZED,
    };
    if is_source_join(expr) {
        if forced_carrier_joins.contains(&origin) {
            // Propagate lowering's previous admission refusal as carrier phase
            // through the same lattice used by naturally carried joins.
            summary.phase = ResultPhase::CarrierRequired;
        }
        #[cfg(feature = "px8-ds-test-support")]
        let forced_match = summary.phase == ResultPhase::SpecializedOnly
            && matches!(
                expr,
                RuntimeExpr::Match { .. } | RuntimeExpr::ComputationalMatch { .. }
            )
            && FORCE_CARRIER_MATCH_JOINS.with(Cell::get);
        #[cfg(not(feature = "px8-ds-test-support"))]
        let forced_match = false;
        #[cfg(feature = "px8-ds-test-support")]
        if forced_match {
            FORCED_CARRIER_MATCH_JOINS.with(|count| {
                count.set(
                    count
                        .get()
                        .checked_add(1)
                        .expect("forced Match count fits usize"),
                );
            });
        }
        let result = PlannedJoinResult {
            representation: match summary.phase {
                ResultPhase::SpecializedOnly if forced_match => {
                    JoinResultRepresentation::CarrierWord
                }
                ResultPhase::SpecializedOnly => JoinResultRepresentation::NativeScalarPair,
                ResultPhase::CarrierRequired => JoinResultRepresentation::CarrierWord,
            },
            scalar_spill: summary.scalar_spill,
            has_continuing_predecessor: summary.continues,
            is_data: summary.is_data,
        };
        let entry = joins
            .get_mut(origin.0 as usize)
            .ok_or_else(|| planner_error("phase-plan join origin is outside the plan"))?;
        *entry = Some(match *entry {
            Some(previous) => PlannedJoinResult {
                representation: if previous.representation == JoinResultRepresentation::CarrierWord
                    || result.representation == JoinResultRepresentation::CarrierWord
                {
                    JoinResultRepresentation::CarrierWord
                } else {
                    JoinResultRepresentation::NativeScalarPair
                },
                scalar_spill: previous.scalar_spill.max(result.scalar_spill),
                has_continuing_predecessor: previous.has_continuing_predecessor
                    || result.has_continuing_predecessor,
                is_data: previous.is_data || result.is_data,
            },
            None => result,
        });
    }
    Ok(summary)
}

fn result_phase_environment_for_owner(
    plan: &StaticTransitionPlan<'_>,
    origin: StaticOriginId,
    functionized_units: bool,
) -> Result<Vec<ResultPhaseSummary>, CraneliftBackendError> {
    let Some(function) = plan.semantic.function_owner(origin)? else {
        return Ok(Vec::new());
    };
    let descriptor = plan
        .abi
        .descriptors
        .iter()
        .find(|descriptor| descriptor.function == function)
        .ok_or_else(|| planner_error("phase plan owner has no ABI descriptor"))?;
    let start = descriptor.slots.start as usize;
    let end = start
        .checked_add(descriptor.slots.len as usize)
        .ok_or_else(|| planner_capacity_error("phase-plan ABI slot range exhausted"))?;
    let slots = plan
        .abi
        .slots
        .get(start..end)
        .ok_or_else(|| planner_error("phase plan ABI slot range is outside the plane"))?;
    Ok(slots
        .iter()
        .filter(|slot| matches!(slot.kind, AbiSlotKind::Parameter | AbiSlotKind::Capture))
        .map(|slot| {
            // The ABI plane remained validated but inert on the retired
            // monolithic route. Its slots therefore could not impose carrier
            // storage on that route.
            if !functionized_units {
                return ResultPhaseSummary::SPECIALIZED;
            }
            // The process pair is the closed exception to generic ValueWord
            // inputs: the root unit recovers these two role-keyed values as a
            // borrowed process input and a capability token. Every other
            // parameter/capture remains an opaque carried word.
            if matches!(
                descriptor.definition,
                AbiUnitDefinition::SchedulingEntry {
                    ingress: AbiSchedulingIngress::ProcessPair,
                }
            ) && slot.kind == AbiSlotKind::Parameter
            {
                ResultPhaseSummary::SPECIALIZED
            } else {
                ResultPhaseSummary::carrier()
            }
        })
        .collect())
}

/// The source joins that choose the exit code a unit other than the process
/// root answers. Only the root turns an exit code into the process status; any
/// other unit hands the constructor over, which takes a carrier word. Lowering
/// refuses the scalar lanes there (`merge_scalar_operand`), so planning the
/// carrier word at once spares that attempt. This finds an exit code written in
/// the arm, bare or in an `ITree.Ret`; the refusal covers any other.
fn exit_code_answer_joins(
    plan: &StaticTransitionPlan<'_>,
) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
    let root = AbiUnitDefinition::SchedulingEntry {
        ingress: AbiSchedulingIngress::ProcessPair,
    };
    let units = &plan.abi.descriptors;
    let mut joins = BTreeSet::new();
    if !units.iter().any(|unit| unit.definition == root) {
        return Ok(joins);
    }
    let symbols = &plan.process_symbols;
    let is_exit_code = |expr: &RuntimeExpr| {
        matches!(expr, RuntimeExpr::Construct { constructor, .. }
            if *constructor == symbols.exit_success || *constructor == symbols.exit_failure)
    };
    for unit in units.iter().filter(|unit| unit.definition != root) {
        // Each result position, with the innermost join that forwards it.
        let mut pending = vec![(unit.body_occurrence, None)];
        while let Some((origin, join)) = pending.pop() {
            if plan.semantic.function_owner(origin)? != Some(unit.function) {
                continue;
            }
            let expr = plan.planned_occurrence_expr(origin)?;
            let results = match expr {
                RuntimeExpr::CheckedBracketFinalizer { .. }
                | RuntimeExpr::CheckedJoinSite { .. }
                | RuntimeExpr::CheckedSubcontinuationFrame { .. }
                | RuntimeExpr::CheckedComputationalIHSlots { .. } => 0..1,
                RuntimeExpr::Let { .. } => 1..2,
                RuntimeExpr::If { .. } => 1..3,
                RuntimeExpr::Match { cases, .. } => 1..1 + cases.len(),
                RuntimeExpr::ComputationalMatch { cases, .. } => 1..1 + cases.len(),
                RuntimeExpr::Construct { constructor, args } => {
                    let answers = is_exit_code(expr)
                        || (*constructor == symbols.itree_ret
                            && matches!(args.as_slice(), [code] if is_exit_code(code)));
                    joins.extend(join.filter(|_| answers));
                    continue;
                }
                _ => continue,
            };
            let join = if is_source_join(expr) { Some(origin) } else { join };
            for position in results {
                pending.push((plan.semantic.child_origin(origin, position)?, join));
            }
        }
    }
    Ok(joins)
}

/// The joins that an attempt plans as words although their arms alone would give them
/// scalar lanes.
#[derive(Debug)]
pub(in crate::cranelift_backend) struct WordJoins {
    /// The joins whose scalar lanes an earlier attempt refused.
    pub refused: BTreeSet<StaticOriginId>,
    /// Whether the planner also foresees refusals (`foreseen_joins`).
    pub foresees: bool,
    /// Set by the planner: the refusals it foresaw.
    pub foreseen: RefCell<BTreeSet<StaticOriginId>>,
    /// Set by the planner: with foresight the plan has a word in another place.
    pub changed: Cell<bool>,
}

impl WordJoins {
    /// What the first attempt of a build is told.
    pub(in crate::cranelift_backend) fn first() -> Self {
        Self {
            refused: BTreeSet::new(),
            foresees: true,
            foreseen: RefCell::default(),
            changed: Cell::new(false),
        }
    }

    /// No join yet, and no foresight.
    pub(in crate::cranelift_backend) fn only_refused() -> Self {
        Self {
            foresees: false,
            ..Self::first()
        }
    }

    /// The refused joins and the foreseen ones.
    pub(in crate::cranelift_backend) fn all(&self) -> BTreeSet<StaticOriginId> {
        &self.refused | &*self.foreseen.borrow()
    }
}

pub(super) fn build_join_result_plan(
    plan: &StaticTransitionPlan<'_>,
    functionized_units: bool,
    word_joins: &WordJoins,
) -> Result<Vec<Option<PlannedJoinResult>>, CraneliftBackendError> {
    let mut words = word_joins.refused.clone();
    if functionized_units {
        words.extend(exit_code_answer_joins(plan)?);
    }
    word_joins.foreseen.borrow_mut().clear();
    word_joins.changed.set(false);
    let without = summarize_joins(plan, functionized_units, &words, false)?;
    if !word_joins.foresees {
        return Ok(without);
    }
    // Foresight only spares an attempt. If it fails, the plan without it stands.
    let Ok((joins, foreseen)) = foresee(plan, functionized_units, words, &word_joins.refused)
    else {
        return Ok(without);
    };
    // A forced join can be lowered in another way although its plan is the same.
    word_joins.changed.set(!foreseen.is_empty() || joins != without);
    word_joins.foreseen.replace(foreseen);
    Ok(joins)
}

type ForeseenJoins = (Vec<Option<PlannedJoinResult>>, BTreeSet<StaticOriginId>);

/// The join plan with every refusal that can be foreseen, and those refusals. It plans
/// again as the attempts would: a word can make words of the joins around it, and
/// lowering meets other lanes then.
fn foresee(
    plan: &StaticTransitionPlan<'_>,
    functionized_units: bool,
    mut words: BTreeSet<StaticOriginId>,
    refused: &BTreeSet<StaticOriginId>,
) -> Result<ForeseenJoins, CraneliftBackendError> {
    let mut foreseen = BTreeSet::new();
    loop {
        let joins = summarize_joins(plan, functionized_units, &words, true)?;
        let refusals = foreseen_refusals(plan, &joins, &(refused | &foreseen))?;
        if refusals.is_empty() {
            return Ok((joins, foreseen));
        }
        words.extend(refusals.iter().copied());
        foreseen.extend(refusals);
    }
}

/// Plans every join with a word for those in `words`.
fn summarize_joins(
    plan: &StaticTransitionPlan<'_>,
    functionized_units: bool,
    words: &BTreeSet<StaticOriginId>,
    visits_operands: bool,
) -> Result<Vec<Option<PlannedJoinResult>>, CraneliftBackendError> {
    let mut joins = vec![None; plan.source_occurrences.len()];
    for descriptor in &plan.abi.descriptors {
        // The carried body occurrence, with NO root special case. This is
        // the same compensation `define_unit_body` used to carry and for the
        // same reason: the field it read was an alias of the scheduling entry,
        // so the root was patched and every other unit silently rooted its join
        // summary at its entry instead of its body.
        let root = descriptor.body_occurrence;
        let environment = result_phase_environment_for_owner(plan, root, functionized_units)?;
        summarize_result_phase(
            plan,
            root,
            functionized_units,
            words,
            visits_operands,
            &environment,
            &mut joins,
        )?;
    }
    for occurrence in plan.source_occurrences.iter().flatten() {
        if is_source_join(occurrence.expr) && joins[occurrence.static_origin.0 as usize].is_none() {
            let environment = result_phase_environment_for_owner(
                plan,
                occurrence.static_origin,
                functionized_units,
            )?;
            summarize_result_phase(
                plan,
                occurrence.static_origin,
                functionized_units,
                words,
                visits_operands,
                &environment,
                &mut joins,
            )?;
        }
    }
    Ok(joins)
}

impl StaticTransitionPlan<'_> {
    /// Keep the original source identity for every potential feedback join.
    /// Re-planning must never reinterpret a previously refused origin.
    pub(in crate::cranelift_backend) fn check_forced_source_expr_identity(
        &self,
        forced: &BTreeSet<StaticOriginId>,
        original: &mut std::collections::BTreeMap<StaticOriginId, *const RuntimeExpr>,
    ) -> Result<(), CraneliftBackendError> {
        if original.is_empty() {
            if !forced.is_empty() {
                return Err(planner_error("forced join has no initial source identity"));
            }
            for occurrence in self.source_occurrences.iter().flatten() {
                if is_source_join(occurrence.expr) {
                    original.insert(occurrence.static_origin, occurrence.expr);
                }
            }
        } else {
            for &origin in forced {
                let initial = original.get(&origin).ok_or_else(|| {
                    planner_error("refused scalar join was not an initial source join")
                })?;
                let replanned = self.source_occurrence(origin)?;
                if !std::ptr::eq(*initial, replanned) {
                    return Err(planner_error(
                        "refused scalar join changed source expression across re-planning",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl<'src> Planner<'src> {
    pub(super) fn intern_trap(
        &mut self,
        trap: &RuntimeTrap,
    ) -> Result<PlannedTrapIdentity, CraneliftBackendError> {
        if let Some(index) = self
            .plan
            .trap_catalog
            .iter()
            .position(|candidate| candidate == trap)
        {
            return u32::try_from(index + 1)
                .map(PlannedTrapIdentity)
                .map_err(|_| planner_capacity_error("trap identity exhausted"));
        }
        self.plan.trap_catalog.push(trap.clone());
        u32::try_from(self.plan.trap_catalog.len())
            .map(PlannedTrapIdentity)
            .map_err(|_| planner_capacity_error("trap identity exhausted"))
    }
}

impl<'src> StaticTransitionPlan<'src> {
    /// Consume the planner-owned result contract for one source join.
    ///
    /// The token is keyed only by the opaque origin. Diagnostic labels and
    /// lowered values do not participate in selection.
    pub(in crate::cranelift_backend) fn join_plan_token(
        &self,
        origin: StaticOriginId,
    ) -> Result<JoinPlanToken, CraneliftBackendError> {
        self.join_plan_token_if_planned(origin)?
            .ok_or_else(|| planner_error("static origin has no planned source join"))
    }

    /// Join a nested producer's local control-flow topology with the result
    /// interface of the composed outer frame. The local occurrence still owns
    /// predecessor existence; the outer occurrence owns the value lanes. This
    /// is the explicit interface morphism used when producer lowering keeps the
    /// process-object frame composed instead of lowering the inner Match as a
    /// standalone value.
    pub(in crate::cranelift_backend) fn composed_join_plan_token(
        &self,
        local_origin: StaticOriginId,
        result_origin: StaticOriginId,
    ) -> Result<JoinPlanToken, CraneliftBackendError> {
        let local = self.join_plan_token(local_origin)?;
        let result = self.join_plan_token(result_origin)?;
        Ok(JoinPlanToken {
            origin: local.origin,
            lanes_of: result.origin,
            representation: result.representation,
            has_continuing_predecessor: local.has_continuing_predecessor,
        })
    }

    /// Whether a branch whose arms met refused scalar lanes is planned as a word itself.
    /// Then it is joined first, and what follows is lowered once. No word can carry a
    /// function. If its arms may hold one, only the join that the lanes belong to becomes
    /// a word, and each arm goes on into it as before.
    pub(in crate::cranelift_backend) fn refused_branch_takes_a_word(
        &self,
        branch: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        Ok(!may_hold_a_function(self.source_occurrence(branch)?))
    }

    /// Whether a source join may be consumed through the process-composed
    /// CarrierWord interface. Every such emitter supplies a source Match;
    /// this domain may include Matches that take another route at emission.
    /// The pre-schema transport set is available when aggregate owners are
    /// chosen, and agrees with the post-ownership transport set at closeout.
    pub(in crate::cranelift_backend) fn join_may_take_process_carrier(
        &self,
        origin: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        if self.pre_schema_transport_sources.is_empty() {
            return Ok(false);
        }
        let occurrence = self
            .source_occurrences
            .get(origin.0 as usize)
            .and_then(Option::as_ref)
            .ok_or_else(|| {
                planner_error("process-carrier domain names an origin outside the plan")
            })?;
        Ok(matches!(occurrence.expr, RuntimeExpr::Match { .. }))
    }

    /// Whether a branch whose arms go on into a match has a word when it is joined before
    /// that match. `own` is what its own plan says. With checked transports every `Match`
    /// has a word, and no other branch can be joined there.
    pub(in crate::cranelift_backend) fn feeding_branch_has_word(
        &self,
        origin: StaticOriginId,
        own: JoinResultRepresentation,
    ) -> Result<bool, CraneliftBackendError> {
        if self.pre_schema_transport_sources.is_empty() {
            return Ok(own == JoinResultRepresentation::CarrierWord);
        }
        self.join_may_take_process_carrier(origin)
    }

    /// Use one nested producer's topology with the process-object result
    /// interface when the active continuation stores that interface outside the
    /// explicit eliminator suffix.
    pub(in crate::cranelift_backend) fn process_composed_join_plan_token(
        &self,
        local_origin: StaticOriginId,
    ) -> Result<JoinPlanToken, CraneliftBackendError> {
        if !self.join_may_take_process_carrier(local_origin)? {
            return Err(planner_error(
                "a process-composed join token was requested outside its planned domain",
            ));
        }
        let local = self.join_plan_token(local_origin)?;
        Ok(JoinPlanToken {
            origin: local.origin,
            lanes_of: local.origin,
            representation: JoinResultRepresentation::CarrierWord,
            has_continuing_predecessor: local.has_continuing_predecessor,
        })
    }

    /// Project the authoritative join population onto one traversal entry.
    ///
    /// `None` means this validated source occurrence is not a join. Lowering
    /// therefore never maintains a second spelling inventory of join forms.
    pub(in crate::cranelift_backend) fn join_plan_token_if_planned(
        &self,
        origin: StaticOriginId,
    ) -> Result<Option<JoinPlanToken>, CraneliftBackendError> {
        let planned = self
            .join_results
            .get(origin.0 as usize)
            .ok_or_else(|| planner_error("static origin is outside the join result plan"))?;
        Ok(planned.map(|planned| JoinPlanToken {
            origin,
            lanes_of: origin,
            representation: planned.representation,
            has_continuing_predecessor: planned.has_continuing_predecessor,
        }))
    }

    /// Every source-join contract owned by one generated emission.
    ///
    /// `(function, body_occurrence)` is the existing planner-issued emission
    /// identity. A realized checked-IH body can occur both in its source unit
    /// and in one or more retained workers, so source ownership alone is not an
    /// emission partition. This projection keeps the source owner as the
    /// traversal boundary, but assigns nested retained bodies to their own ABI
    /// descriptors. A realized transfer target itself remains in the source
    /// emission; only its retained body interior moves behind the worker's real
    /// call boundary.
    pub(in crate::cranelift_backend) fn required_join_origins(
        &self,
        function: PredeclaredFunctionId,
        body_occurrence: StaticOriginId,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        self.emission_source_origins(function, body_occurrence)?
            .into_iter()
            .filter_map(|origin| {
                self.join_results
                    .get(origin.0 as usize)
                    .copied()
                    .flatten()
                    .map(|_| Ok(origin))
            })
            .collect()
    }

    /// Find the single emittable unit whose source emission contains `origin`.
    /// No match or an ambiguous match is not authority for selected pending
    /// join accounting; the caller keeps its fail-closed (J) refusal.
    pub(in crate::cranelift_backend::planning) fn unique_emission_containing(
        &self,
        origin: StaticOriginId,
    ) -> Result<Option<(PredeclaredFunctionId, StaticOriginId)>, CraneliftBackendError> {
        let mut found = None;
        for unit in self.emittable_units()? {
            // A specialized declaration's generic descriptor is retained to
            // describe the source ABI; it does not emit the source a third time.
            if self.closure_arguments.static_declarations.contains(&unit.function()) {
                continue;
            }
            let identity = (unit.function(), unit.body_occurrence());
            if !self.emission_source_origins(identity.0, identity.1)?.contains(&origin) {
                continue;
            }
            if found.replace(identity).is_some() {
                return Ok(None);
            }
        }
        Ok(found)
    }

    /// The exact source occurrences lowered by one predeclared emission.
    ///
    /// Retained-worker descriptors are already sealed by the ABI plane. This
    /// method projects their nesting; it neither mints an emission identity nor
    /// reads a runtime selector. Base source units keep each realized transfer
    /// target, while a retained worker stops at a nested worker boundary.
    pub(in crate::cranelift_backend) fn emission_source_origins(
        &self,
        function: PredeclaredFunctionId,
        body_occurrence: StaticOriginId,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let units = self.emittable_units()?;
        let matching = units
            .iter()
            .filter(|unit| unit.function() == function)
            .collect::<Vec<_>>();
        let [unit] = matching.as_slice() else {
            return Err(planner_error(
                "source-emission identity does not name exactly one emittable unit",
            ));
        };
        if unit.body_occurrence() != body_occurrence {
            return Err(planner_error(
                "source-emission body disagrees with its planner-issued unit identity",
            ));
        }
        self.source_origins_of_unit(unit, &self.source_emission_workers(&units))
    }

    /// Those of `units` that are retained closure bodies and own no source occurrence.
    pub(super) fn source_emission_workers<'plan>(
        &self,
        units: &[EmittableUnit<'plan>],
    ) -> Vec<EmittableUnit<'plan>> {
        units
            .iter()
            .filter(|candidate| {
                matches!(candidate.definition(), AbiUnitDefinition::ClosureBody { .. })
                    && !self.semantic.plans_function(candidate.function())
            })
            .copied()
            .collect()
    }

    /// [`Self::emission_source_origins`] of `unit`, the only one with its function, where
    /// `workers` are the [`Self::source_emission_workers`] of all units.
    pub(super) fn source_origins_of_unit(
        &self,
        unit: &EmittableUnit<'_>,
        workers: &[EmittableUnit<'_>],
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let (function, body_occurrence) = (unit.function(), unit.body_occurrence());
        // A specialization owns a distinct emission of the same source
        // population. Read the source partition by the source owner, never
        // substitute that owner for the emission's function identity.
        let source_owner = match unit.definition() {
            AbiUnitDefinition::ClosureArgumentSpecialization { specialization } => {
                self.closure_argument_specialization(specialization)?.original_owner
            }
            _ => function,
        };
        let base = self.semantic.plans_function(source_owner);

        let mut owned = if base {
            self.occurrence_index.origins_owned_by(source_owner)
        } else {
            self.source_origins_in_owner_subtree(body_occurrence)?
        };

        if base {
            for worker in workers {
                let AbiUnitDefinition::ClosureBody {
                    defining_origin, ..
                } = worker.definition()
                else {
                    return Err(planner_error(
                        "a non-source emission is not a retained closure body",
                    ));
                };
                if self.semantic.function_owner(defining_origin)? != Some(source_owner) {
                    continue;
                }
                for nested in self.source_origins_in_owner_subtree(worker.body_occurrence())? {
                    owned.remove(&nested);
                }
                // The realized transfer endpoint remains part of the in-place
                // source emission even though its retained interior has a
                // distinct worker realization.
                owned.insert(worker.body_occurrence());
            }
        } else {
            let snapshot = owned.clone();
            for worker in workers {
                if worker.function() == function {
                    continue;
                }
                let AbiUnitDefinition::ClosureBody {
                    defining_origin, ..
                } = worker.definition()
                else {
                    return Err(planner_error(
                        "a non-source emission is not a retained closure body",
                    ));
                };
                if !snapshot.contains(&defining_origin) {
                    continue;
                }
                for nested in self.source_origins_in_owner_subtree(worker.body_occurrence())? {
                    owned.remove(&nested);
                }
            }
        }
        Ok(owned)
    }

    pub(in crate::cranelift_backend) fn source_origins_in_owner_subtree(
        &self,
        root: StaticOriginId,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let owner = self
            .semantic
            .function_owner(root)?
            .ok_or_else(|| planner_error("source subtree root has no function owner"))?;
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(origin) = pending.pop() {
            if !visited.insert(origin) {
                continue;
            }
            if self.semantic.function_owner(origin)? != Some(owner) {
                visited.remove(&origin);
                continue;
            }
            pending.extend(self.semantic.child_origins(origin)?.iter().copied());
        }
        Ok(visited)
    }

    /// Planned joins in one source subtree that remain in its function owner.
    ///
    /// This is the structural population used when lowering proves that a
    /// branch is statically unselected. The traversal follows the semantic
    /// plane's validated positional-child inventory, never a second
    /// `RuntimeExpr` spelling list, and stops at declared-unit owner
    /// boundaries. A closure body in a dead outer branch is still validated
    /// when its own generated function is emitted.
    pub(in crate::cranelift_backend) fn source_join_origins_in_owner_subtree(
        &self,
        root: StaticOriginId,
    ) -> Result<BTreeSet<StaticOriginId>, CraneliftBackendError> {
        let owner = self
            .semantic
            .function_owner(root)?
            .ok_or_else(|| planner_error("source subtree root has no function owner"))?;
        let mut pending = vec![root];
        let mut visited = BTreeSet::new();
        let mut joins = BTreeSet::new();
        while let Some(origin) = pending.pop() {
            if !visited.insert(origin) {
                continue;
            }
            if self.semantic.function_owner(origin)? != Some(owner) {
                continue;
            }
            let index = origin.0 as usize;
            let occurrence = self
                .source_occurrences
                .get(index)
                .and_then(Option::as_ref)
                .ok_or_else(|| planner_error("source subtree names no planned occurrence"))?;
            if occurrence.static_origin != origin {
                return Err(planner_error(
                    "source subtree occurrence disagrees with its positional origin",
                ));
            }
            if is_source_join(occurrence.expr) {
                joins.insert(origin);
            }
            pending.extend(self.semantic.child_origins(origin)?.iter().copied());
        }
        Ok(joins)
    }

    pub(in crate::cranelift_backend) fn trap_identity(
        &self,
        trap: &RuntimeTrap,
    ) -> Result<PlannedTrapIdentity, CraneliftBackendError> {
        self.trap_catalog
            .iter()
            .position(|candidate| candidate == trap)
            .ok_or_else(|| {
                planner_error(format!(
                    "trap outcome has no planner-bound identity: {trap:?}"
                ))
            })
            .and_then(|index| {
                u32::try_from(index + 1)
                    .map(PlannedTrapIdentity)
                    .map_err(|_| planner_capacity_error("trap identity exhausted"))
            })
    }

    pub(in crate::cranelift_backend) fn trap_catalog(&self) -> Vec<RuntimeTrap> {
        self.trap_catalog.clone()
    }

    pub(super) fn validate_join_result_plan(&self) -> Result<(), CraneliftBackendError> {
        if self.join_results.len() != self.source_occurrences.len() {
            return Err(planner_error(
                "join result plan is not dense over the occurrence table",
            ));
        }
        for (index, (occurrence, join)) in self
            .source_occurrences
            .iter()
            .zip(&self.join_results)
            .enumerate()
        {
            match (occurrence, join) {
                (Some(occurrence), Some(_)) if is_source_join(occurrence.expr) => {
                    if occurrence.static_origin.0 as usize != index {
                        return Err(planner_error(
                            "join result entry is not keyed by its source origin",
                        ));
                    }
                }
                (Some(occurrence), None) if !is_source_join(occurrence.expr) => {}
                (Some(_), None) => {
                    return Err(planner_error(
                        "source join occurrence has no result representation",
                    ));
                }
                (Some(_), Some(_)) => {
                    return Err(planner_error(
                        "join result entry names a non-join source occurrence",
                    ));
                }
                (None, Some(_)) => {
                    return Err(planner_error(
                        "join result entry names no source occurrence",
                    ));
                }
                (None, None) => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::super::tests::{container_fold, trap};
    use super::super::{
        governed_nested_resource_bracket, plan_static_transition_graph_with_symbols, AbiRootIngress,
    };
    use super::*;
    use crate::{RuntimeMatchCase, RuntimeValue};

    /// Promise: durable invariant. MEASURED: a forced inner source Match and
    /// its enclosing Match both use carrier joins; with no forced origins both
    /// use native scalar lanes. CLAIMED: refusal propagates through continuing
    /// answer paths. GAP: lowerer admission and driver retry are separate pins.
    #[test]
    fn scalar_join_feedback_forced_child_propagates_to_enclosing_join() {
        let inner = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            cases: vec![RuntimeMatchCase {
                constructor: "ctor:fixture::Bool::True".to_string(),
                binders: 0,
                body: RuntimeExpr::Construct {
                    constructor: "ctor:fixture::Option::Some".to_string(),
                    args: vec![RuntimeExpr::Value(RuntimeValue::Int(7.into()))],
                },
            }],
            default: trap("inner match default"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let expr = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            cases: vec![RuntimeMatchCase {
                constructor: "ctor:fixture::Bool::True".to_string(),
                binders: 0,
                body: inner,
            }],
            default: trap("outer match default"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let symbols = crate::NativeProcessSymbols::legacy_prelude();
        let plan = |forced: BTreeSet<StaticOriginId>| {
            super::super::plan_static_transition_graph_with_symbols_and_forced_carrier(
                &expr,
                &BTreeMap::new(),
                &symbols,
                AbiRootIngress::Value,
                true,
                &WordJoins {
                    refused: forced,
                    ..WordJoins::only_refused()
                },
            )
            .expect("fixture plans")
        };
        let initial = plan(BTreeSet::new());
        let outer = initial.root_static_origin().expect("outer source origin");
        let inner = initial.semantic.child_origin(outer, 1).expect("inner origin");
        for origin in [inner, outer] {
            assert_eq!(
                initial.join_plan_token(origin).expect("unforced source join").representation,
                JoinResultRepresentation::NativeScalarPair
            );
        }
        let forced = plan(BTreeSet::from([inner]));
        // Parent first: a missing phase propagation fails at the enclosing
        // join, even if the forced child's own result pin would also fail.
        for origin in [outer, inner] {
            assert_eq!(
                forced.join_plan_token(origin).expect("carrier source join").representation,
                JoinResultRepresentation::CarrierWord,
                "a forced child must also demote its continuing parent"
            );
        }
    }

    fn d8_mixed_join(swapped: bool) -> RuntimeExpr {
        let carried = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Carried".to_string(),
            binders: 0,
            body: RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: Vec::new(),
                    body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(11.into()))),
                }),
                args: Vec::new(),
            },
        };
        let specialized = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Specialized".to_string(),
            binders: 0,
            body: RuntimeExpr::Value(RuntimeValue::Int(7.into())),
        };
        RuntimeExpr::Match {
            // Deliberately specialized: the scrutinee phase is not the result
            // representation selector.
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Constructor {
                constructor: "ctor:fixture::D8::Carried".to_string(),
                args: Vec::new(),
            })),
            cases: if swapped {
                vec![specialized, carried]
            } else {
                vec![carried, specialized]
            },
            default: trap("D8 mixed join default"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        }
    }

    fn d8_functionized_plan(
        expr: &RuntimeExpr,
    ) -> Result<StaticTransitionPlan<'_>, CraneliftBackendError> {
        plan_static_transition_graph_with_symbols(
            expr,
            &BTreeMap::new(),
            &crate::NativeProcessSymbols::legacy_prelude(),
            AbiRootIngress::Value,
            true,
        )
    }

    fn d8_environment_join(swapped: bool) -> RuntimeExpr {
        let carried = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Carried".to_string(),
            binders: 0,
            body: RuntimeExpr::Var(0),
        };
        let specialized = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Specialized".to_string(),
            binders: 0,
            body: RuntimeExpr::Value(RuntimeValue::Int(7.into())),
        };
        RuntimeExpr::Let {
            value: Box::new(RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::LexicalClosure {
                    captures: Vec::new(),
                    params: Vec::new(),
                    body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(11.into()))),
                }),
                args: Vec::new(),
            }),
            body: Box::new(RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Constructor {
                    constructor: "ctor:fixture::D8::Carried".to_string(),
                    args: Vec::new(),
                })),
                cases: if swapped {
                    vec![specialized, carried]
                } else {
                    vec![carried, specialized]
                },
                default: trap("D8 environment join default"),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            }),
        }
    }

    fn assert_d8_environment_join_is_carrier(swapped: bool) {
        let expr = d8_environment_join(swapped);
        let plan = d8_functionized_plan(&expr).expect("environment join plans");
        let root = plan.root_static_origin().expect("root origin");
        let join = plan
            .semantic
            .child_origin(root, 1)
            .expect("let body origin");
        let token = plan
            .join_plan_token(join)
            .expect("nested environment join has one plan entry");
        assert_eq!(
            token.representation,
            JoinResultRepresentation::CarrierWord,
            "the exact nested join lost its let-bound declared-unit result"
        );
    }

    fn d8_bound_callable_join(swapped: bool) -> RuntimeExpr {
        let carried_call = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Call".to_string(),
            binders: 0,
            body: RuntimeExpr::Call {
                callee: Box::new(RuntimeExpr::Var(0)),
                args: Vec::new(),
            },
        };
        let specialized = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Specialized".to_string(),
            binders: 0,
            body: RuntimeExpr::Value(RuntimeValue::Int(7.into())),
        };
        RuntimeExpr::Let {
            value: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: Vec::new(),
                body: Box::new(RuntimeExpr::Value(RuntimeValue::Int(11.into()))),
            }),
            body: Box::new(RuntimeExpr::Match {
                scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Constructor {
                    constructor: "ctor:fixture::D8::Call".to_string(),
                    args: Vec::new(),
                })),
                cases: if swapped {
                    vec![specialized, carried_call]
                } else {
                    vec![carried_call, specialized]
                },
                default: trap("D8 bound callable join default"),
                borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
            }),
        }
    }

    fn assert_d8_bound_callable_join_is_carrier(swapped: bool) {
        let expr = d8_bound_callable_join(swapped);
        let plan = d8_functionized_plan(&expr).expect("bound callable join plans");
        let root = plan.root_static_origin().expect("root origin");
        let join = plan
            .semantic
            .child_origin(root, 1)
            .expect("let body origin");
        let token = plan
            .join_plan_token(join)
            .expect("nested bound-callable join has one plan entry");
        assert_eq!(
            token.representation,
            JoinResultRepresentation::CarrierWord,
            "the exact nested join lost the bound closure's callable result"
        );
    }

    fn d8_abi_parameter_join(swapped: bool) -> RuntimeExpr {
        let carried = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Carried".to_string(),
            binders: 0,
            body: RuntimeExpr::Var(0),
        };
        let specialized = RuntimeMatchCase {
            constructor: "ctor:fixture::D8::Specialized".to_string(),
            binders: 0,
            body: RuntimeExpr::Value(RuntimeValue::Int(7.into())),
        };
        RuntimeExpr::Call {
            callee: Box::new(RuntimeExpr::LexicalClosure {
                captures: Vec::new(),
                params: vec!["carried".to_string()],
                body: Box::new(RuntimeExpr::Match {
                    scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Constructor {
                        constructor: "ctor:fixture::D8::Carried".to_string(),
                        args: Vec::new(),
                    })),
                    cases: if swapped {
                        vec![specialized, carried]
                    } else {
                        vec![carried, specialized]
                    },
                    default: trap("D8 ABI parameter join default"),
                    borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
                }),
            }),
            args: vec![RuntimeExpr::Value(RuntimeValue::Int(11.into()))],
        }
    }

    fn d8_abi_parameter_join_origin(
        plan: &StaticTransitionPlan<'_>,
    ) -> Result<StaticOriginId, CraneliftBackendError> {
        let root = plan.root_static_origin()?;
        let callee = plan.semantic.child_origin(root, 0)?;
        plan.semantic.child_origin(callee, 0)
    }

    #[test]
    fn d8_mixed_join_plan_is_carrier_and_arm_order_independent() {
        for swapped in [false, true] {
            let expr = d8_mixed_join(swapped);
            let plan = d8_functionized_plan(&expr).expect("mixed join plans");
            let token = plan
                .join_plan_token(plan.root_static_origin().expect("root origin"))
                .expect("root join has one plan entry");
            assert_eq!(
                token.representation,
                JoinResultRepresentation::CarrierWord,
                "specialized scrutinee or first-arm order selected a native merge"
            );
            assert!(
                token.has_continuing_predecessor,
                "mixed join lost both continuing predecessors"
            );
        }
    }

    /// MEASURED: the exact nested source join receives `CarrierWord` when one
    /// arm forwards a declared-unit result through a de Bruijn environment
    /// insertion, independently of arm order.
    ///
    /// CLAIMED: D8 phase propagation is monotone through `Let`; a join cannot
    /// be planned as native merely because its carrier reaches it through a
    /// variable.
    ///
    /// GAP: this fixture does not exercise ABI parameters; the adjacent control
    /// pins that independent environment seed.
    #[test]
    fn d8_let_environment_provenance_reaches_the_exact_nested_join() {
        for swapped in [false, true] {
            assert_d8_environment_join_is_carrier(swapped);
        }
    }

    /// MEASURED: a lexical closure bound by `Let`, recovered as `Var(0)`, and
    /// invoked in one mixed-join arm makes that exact join `CarrierWord`
    /// independently of arm order.
    ///
    /// CLAIMED: D8's binder environment retains both a bound value's own phase
    /// and the phase produced when that value is invoked.
    ///
    /// GAP: this is the lexical-binder route. ABI parameters remain governed by
    /// the adjacent closed-slot control.
    #[test]
    fn d8_bound_lexical_callable_provenance_reaches_the_exact_nested_join() {
        for swapped in [false, true] {
            assert_d8_bound_callable_join_is_carrier(swapped);
        }
    }

    /// MEASURED: a functionized unit parameter is seeded from the unit ABI and
    /// reaches the exact join occurrence in the unit body.
    ///
    /// CLAIMED: phase planning uses the closed ABI slot inventory for
    /// parameter/capture environment provenance, rather than classifying every
    /// `Var` as specialized.
    ///
    /// GAP: captures share the same ABI-slot seed path and are not duplicated
    /// in this control.
    #[test]
    fn d8_abi_parameter_provenance_reaches_the_exact_nested_join() {
        for swapped in [false, true] {
            let expr = d8_abi_parameter_join(swapped);
            let plan = d8_functionized_plan(&expr).expect("ABI parameter join plans");
            let join =
                d8_abi_parameter_join_origin(&plan).expect("closure body join has an origin");
            let token = plan
                .join_plan_token(join)
                .expect("nested parameter join has one plan entry");
            assert_eq!(
                token.representation,
                JoinResultRepresentation::CarrierWord,
                "the exact nested join lost its function-unit parameter"
            );
        }
    }

    /// MEASURED before retirement: the same closed ABI-parameter fixture was
    /// `CarrierWord` under functionized emission and `NativeScalarPair` under
    /// the monolithic route, independently of arm order.
    ///
    /// CLAIMED: the validated but inert ABI plane cannot impose carrier
    /// storage on the then-retained monolithic lowering authority.
    ///
    /// GAP: this pins the planner boundary and the native/interpreter parity
    /// suite pins the resulting public observations; it does not compare every
    /// emitted block in the two authorities.
    #[test]
    fn d8_inert_abi_slots_do_not_change_recursive_descent_join_storage() {
        for swapped in [false, true] {
            let expr = d8_abi_parameter_join(swapped);
            let functionized =
                d8_functionized_plan(&expr).expect("functionized ABI parameter join plans");
            let retained = plan_static_transition_graph_with_symbols(
                &expr,
                &BTreeMap::new(),
                &crate::NativeProcessSymbols::legacy_prelude(),
                AbiRootIngress::Value,
                false,
            )
            .expect("retained ABI parameter join plans");
            for (plan, expected) in [
                (&functionized, JoinResultRepresentation::CarrierWord),
                (&retained, JoinResultRepresentation::NativeScalarPair),
            ] {
                let join = d8_abi_parameter_join_origin(plan)
                    .expect("closure body join has an origin");
                assert_eq!(
                    plan.join_plan_token(join)
                        .expect("nested parameter join has one plan entry")
                        .representation,
                    expected,
                    "inert and live ABI slots selected the same join storage"
                );
            }
        }
    }

    /// Reversible mutation: forcing all variable seeds back to the rejected
    /// `SpecializedOnly` behavior must red at the plan assertion, before any
    /// lowering or emitted block can influence the result.
    #[test]
    fn d8_variable_seed_mutation_reds_at_the_plan_boundary() {
        D8_FORCE_VARIABLE_SPECIALIZED.with(|forced| forced.set(true));
        let result = std::panic::catch_unwind(|| {
            assert_d8_environment_join_is_carrier(false);
        });
        D8_FORCE_VARIABLE_SPECIALIZED.with(|forced| forced.set(false));
        assert!(
            result.is_err(),
            "forcing the rejected variable seed did not red the plan assertion"
        );
    }

    /// Reversible population-side mutation: removing the complete callable
    /// summary from `Var` must red at the exact plan assertion before lowering.
    /// This preserves non-callable carrier seeds while deleting both facts a
    /// functionized closure contributes: its value crosses a boundary and its
    /// invocation returns a carried result.
    #[test]
    fn d8_callable_summary_removal_reds_at_the_plan_boundary() {
        D8_REMOVE_VARIABLE_CALLABLE_SUMMARY.with(|forced| forced.set(true));
        let result = std::panic::catch_unwind(|| {
            assert_d8_bound_callable_join_is_carrier(false);
        });
        D8_REMOVE_VARIABLE_CALLABLE_SUMMARY.with(|forced| forced.set(false));
        assert!(
            result.is_err(),
            "removing the bound callable summary did not red the plan assertion"
        );
    }

    #[test]
    fn d8_trap_predecessors_do_not_create_a_result_edge() {
        let mixed = d8_mixed_join(false);
        let mixed_plan = d8_functionized_plan(&mixed).expect("mixed join plans");
        let mixed_token = mixed_plan
            .join_plan_token(mixed_plan.root_static_origin().expect("mixed root"))
            .expect("mixed join token");
        assert!(mixed_token.has_continuing_predecessor);

        let all_trap = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Constructor {
                constructor: "ctor:fixture::D8::Left".to_string(),
                args: Vec::new(),
            })),
            cases: ["Left", "Right"]
                .into_iter()
                .map(|name| RuntimeMatchCase {
                    constructor: format!("ctor:fixture::D8::{name}"),
                    binders: 0,
                    body: RuntimeExpr::Trap(trap("D8 terminal arm")),
                })
                .collect(),
            default: trap("D8 all-trap default"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let all_trap_plan = d8_functionized_plan(&all_trap).expect("all-trap plans");
        let all_trap_token = all_trap_plan
            .join_plan_token(all_trap_plan.root_static_origin().expect("all-trap root"))
            .expect("all-trap join token");
        assert!(!all_trap_token.has_continuing_predecessor);
    }

    /// Durable invariant. SOURCE: Architect evt_5fnc5k2c29jzx. MEASURED: for one match after
    /// the other, whether it joins before the body of a `let` that binds it: with an end that
    /// shows data, where the other end is a variable that shows nothing, and with one that is or
    /// holds a function, a host computation or an exit code. CLAIMED: whatever a word carries
    /// joins, and nothing else. THE GAP: that the body then stands once is in
    /// `rt_native_let_joins_in_a_fold`; no program brings a function there.
    #[test]
    fn a_match_joins_before_the_body_of_a_let_if_an_end_shows_data() {
        let symbols = crate::NativeProcessSymbols::legacy_prelude();
        let choice = |chosen: RuntimeExpr, other: RuntimeExpr| RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            cases: [("True", chosen), ("False", other)]
                .map(|(name, body)| RuntimeMatchCase {
                    constructor: format!("ctor:fixture::Bool::{name}"),
                    binders: 0,
                    body,
                })
                .into(),
            default: trap("no case"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let number = || RuntimeExpr::Value(RuntimeValue::Int(7.into()));
        let function = || RuntimeExpr::Closure {
            captures: Vec::new(),
            params: vec!["x".to_string()],
            body: Box::new(RuntimeExpr::Var(0)),
        };
        let made = |constructor: &str, field: RuntimeExpr| RuntimeExpr::Construct {
            constructor: constructor.to_string(),
            args: vec![field],
        };
        let some = "ctor:fixture::Option::Some";
        let sum = RuntimeExpr::PrimitiveCall {
            primitive: crate::RuntimePrimitive {
                symbol: "add_int".to_string(),
                partiality: crate::RuntimePartiality::Total,
            },
            args: vec![number(), number()],
        };
        let behind_a_let = RuntimeExpr::Let {
            value: Box::new(function()),
            body: Box::new(choice(number(), RuntimeExpr::Var(0))),
        };
        for (end, joins) in [
            (number(), true),
            (sum, true),
            (behind_a_let, true),
            (RuntimeExpr::Value(RuntimeValue::Bytes(Vec::new())), true),
            (made(some, number()), true),
            (RuntimeExpr::Var(3), false),
            (function(), false),
            (made(some, function()), false),
            (made(&symbols.itree_ret, number()), false),
            (made(&symbols.exit_failure, number()), false),
        ] {
            for (chosen, other) in [
                (end.clone(), RuntimeExpr::Var(1)),
                (RuntimeExpr::Var(1), end.clone()),
            ] {
                let value = choice(chosen, other);
                let found = match_joins_before_let_body(&symbols, &value);
                assert_eq!(found, joins, "{value:?}");
            }
            // What is no match has nothing to join.
            assert!(!match_joins_before_let_body(&symbols, &end));
        }
    }

    /// Durable invariant. SOURCE: `36 §2.4`, a host operation answers its response type.
    /// MEASURED: the planned storage of a match with an operation's answer in one arm and
    /// a number in the other, for an operation that answers a `Result` and for the one
    /// that answers a truth value, and of a match that takes a field out of the answer.
    /// CLAIMED: the planner takes a word where lowering would refuse scalar lanes, and
    /// only there. THE GAP: the arms are built here; `rt_native_service_loop_constant_stack`
    /// has a program that is lowered once because of it.
    #[test]
    fn a_join_that_returns_a_hosts_answer_is_a_word_at_the_first_attempt() {
        let number = || RuntimeExpr::Value(RuntimeValue::Int(7.into()));
        use ken_host::HostOpV1::{BufferThaw, ConsoleIsTerminal};
        let answer = |operation| RuntimeExpr::Effect {
            family: "decl:fixture::FSOp".to_string(),
            operation,
            capability: None,
            args: match operation {
                // The buffer, the start and the octets. The buffer is part of the answer.
                BufferThaw => vec![number(), number(), number()],
                _ => vec![number()],
            },
            bracket_acquire: None,
        };
        let choice = |chosen: RuntimeExpr, other: RuntimeExpr| RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            cases: [("True", chosen), ("False", other)]
                .map(|(name, body)| RuntimeMatchCase {
                    constructor: format!("ctor:fixture::Bool::{name}"),
                    binders: 0,
                    body,
                })
                .into(),
            default: trap("no case"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let bound = |operation| RuntimeExpr::Let {
            value: Box::new(answer(operation)),
            body: Box::new(RuntimeExpr::Var(0)),
        };
        let field = |operation| RuntimeExpr::Match {
            scrutinee: Box::new(answer(operation)),
            cases: vec![RuntimeMatchCase {
                constructor: "ctor:fixture::Result::Ok".to_string(),
                binders: 1,
                body: RuntimeExpr::Var(0),
            }],
            default: trap("no case"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let truth = || RuntimeExpr::Value(RuntimeValue::Bool(false));
        for (label, expr, expected) in [
            ("an answer", choice(answer(BufferThaw), number()), JoinResultRepresentation::CarrierWord),
            ("the other arm", choice(number(), answer(BufferThaw)), JoinResultRepresentation::CarrierWord),
            ("a bound answer", choice(bound(BufferThaw), number()), JoinResultRepresentation::CarrierWord),
            ("a truth value", choice(answer(ConsoleIsTerminal), truth()), JoinResultRepresentation::NativeScalarPair),
            ("a field", field(BufferThaw), JoinResultRepresentation::NativeScalarPair),
        ] {
            let plan = d8_functionized_plan(&expr).expect("the join plans");
            let root = plan.root_static_origin().expect("a root");
            let token = plan.join_plan_token(root).expect("a planned join");
            assert_eq!(token.representation, expected, "{label}");
        }
    }

    #[test]
    fn d8_join_plan_is_a_bijection_with_source_join_occurrences() {
        let expr = governed_nested_resource_bracket(3);
        let plan = d8_functionized_plan(&expr).expect("bracket plans");
        for (occurrence, join) in plan.source_occurrences.iter().zip(&plan.join_results) {
            assert_eq!(
                occurrence
                    .as_ref()
                    .is_some_and(|occurrence| is_source_join(occurrence.expr)),
                join.is_some(),
                "join-plan population differs from the source-join population"
            );
        }

        let mut missing = plan.clone();
        let index = missing
            .join_results
            .iter()
            .position(Option::is_some)
            .expect("governed bracket has a source join");
        missing.join_results[index] = None;
        assert_eq!(
            missing.validate_join_result_plan().unwrap_err(),
            planner_error("source join occurrence has no result representation")
        );
    }

    // SOURCE: spec/10-kernel/14-inductive.md §3.2 (a nested argument contributes
    // a lifted hypothesis to its method) and
    // spec/30-surface/34-data-match.md §3.1.1.
    // Promise class: durable invariant. MEASURED: under a binding that holds a
    // written number and then one that holds a call's result, a match in a
    // container's case answers with the nearest name outside the case; the join
    // of that match carries a word, as a call's result does. CLAIMED: the walk
    // that chooses how a join passes its value counts a container's result among
    // the names its case binds.
    // THE GAP: no source program is known that reaches this walk with such a
    // case, so the case is built here.
    #[test]
    fn a_containers_result_is_counted_where_a_join_is_represented() {
        let number = |value: i64| RuntimeExpr::Value(RuntimeValue::Int(value.into()));
        let case = |name: &str, body| RuntimeMatchCase {
            constructor: format!("ctor:fixture::Bool::{name}"),
            binders: 0,
            body,
        };
        let joined = RuntimeExpr::Match {
            scrutinee: Box::new(RuntimeExpr::Value(RuntimeValue::Bool(true))),
            cases: vec![case("True", RuntimeExpr::Var(4)), case("False", number(7))],
            default: trap("container join default"),
            borrowed_lane: ken_runtime_support::BorrowedLaneAdmission::ByCaseFamily,
        };
        let expr = RuntimeExpr::Let {
            value: Box::new(number(5)),
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(RuntimeExpr::Call {
                    callee: Box::new(RuntimeExpr::LexicalClosure {
                        captures: Vec::new(),
                        params: Vec::new(),
                        body: Box::new(number(11)),
                    }),
                    args: Vec::new(),
                }),
                body: Box::new(container_fold(joined)),
            }),
        };
        let plan = d8_functionized_plan(&expr).expect("plans");
        let child = |origin, position| plan.semantic.child_origin(origin, position).unwrap();
        let root = plan.root_static_origin().unwrap();
        let join = child(child(child(root, 1), 1), 1);
        assert_eq!(
            plan.join_plan_token(join).expect("the match joins").representation,
            JoinResultRepresentation::CarrierWord,
        );
    }
}
