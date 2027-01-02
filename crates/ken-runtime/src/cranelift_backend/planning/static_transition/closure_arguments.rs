//! Occurrence-scoped classification of static closure formals. The declaration
//! seed names the binder run; nested closure bodies start a different scope.

use super::call_view::CallView;
use super::{
    AbiUnitDefinition, ContinuationEmissionOwner, PredeclaredFunctionId, StaticOriginId,
    StaticTransitionPlan,
    planner_capacity_error, planner_error,
};
use super::abi::AbiCaptureProvenance;
use super::continuations::EffectiveInstance;
use super::continuations::BodyEmissionDisposition;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(in crate::cranelift_backend) struct ClosureArgumentSpecializationId(pub(super) u32);

/// Which overrides of a closure-argument specialization are templates and not
/// callable workers, for every specialization; see
/// [`StaticTransitionPlan::closure_argument_template_overrides`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ClosureArgumentTemplateOverrides {
    /// For each template-only body, the specializations under whose emission
    /// root some continuation selects it.
    selecting: BTreeMap<StaticOriginId, BTreeSet<ClosureArgumentSpecializationId>>,
    scopes: BTreeMap<ClosureArgumentSpecializationId, ClosureArgumentSpecializationId>,
}

impl ClosureArgumentTemplateOverrides {
    /// Whether `body`, one of the worker overrides of `specialization`, is a
    /// template there.
    pub(in crate::cranelift_backend) fn is_template(
        &self,
        specialization: ClosureArgumentSpecializationId,
        body: StaticOriginId,
    ) -> bool {
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        super::count_planning_work(|work| work.template_override_reads += 1);
        self.selecting.get(&body).is_some_and(|roots| {
            roots.contains(&specialization)
                || self.scopes.get(&specialization).is_some_and(|scope| roots.contains(scope))
        })
    }
}

/// The plan family whose record raised a closure-argument owner refusal.
/// Every family shares one refusal text, so the text alone cannot say which
/// raised it; this identity is observable only through test support.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum ClosureArgumentOwnerFamily {
    ContinuationSpecializations,
    ContinuationCalls,
    ContinuationContexts,
    /// The boundary-continuation result proof read at its authorization.
    ProofAuthorization,
    Fusion,
    StaticResponseContinuations,
    BracketRows,
    HandlerResumptions,
    RelayDrivePairs,
    RelayRoutes,
    RecursiveResidualDispositions,
    RecursiveCarrierBoxedStores,
    ProducerAlternativeSets,
    CheckedIhEnvironmentTransports,
    /// The per-source-occurrence aggregate ownership meet, whose wrapped
    /// residual copies disagree on arena ownership across emission roots.
    AggregateOwnershipMeet,
    /// A handler-owned Deferred drive's selecting unit at its Vis.
    DeferredDriveUnits,
    PerEmitterMaterializations,
    UnclassifiedMaterializations,
    SelectedPendingCalls,
    /// The pending returned-Vis settlement's frame owners.
    /// A reader of the four-coordinate call selector that is not re-issued
    /// per specialization and met the per-replacement copies of one call.
    ContinuationCallSelector,
    /// Native lowering of a continuation a closure-argument specialization
    /// emits; every plan family admitted it.
    ContinuationLowering,
    /// A static response argument whose free variable is a static closure
    /// value of a closure-argument specialization (a static formal or static
    /// capture slot): substitution of its run words is not built.
    StaticClosureResponseArguments,
}

impl ClosureArgumentOwnerFamily {
    #[cfg(feature = "px8-ds-test-support")]
    fn name(self) -> &'static str {
        match self {
            Self::ContinuationSpecializations => "continuations.specializations",
            Self::ContinuationCalls => "continuations.calls",
            Self::ContinuationContexts => "continuations.contexts",
            Self::ProofAuthorization => "continuations.result_proof_authorization",
            Self::Fusion => "fusion.installed_keys",
            Self::StaticResponseContinuations => "responses.static_response_continuations",
            Self::BracketRows => "responses.bracket_rows",
            Self::HandlerResumptions => "responses.handler_resumptions",
            Self::RelayDrivePairs => "responses.relay_drive_pairs",
            Self::RelayRoutes => "responses.relay_routes",
            Self::RecursiveResidualDispositions => "aggregates.recursive_residual_dispositions",
            Self::RecursiveCarrierBoxedStores => "aggregates.recursive_carrier_boxed_stores",
            Self::ProducerAlternativeSets => "aggregates.producer_alternative_sets",
            Self::CheckedIhEnvironmentTransports => "aggregates.checked_ih_environment_transports",
            Self::AggregateOwnershipMeet => "aggregates.aggregate_ownership_meet",
            Self::DeferredDriveUnits => "responses.deferred_drive_units",
            Self::PerEmitterMaterializations => "aggregates.per_emitter_materializations",
            Self::UnclassifiedMaterializations => "aggregates.unclassified_materializations",
            Self::SelectedPendingCalls => "pending.selected_pending_calls",
            Self::ContinuationCallSelector => "continuations.call_selector",
            Self::ContinuationLowering => "lowering.closure_argument_continuations",
            Self::StaticClosureResponseArguments => "responses.static_closure_response_arguments",
        }
    }
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static OWNER_REFUSALS: std::cell::RefCell<Option<Vec<&'static str>>> =
        const { std::cell::RefCell::new(None) };
    static SUPPRESS_CONTINUATION_REISSUE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static IGNORE_TEMPLATE_ONLY_CAPTURING_WORKERS: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
    static AGGREGATE_OWNERSHIP_MEET_ROOT_COMPANION: std::cell::Cell<Option<bool>> =
        const { std::cell::Cell::new(None) };
    static AGGREGATE_OWNERSHIP_MEET_REFUSALS:
        std::cell::RefCell<Option<Vec<AggregateOwnershipMeetRefusalObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// One aggregate ownership meet guard refusal: the verdict inputs of the
/// group that refused, before they are folded per exact owner.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AggregateOwnershipMeetRefusalObservation {
    /// One entry per verdict input: the exact emitting owner, its emission
    /// root, and whether a residual child is arena-owned. Owner and root are
    /// identity renderings, meaningful only compared for equality.
    pub inputs: Vec<(String, String, bool)>,
}

/// Run `operation` and return every aggregate ownership meet guard refusal
/// raised inside it, in order.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_aggregate_ownership_meet_refusal_observations<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<AggregateOwnershipMeetRefusalObservation>) {
    AGGREGATE_OWNERSHIP_MEET_REFUSALS.with(|slot| {
        assert!(slot.borrow().is_none(), "meet refusal windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let refusals = AGGREGATE_OWNERSHIP_MEET_REFUSALS
        .with(|slot| slot.borrow_mut().take().expect("meet refusal window"));
    (result, refusals)
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_aggregate_ownership_meet_refusal(inputs: Vec<(String, String, bool)>) {
    AGGREGATE_OWNERSHIP_MEET_REFUSALS.with(|slot| {
        if let Some(refusals) = slot.borrow_mut().as_mut() {
            refusals.push(AggregateOwnershipMeetRefusalObservation { inputs });
        }
    });
}

/// Guard control: inside `operation`, at each site the aggregate ownership
/// meet guard groups, every emitting owner that is not its own emission root
/// gains a companion verdict owned by that root. With `opposite` the
/// companion's arena answer is the opposite one: two exact owners under one
/// root that disagree, which the guard must compare and refuse, and a guard
/// keyed by root folds. Without it the answer is the same: two owners under
/// one root that agree, which the guard must fold without refusing.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_aggregate_ownership_meet_root_companion<T>(
    opposite: bool,
    operation: impl FnOnce() -> T,
) -> T {
    AGGREGATE_OWNERSHIP_MEET_ROOT_COMPANION.with(|flag| {
        assert!(flag.get().is_none(), "meet root companion windows cannot nest");
        flag.set(Some(opposite));
    });
    let result = operation();
    AGGREGATE_OWNERSHIP_MEET_ROOT_COMPANION.with(|flag| flag.set(None));
    result
}

/// `Some(opposite)` inside a root companion window.
#[cfg(feature = "px8-ds-test-support")]
pub(super) fn aggregate_ownership_meet_root_companion() -> Option<bool> {
    AGGREGATE_OWNERSHIP_MEET_ROOT_COMPANION.with(std::cell::Cell::get)
}

/// Run `operation` and return, in order, the plan family of every
/// closure-argument owner refusal raised inside it.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_closure_argument_owner_refusal_families<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<&'static str>) {
    OWNER_REFUSALS.with(|slot| {
        assert!(slot.borrow().is_none(), "owner refusal windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let families = OWNER_REFUSALS.with(|slot| slot.borrow_mut().take().expect("owner refusal window"));
    (result, families)
}

/// CAPACITY step 7d mutation: inside `operation`, the template-only decision
/// ignores the capturing-worker class of its census. The census itself, and
/// the planning-time agreement check that reads it, are unchanged.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_template_only_capturing_worker_consumers_ignored<T>(operation: impl FnOnce() -> T) -> T {
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            IGNORE_TEMPLATE_ONLY_CAPTURING_WORKERS.with(|flag| flag.set(false));
        }
    }
    IGNORE_TEMPLATE_ONLY_CAPTURING_WORKERS.with(|flag| {
        assert!(!flag.replace(true), "template-only census mutations cannot nest");
    });
    let _restore = Restore;
    operation()
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn template_only_capturing_worker_consumers_ignored() -> bool {
    IGNORE_TEMPLATE_ONLY_CAPTURING_WORKERS.with(std::cell::Cell::get)
}

/// Revert control: inside `operation`, the continuation fixed point issues a
/// replaced owner's records under `Predeclared(O)` as before the re-issue.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_suppressed_closure_argument_continuation_reissue<T>(operation: impl FnOnce() -> T) -> T {
    SUPPRESS_CONTINUATION_REISSUE.with(|flag| {
        assert!(!flag.get(), "re-issue suppression windows cannot nest");
        flag.set(true);
    });
    let result = operation();
    SUPPRESS_CONTINUATION_REISSUE.with(|flag| flag.set(false));
    result
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn closure_argument_continuation_reissue_suppressed() -> bool {
    SUPPRESS_CONTINUATION_REISSUE.with(std::cell::Cell::get)
}

/// One static formal carried across a suspension as its capture run, as the
/// continuation projection issued it: the specialization's entry positions of
/// the run, in issue order, beside the entry header they index.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StaticFormalRunObservation {
    /// The emission root whose family carried the run.
    pub root: u32,
    pub specialization: u32,
    pub source_owner: u32,
    /// The source owner's entry position the formal held.
    pub formal: u32,
    /// The source owner's entry parameter count.
    pub source_parameters: u32,
    /// Whether the specialization is a capturing closure's worker, whose
    /// static arguments are keyed by capture ordinal rather than by entry
    /// position.
    pub capturing_scope: bool,
    pub argument_closure_origin: u32,
    pub entry_parameters: u32,
    pub entry_captures: u32,
    pub argument_captures: u32,
    /// The capture ordinal the runs start after: the source's own captures
    /// (Declaration scope) or its retained captures (capturing scope).
    pub first_run_ordinal: u32,
    /// Every static argument of the specialization, in stored order, as
    /// `(position, captures)`.
    pub arguments: Vec<(u32, u32)>,
    pub positions: Vec<u32>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static STATIC_FORMAL_RUNS: std::cell::RefCell<Option<Vec<StaticFormalRunObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `operation` and return every static formal capture run the
/// continuation projection issued inside it.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_static_formal_run_observations<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<StaticFormalRunObservation>) {
    STATIC_FORMAL_RUNS.with(|slot| {
        assert!(slot.borrow().is_none(), "static formal run windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let rows = STATIC_FORMAL_RUNS.with(|slot| slot.borrow_mut().take().expect("static formal run window"));
    (result, rows)
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn record_static_formal_run(observation: StaticFormalRunObservation) {
    STATIC_FORMAL_RUNS.with(|slot| {
        if let Some(rows) = slot.borrow_mut().as_mut() {
            rows.push(observation);
        }
    });
}

/// One installed response or bracket row, as response phase B installed it.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosureArgumentResponseRowObservation {
    /// Which plan of the window installed it, counted from 0.
    pub plan: usize,
    /// `responses.static_response_continuations` or `responses.bracket_rows`.
    pub family: &'static str,
    /// The row's identity: its continuation id, or its bracket region ordinal.
    pub id: u32,
    /// The closure-argument specialization at the row's emission root.
    pub root_specialization: Option<u32>,
    /// The source owner that specialization replaces.
    pub root_replaced_owner: Option<u32>,
    /// The emission root is `Predeclared(O)` for a replaced O.
    pub root_is_replaced_declaration: bool,
    pub effect_source_owner: u32,
    pub operation_source_owner: u32,
    /// The replaced owner the owner validator refuses this row for, under
    /// the same law it applies at validation; `None` when it admits the row.
    pub owner_refusal: Option<u32>,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static RESPONSE_ROWS:
        std::cell::RefCell<Option<(usize, Vec<ClosureArgumentResponseRowObservation>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `operation` and return every response and bracket row installed
/// inside it, in installation order.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_closure_argument_response_row_observations<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<ClosureArgumentResponseRowObservation>) {
    RESPONSE_ROWS.with(|slot| {
        assert!(slot.borrow().is_none(), "response row windows cannot nest");
        *slot.borrow_mut() = Some((0, Vec::new()));
    });
    let result = operation();
    let (_, rows) = RESPONSE_ROWS.with(|slot| slot.borrow_mut().take().expect("response row window"));
    (result, rows)
}

/// Where a transported environment's static argument run words are read.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticRunWordSite {
    Application,
    ComposedReturn,
}

/// One perturbation of a static argument run word on its way to a K call
/// that a placement transported.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaticRunWordMutation {
    Exact,
    /// Exchange the `(argument, word, slot)` of the first two static words in
    /// the envelope this site reads.
    SwapAt(StaticRunWordSite),
    /// Move every transported entry slot of a static word by this many slots.
    MoveTransportSlot(i32),
}

#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StaticRunWordObservations {
    /// Each emission of a site that reads static words, and how many it reads.
    pub reads: Vec<(StaticRunWordSite, usize)>,
    /// How often the mutation changed something.
    pub applied: usize,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static STATIC_RUN_WORDS: std::cell::RefCell<Option<(StaticRunWordMutation, StaticRunWordObservations)>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `operation` under `mutation` and return what the static run word
/// readers did inside it.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_static_run_word_mutation<T>(
    mutation: StaticRunWordMutation,
    operation: impl FnOnce() -> T,
) -> (T, StaticRunWordObservations) {
    STATIC_RUN_WORDS.with(|slot| {
        assert!(slot.borrow().is_none(), "static run word windows cannot nest");
        *slot.borrow_mut() = Some((mutation, StaticRunWordObservations::default()));
    });
    let result = operation();
    let (_, observed) = STATIC_RUN_WORDS
        .with(|slot| slot.borrow_mut().take().expect("static run word window"));
    (result, observed)
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn observe_static_run_words(
    site: StaticRunWordSite,
    envelope: &mut [super::continuations::ContinuationOrdinaryEnvelopeRole],
) {
    use super::continuations::{ContinuationOrdinaryEnvelopeRole as Role, ContinuationWorkerCaptureSource as Source};
    STATIC_RUN_WORDS.with(|slot| {
        let mut slot = slot.borrow_mut();
        let Some((mutation, observed)) = slot.as_mut() else { return };
        let mut words = envelope.iter_mut().filter_map(|role| match role {
            Role::WorkerCapture { source: source @ Source::StaticArgumentRun { .. }, .. } => Some(source),
            _ => None,
        }).collect::<Vec<_>>();
        if words.is_empty() {
            return;
        }
        observed.reads.push((site, words.len()));
        if *mutation == StaticRunWordMutation::SwapAt(site) {
            if let [first, second, ..] = words.as_mut_slice() {
                std::mem::swap(*first, *second);
                observed.applied += 1;
            }
        }
    });
}

#[cfg(feature = "px8-ds-test-support")]
pub(super) fn mutated_transport_entry_slot(declared_slot: u32) -> u32 {
    STATIC_RUN_WORDS.with(|slot| match slot.borrow_mut().as_mut() {
        Some((StaticRunWordMutation::MoveTransportSlot(by), observed)) => {
            observed.applied += 1;
            declared_slot.wrapping_add_signed(*by)
        }
        _ => declared_slot,
    })
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_closure_argument_owner_refusal(family: ClosureArgumentOwnerFamily) {
    OWNER_REFUSALS.with(|slot| {
        if let Some(rows) = slot.borrow_mut().as_mut() {
            rows.push(family.name());
        }
    });
}

/// One read of a boundary closure environment refused because its row's
/// emission root is a declaration that closure-argument specializations
/// replace: the readers the refusal propagated through, innermost first, the
/// row's own owner and seat, and the replaced declaration at its root.
#[cfg(feature = "px8-ds-test-support")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryEnvironmentOwnerRefusalObservation {
    pub readers: Vec<&'static str>,
    /// `Some(id)` when the row's owner is `Predeclared(id)` itself.
    pub predeclared_owner: Option<u32>,
    /// The replaced declaration at the row owner's emission root.
    pub replaced_owner: u32,
    pub seat: u32,
}

#[cfg(feature = "px8-ds-test-support")]
thread_local! {
    static BOUNDARY_ENVIRONMENT_OWNER_REFUSALS: std::cell::RefCell<Option<Vec<BoundaryEnvironmentOwnerRefusalObservation>>> =
        const { std::cell::RefCell::new(None) };
}

/// Run `operation` and return every boundary closure environment read refused
/// for a replaced declaration inside it, in order.
#[cfg(feature = "px8-ds-test-support")]
pub fn with_boundary_environment_owner_refusal_observations<T>(
    operation: impl FnOnce() -> T,
) -> (T, Vec<BoundaryEnvironmentOwnerRefusalObservation>) {
    BOUNDARY_ENVIRONMENT_OWNER_REFUSALS.with(|slot| {
        assert!(slot.borrow().is_none(), "boundary environment refusal windows cannot nest");
        *slot.borrow_mut() = Some(Vec::new());
    });
    let result = operation();
    let rows = BOUNDARY_ENVIRONMENT_OWNER_REFUSALS
        .with(|slot| slot.borrow_mut().take().expect("boundary environment refusal window"));
    (result, rows)
}

#[cfg(feature = "px8-ds-test-support")]
pub(in crate::cranelift_backend) fn record_boundary_environment_owner_refusal(
    owner: ContinuationEmissionOwner,
    replaced_owner: PredeclaredFunctionId,
    seat: StaticOriginId,
) {
    BOUNDARY_ENVIRONMENT_OWNER_REFUSALS.with(|slot| {
        if let Some(rows) = slot.borrow_mut().as_mut() {
            rows.push(BoundaryEnvironmentOwnerRefusalObservation {
                readers: vec!["boundary_closure_crossing_environment"],
                predeclared_owner: match owner {
                    ContinuationEmissionOwner::Predeclared(id) => Some(id.0),
                    _ => None,
                },
                replaced_owner: replaced_owner.0,
                seat: seat.observation_ordinal(),
            });
        }
    });
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct StaticClosureKey {
    closure_origin: StaticOriginId,
    /// The per-specialization worker of a closure that captures a static
    /// formal of its enclosing declaration. The bare origin names a different
    /// emission, so the key carries the specialized worker instead.
    worker: Option<ClosureArgumentSpecializationId>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ClosureArgumentSpecializationKey {
    declaration_origin: StaticOriginId,
    arguments: Vec<(u32, StaticClosureKey)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct StaticClosureArgument {
    /// A parameter position for a declaration specialization; a lexical
    /// capture position for a capturing-closure worker.
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) closure_origin: StaticOriginId,
    pub(in crate::cranelift_backend) body_origin: StaticOriginId,
    pub(in crate::cranelift_backend) arity: u32,
    /// The capture run the callee receives: the closure's own lexical captures,
    /// or its specialized worker's ABI capture count when `worker` is present.
    pub(in crate::cranelift_backend) captures: u32,
    pub(in crate::cranelift_backend) worker: Option<ClosureArgumentSpecializationId>,
}

/// What a specialization emits. Both scopes share one ABI arm: a static
/// argument never becomes a word, and only its capture run crosses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) enum ClosureArgumentScope {
    /// The declaration body, with static formals removed from the parameters.
    Declaration,
    /// A lexical closure inside the declaration specialization `context` that
    /// captures one of its static formals. The worker's static capture slots
    /// are replaced by the static argument's capture run.
    CapturingClosure {
        context: ClosureArgumentSpecializationId,
        /// The source capture positions retained as ordinary words, in order.
        retained: usize,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct PlannedClosureArgumentSpecialization {
    pub(in crate::cranelift_backend) id: ClosureArgumentSpecializationId,
    pub(in crate::cranelift_backend) original_owner: PredeclaredFunctionId,
    /// The declaration's origin, or the defining origin of a capturing closure.
    pub(in crate::cranelift_backend) declaration_origin: StaticOriginId,
    pub(in crate::cranelift_backend) arguments: Vec<StaticClosureArgument>,
    pub(in crate::cranelift_backend) scope: ClosureArgumentScope,
}

impl PlannedClosureArgumentSpecialization {
    /// The declaration specialization whose static formals this unit sees.
    pub(in crate::cranelift_backend) fn scope_context(&self) -> ClosureArgumentSpecializationId {
        match self.scope {
            ClosureArgumentScope::Declaration => self.id,
            ClosureArgumentScope::CapturingClosure { context, .. } => context,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ClosureArgumentTarget {
    Interned(ClosureArgumentSpecializationId),
    SelfForward,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ClosureArgumentPlan {
    pub(super) specializations: Vec<PlannedClosureArgumentSpecialization>,
    pub(super) static_declarations: BTreeSet<PredeclaredFunctionId>,
    /// Keyed by the emitting declaration specialization (`None` outside any)
    /// and the call's declaration reference.
    pub(super) targets: BTreeMap<(Option<ClosureArgumentSpecializationId>, StaticOriginId), ClosureArgumentTarget>,
    /// Callee occurrences of admitted static formals: (declaration, formal).
    pub(super) static_callees: BTreeMap<StaticOriginId, (StaticOriginId, u32)>,
    /// Capturing-closure workers by (declaration specialization, defining origin).
    pub(super) workers: BTreeMap<(ClosureArgumentSpecializationId, StaticOriginId), ClosureArgumentSpecializationId>,
    /// Closed flow sets of changed callee formals (Architect
    /// `evt_4makn5994pwaa`): (declaration origin, first formal of the group) to the
    /// sorted member occurrences, each a `LexicalClosure` or a `DeclarationRef`. The
    /// formals of a group change places at self-calls, so they share one flow.
    pub(super) flows: BTreeMap<(StaticOriginId, u32), Vec<StaticOriginId>>,
    /// Every application of an admitted flow formal, direct or reached through
    /// capture slots, keyed by the callee occurrence of its outermost `Call`:
    /// the formal's `Var` for `k a`, the inner `Call` for `k a b`. The labelled
    /// select consumes the whole application.
    pub(super) flow_applications: BTreeMap<StaticOriginId, ClosureArgumentFlowApplication>,
    /// Member occurrences that are themselves the operand at a flow
    /// position, to the flow they are constructed for.
    pub(super) flow_operands: BTreeMap<StaticOriginId, (StaticOriginId, u32)>,
    unresolved: Option<(StaticOriginId, u32)>,
}

/// One application of a flow formal: its flow key, the number of lexical
/// closures between the application and the declaration body, and the number
/// of nested `Call`s that apply it. Only the answer of the last layer leaves
/// the select's arm.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::cranelift_backend) struct ClosureArgumentFlowApplication {
    pub(in crate::cranelift_backend) declaration: StaticOriginId,
    pub(in crate::cranelift_backend) position: u32,
    pub(in crate::cranelift_backend) depth: u32,
    pub(in crate::cranelift_backend) layers: u32,
}

/// Upper bound on the members of one closure-argument flow set.
const MAX_CLOSURE_ARGUMENT_FLOW_MEMBERS: usize = 64;

/// What one self-call passes at one formal position.
#[derive(Clone, Copy, Debug)]
enum SelfCallArgument {
    Unchanged,
    /// Another formal of the declaration, by itself.
    Moved(usize),
    Operand(StaticOriginId),
    Missing,
}
use crate::{RuntimeExpr, RuntimeSymbol};
use crate::cranelift_backend::CraneliftBackendError;
use crate::cranelift_backend::surface::{LoweringCause, unsupported};

#[derive(Clone, Default)]
struct FormalUses {
    callee: bool,
    /// Not in its own place at some self-call, or at the place of another one there.
    changed_self_argument: bool,
    captured: bool,
    other: bool,
    /// Every occurrence that is exactly the argument of a call of another
    /// declaration.
    forwards: Vec<ForwardedFormal>,
}

/// A formal passed on, by itself, at `position` of a call of `callee`.
#[derive(Clone)]
struct ForwardedFormal {
    operand: StaticOriginId,
    callee: RuntimeSymbol,
    position: usize,
}

#[derive(Clone, Copy)]
enum Use<'s> {
    Callee,
    SelfArgument(usize),
    ForwardedArgument(&'s RuntimeSymbol, usize),
    Other,
}

/// The lexical scope a walked occurrence sits in. A closure body sees the
/// declaration's formals only through the capture slots that hold them.
#[derive(Clone)]
enum FormalScope {
    Declaration { arity: usize },
    Closure { params: usize, captures: std::rc::Rc<Vec<Option<usize>>>, level: u32 },
}

impl FormalScope {
    fn formal(&self, depth: usize, index: u32) -> Option<usize> {
        let from_scope = (index as usize).checked_sub(depth)?;
        match self {
            Self::Declaration { arity } => formal_position(*arity, 0, from_scope as u32),
            Self::Closure { params, captures, .. } => {
                captures.get(from_scope.checked_sub(*params)?).copied().flatten()
            }
        }
    }

    fn level(&self) -> u32 {
        match self {
            Self::Declaration { .. } => 0,
            Self::Closure { level, .. } => *level,
        }
    }
}

/// A lexical closure inside a declaration whose capture slots hold formals of
/// that declaration, possibly through an enclosing closure's slot.
#[derive(Clone, Debug)]
struct CapturingClosure {
    origin: StaticOriginId,
    /// (capture position, declaration formal position)
    slots: Vec<(u32, usize)>,
}

#[derive(Clone)]
struct ClassifiedDeclaration {
    parameters: Vec<u32>,
    /// Changed formals with no other use, of a group in which one is a callee: flow
    /// candidates whose admission is decided by the flow set.
    flow_candidates: Vec<u32>,
    /// For each formal, the first one of its group; see [`moved_groups`].
    groups: Vec<usize>,
    /// For each self-call, what it passes at every formal position.
    self_call_arguments: Vec<Vec<SelfCallArgument>>,
    self_calls: BTreeSet<StaticOriginId>,
    capturing: Vec<CapturingClosure>,
    /// Callee `Var` occurrences of each formal, inside capturing closures too.
    callees: Vec<(StaticOriginId, usize)>,
    /// Callee `Var` occurrences of flow candidates, with closure depth.
    flow_callees: Vec<(StaticOriginId, usize, u32)>,
    /// Arguments of other declarations' calls that are exactly a static formal.
    forwarded: Vec<(StaticOriginId, usize)>,
}

/// One declaration's walk, before its formals are classified.
struct WalkedDeclaration {
    uses: Vec<FormalUses>,
    /// For each formal, the first one of its group; see [`moved_groups`].
    groups: Vec<usize>,
    self_calls: BTreeSet<StaticOriginId>,
    self_call_arguments: Vec<Vec<SelfCallArgument>>,
    capturing: Vec<CapturingClosure>,
    callees: Vec<(StaticOriginId, usize)>,
    callee_levels: Vec<u32>,
    /// The parameters to which a call here gives a closure that is written in it.
    given_closures: Vec<(RuntimeSymbol, usize)>,
}

fn walk_declaration(
    plan: &StaticTransitionPlan<'_>,
    declaration_origin: StaticOriginId,
    symbol: &str,
) -> Result<WalkedDeclaration, CraneliftBackendError> {
    let arity = match plan.planned_occurrence_expr(declaration_origin)? {
        RuntimeExpr::Closure { params, .. } | RuntimeExpr::LexicalClosure { params, .. } => {
            params.len()
        }
        _ => return Err(planner_error("a callable declaration has no closure seed")),
    };
    let mut self_calls = BTreeSet::new();
    let mut self_call_arguments = Vec::new();
    let mut capturing = Vec::new();
    let mut callees = Vec::new();
    let mut callee_levels = Vec::new();
    let mut given_closures = Vec::new();
    let mut uses = vec![FormalUses::default(); arity];
    let body = plan.semantic.child_origin(declaration_origin, 0)?;
    let mut work = vec![(body, 0, Use::Other, FormalScope::Declaration { arity })];
    while let Some((origin, depth, role, scope)) = work.pop() {
        let expr = plan.planned_occurrence_expr(origin)?;
        let children = plan.semantic.child_origins(origin)?;
        match expr {
            RuntimeExpr::Var(index) => {
                if let Some(position) = scope.formal(depth, *index) {
                    let uses = &mut uses[position];
                    match role {
                        Use::Callee => {
                            uses.callee = true;
                            callees.push((origin, position));
                            callee_levels.push(scope.level());
                        }
                        Use::SelfArgument(expected) if position == expected => {}
                        Use::ForwardedArgument(callee, position) => uses.forwards.push(ForwardedFormal {
                            operand: origin,
                            callee: callee.clone(),
                            position,
                        }),
                        // Moved to another position: its group is decided after the walk.
                        Use::SelfArgument(_) => {}
                        Use::Other => uses.other = true,
                    }
                }
            }
            RuntimeExpr::Call { callee, args } => {
                let self_call = matches!(callee.as_ref(), RuntimeExpr::DeclarationRef { symbol: target } if target == symbol);
                if self_call {
                    self_calls.insert(plan.semantic.child_origin(origin, 0)?);
                    self_call_arguments.push(
                        (0..arity)
                            .map(|position| {
                                let formal = match args.get(position) {
                                    Some(RuntimeExpr::Var(index)) => scope.formal(depth, *index),
                                    _ => None,
                                };
                                match (formal, children.get(1 + position)) {
                                    (Some(formal), _) if formal == position => {
                                        SelfCallArgument::Unchanged
                                    }
                                    (Some(formal), _) => SelfCallArgument::Moved(formal),
                                    (None, Some(&operand)) => SelfCallArgument::Operand(operand),
                                    (None, None) => SelfCallArgument::Missing,
                                }
                            })
                            .collect::<Vec<_>>(),
                    );
                    // Check the whole formal run, including missing arguments.
                    // Whether a position is a candidate is decided after the walk.
                    for (position, uses) in uses.iter_mut().enumerate() {
                        uses.changed_self_argument |= !matches!(
                            args.get(position),
                            Some(RuntimeExpr::Var(index))
                                if scope.formal(depth, *index) == Some(position)
                        );
                    }
                }
                if let RuntimeExpr::DeclarationRef { symbol: target } = callee.as_ref() {
                    given_closures.extend(args.iter().enumerate().filter_map(|(position, arg)| {
                        matches!(arg, RuntimeExpr::LexicalClosure { .. })
                            .then(|| (target.clone(), position))
                    }));
                }
                for (edge, &child) in children.iter().enumerate() {
                    let role = if edge == 0 {
                        Use::Callee
                    } else if self_call {
                        Use::SelfArgument(edge - 1)
                    } else if let RuntimeExpr::DeclarationRef { symbol: target } = callee.as_ref() {
                        Use::ForwardedArgument(target, edge - 1)
                    } else {
                        Use::Other
                    };
                    work.push((child, depth, role, scope.clone()));
                }
            }
            RuntimeExpr::Let { .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other, scope.clone()));
                work.push((
                    plan.semantic.child_origin(origin, 1)?,
                    deeper(depth, 1)?,
                    Use::Other,
                    scope,
                ));
            }
            RuntimeExpr::Match { cases, .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other, scope.clone()));
                for (position, case) in cases.iter().enumerate() {
                    work.push((
                        plan.semantic.child_origin(origin, position + 1)?,
                        deeper(depth, case.binders)?,
                        Use::Other,
                        scope.clone(),
                    ));
                }
            }
            RuntimeExpr::ComputationalMatch { cases, .. } => {
                work.push((plan.semantic.child_origin(origin, 0)?, depth, Use::Other, scope.clone()));
                for (position, case) in cases.iter().enumerate() {
                    work.push((
                        plan.semantic.child_origin(origin, position + 1)?,
                        deeper(
                            deeper(depth, case.argument_binders)?,
                            case.ih_binder_count(),
                        )?,
                        Use::Other,
                        scope.clone(),
                    ));
                }
            }
            RuntimeExpr::Closure { .. } => {} // Symbolic captures are not lexical operands.
            RuntimeExpr::LexicalClosure { params, .. } => {
                // Child 0 is the body. Each capture is evaluated here, before
                // the new scope begins. A capture that is exactly a formal
                // carries that formal into the body's capture slot, so the body
                // is walked with the slot mapped back to the formal.
                let mut slots = Vec::with_capacity(children.len().saturating_sub(1));
                for &child in children.iter().skip(1) {
                    let formal = match plan.planned_occurrence_expr(child)? {
                        RuntimeExpr::Var(index) => scope.formal(depth, *index),
                        _ => None,
                    };
                    match formal {
                        Some(position) => uses[position].captured = true,
                        None => work.push((child, depth, Use::Other, scope.clone())),
                    }
                    slots.push(formal);
                }
                if slots.iter().any(Option::is_some) {
                    capturing.push(CapturingClosure {
                        origin,
                        slots: slots.iter().enumerate().filter_map(|(slot, formal)| {
                            formal.map(|formal| (slot as u32, formal))
                        }).collect(),
                    });
                    let level = scope.level().checked_add(1).ok_or_else(|| {
                        planner_capacity_error("closure argument closure depth exhausted")
                    })?;
                    work.push((
                        children[0],
                        0,
                        Use::Other,
                        FormalScope::Closure {
                            params: params.len(),
                            captures: std::rc::Rc::new(slots),
                            level,
                        },
                    ));
                }
            }
            RuntimeExpr::CheckedBracketFinalizer { .. }
            | RuntimeExpr::CheckedJoinSite { .. }
            | RuntimeExpr::CheckedSubcontinuationFrame { .. }
            | RuntimeExpr::CheckedRecursiveInvocation { .. }
            | RuntimeExpr::CheckedComputationalIHSlots { .. }
            | RuntimeExpr::CheckedComputationalIHInvocation { .. }
            | RuntimeExpr::Value(_)
            | RuntimeExpr::If { .. }
            | RuntimeExpr::PrimitiveCall { .. }
            | RuntimeExpr::Construct { .. }
            | RuntimeExpr::Record { .. }
            | RuntimeExpr::Project { .. }
            | RuntimeExpr::DeclarationRef { .. }
            | RuntimeExpr::ImportedDeclarationRef { .. }
            | RuntimeExpr::Effect { .. }
            | RuntimeExpr::Trap(_) => {
                work.extend(children.iter().map(|&child| (child, depth, Use::Other, scope.clone())));
            }
        }
    }
    // What another formal takes over is a word too, also where it stays in its own place.
    for argument in self_call_arguments.iter().flatten() {
        if let SelfCallArgument::Moved(from) = argument {
            uses[*from].changed_self_argument = true;
        }
    }
    let groups = moved_groups(arity, &self_call_arguments);
    Ok(WalkedDeclaration {
        uses,
        groups,
        self_calls,
        self_call_arguments,
        capturing,
        callees,
        callee_levels,
        given_closures,
    })
}

/// The formals that become static. They are called, or some call gives them a
/// closure, or pass-on edges connect them to such a formal, in either direction.
/// And they have no other use: a formal that is stored, returned or changed at a
/// self-call is dynamic, and so is one passed to a dynamic position.
///
/// A callee that never uses what it receives has a static formal too, because
/// its caller's formal has no word to pass. A formal is static for every call
/// of its function or for none, so each call must then have a static source.
fn static_formals(
    walked: &BTreeMap<&str, (StaticOriginId, WalkedDeclaration)>,
) -> BTreeSet<(StaticOriginId, usize)> {
    let formals = || walked.values().flat_map(|(origin, declaration)| {
        declaration.uses.iter().enumerate().map(move |(position, uses)| ((*origin, position), uses))
    });
    let target = |forward: &ForwardedFormal| {
        walked.get(forward.callee.as_str()).map(|(origin, _)| (*origin, forward.position))
    };
    let mut needed: BTreeSet<_> =
        formals().filter(|(_, uses)| uses.callee).map(|(formal, _)| formal).collect();
    // A function has no word to pass, also where nobody calls it.
    needed.extend(
        walked
            .values()
            .flat_map(|(_, declaration)| &declaration.given_closures)
            .filter_map(|(callee, position)| {
                walked
                    .get(callee.as_str())
                    .map(|(origin, _)| (*origin, *position))
            }),
    );
    loop {
        let mut more = BTreeSet::new();
        for (formal, uses) in formals() {
            for callee in uses.forwards.iter().filter_map(target) {
                if needed.contains(&callee) && !needed.contains(&formal) { more.insert(formal); }
                if needed.contains(&formal) && !needed.contains(&callee) { more.insert(callee); }
            }
        }
        if more.is_empty() { break; }
        needed.extend(more);
    }
    let mut admitted: BTreeSet<_> = formals()
        .filter(|(formal, uses)| needed.contains(formal) && !uses.other && !uses.changed_self_argument)
        .map(|(formal, _)| formal)
        .collect();
    loop {
        let dynamic: Vec<_> = formals()
            .filter(|(formal, uses)| admitted.contains(formal)
                && uses.forwards.iter().any(|f| !target(f).is_some_and(|t| admitted.contains(&t))))
            .map(|(formal, _)| formal)
            .collect();
        if dynamic.is_empty() { return admitted; }
        for formal in dynamic { admitted.remove(&formal); }
    }
}

fn classify_declaration(
    declaration_origin: StaticOriginId,
    symbol: &str,
    walked: WalkedDeclaration,
    statics: &BTreeSet<(StaticOriginId, usize)>,
) -> Result<ClassifiedDeclaration, CraneliftBackendError> {
    let WalkedDeclaration {
        uses,
        groups,
        self_calls,
        self_call_arguments,
        mut capturing,
        mut callees,
        callee_levels,
        given_closures: _,
    } = walked;
    let called: BTreeSet<_> = uses
        .iter()
        .zip(&groups)
        .filter_map(|(uses, &group)| uses.callee.then_some(group))
        .collect();
    let mut forwarded = Vec::new();
    for (position, uses) in uses.iter().enumerate() {
        if statics.contains(&(declaration_origin, position)) {
            forwarded.extend(uses.forwards.iter().map(|forward| (forward.operand, position)));
        }
    }
    let (parameters, flow_candidates) = classify_formals(
        symbol,
        uses,
        |position| called.contains(&groups[position]),
        |position| statics.contains(&(declaration_origin, position)),
    )?;
    // A closure capturing only dynamic formals is an ordinary closure.
    let admitted = |formal: usize| parameters.iter().any(|&p| p as usize == formal);
    capturing.retain_mut(|closure| {
        closure.slots.retain(|&(_, formal)| admitted(formal));
        !closure.slots.is_empty()
    });
    capturing.sort_by_key(|closure| closure.origin);
    let mut flow_callees = callees
        .iter()
        .zip(&callee_levels)
        .filter(|((_, formal), _)| flow_candidates.iter().any(|&p| p as usize == *formal))
        .map(|(&(origin, formal), &level)| (origin, formal, level))
        .collect::<Vec<_>>();
    flow_callees.sort_unstable();
    callees.retain(|&(_, formal)| admitted(formal));
    Ok(ClassifiedDeclaration {
        parameters,
        flow_candidates,
        groups,
        self_call_arguments,
        self_calls,
        capturing,
        callees,
        flow_callees,
        forwarded,
    })
}

fn deeper(depth: usize, binders: usize) -> Result<usize, CraneliftBackendError> {
    depth
        .checked_add(binders)
        .ok_or_else(|| planner_capacity_error("closure argument binder depth exhausted"))
}

fn formal_position(arity: usize, depth: usize, index: u32) -> Option<usize> {
    let from_inner = (index as usize).checked_sub(depth)?;
    arity.checked_sub(1)?.checked_sub(from_inner)
}

fn changed_self_argument_refusal(p: u32, symbol: &str) -> CraneliftBackendError {
    unsupported(
        LoweringCause::Fragment,
        "ClosureArgument",
        format!("parameter {p} of {symbol} is not passed unchanged at a recursive call"),
    )
}

/// For each of `arity` formals, the first one of its group. A self-call that passes
/// one formal at the position of another puts both in one group: what one holds, the
/// other may hold a turn later.
fn moved_groups(arity: usize, self_calls: &[Vec<SelfCallArgument>]) -> Vec<usize> {
    let mut groups: Vec<_> = (0..arity).collect();
    for (to, argument) in self_calls.iter().flat_map(|call| call.iter().enumerate()) {
        if let SelfCallArgument::Moved(from) = argument {
            let (one, other) = (groups[to], groups[*from]);
            for group in &mut groups {
                if *group == one.max(other) {
                    *group = one.min(other);
                }
            }
        }
    }
    groups
}

fn classify_formals(
    symbol: &str,
    uses: Vec<FormalUses>,
    is_called: impl Fn(usize) -> bool,
    is_static: impl Fn(usize) -> bool,
) -> Result<(Vec<u32>, Vec<u32>), CraneliftBackendError> {
    let mut admitted = Vec::new();
    let mut flow_candidates = Vec::new();
    for (p, uses) in uses.into_iter().enumerate() {
        if !is_called(p) && !is_static(p) {
            continue;
        }
        // Passing a dynamic formal on needs its value.
        let other = uses.other || !is_static(p) && !uses.forwards.is_empty();
        let position = u32::try_from(p).map_err(|_| {
            planner_capacity_error("closure argument parameter position exhausted")
        })?;
        // Classification depends on the entire use population, not the
        // traversal order. In particular a replacement can also capture p.
        // A changed callee formal with any other use keeps the refusal; one
        // without is a flow candidate, admitted only by a closed flow set
        // (Architect `evt_4makn5994pwaa`, class conditions (a)-(d)).
        if uses.changed_self_argument {
            // Test-support mutation: restore the pre-flow refusal.
            #[cfg(feature = "px8-ds-test-support")]
            let restored = std::env::var_os("KEN_SPENT_FLOW_RESTORE_REFUSAL").is_some();
            #[cfg(not(feature = "px8-ds-test-support"))]
            let restored = false;
            if other || restored {
                return Err(changed_self_argument_refusal(position, symbol));
            }
            flow_candidates.push(position);
            continue;
        }
        // Captured is admitted only when every occurrence reached through the
        // capture slots is a callee, the unchanged self argument, or passed on
        // to a static position. A captured formal is never demoted to a
        // dynamic value.
        if uses.captured && other {
            return Err(unsupported(
                LoweringCause::Fragment,
                "ClosureArgument",
                format!("parameter {position} of {symbol} is captured by a closure and also used as a value"),
            ));
        }
        if !other {
            admitted.push(position);
        }
    }
    Ok((admitted, flow_candidates))
}

/// Members that one formal adds to the flow of its group: every closure passed at it
/// by a changed self-call, and every argument arriving from a non-self call. Another
/// formal in its place adds none, because the flow has that one's members. A member is a
/// `LexicalClosure` or a `DeclarationRef` written at the argument; anything
/// else, including a closure bound by a `let`, a
/// reference to the declaration outside callee position, or a missing
/// argument is out of class and keeps the original refusal.
fn closure_argument_flow_members(
    plan: &StaticTransitionPlan<'_>,
    parents: &[Option<(StaticOriginId, usize)>],
    symbol: &str,
    classified: &ClassifiedDeclaration,
    position: u32,
    direct: &mut Vec<StaticOriginId>,
) -> Result<Vec<StaticOriginId>, CraneliftBackendError> {
    let out_of_class = || changed_self_argument_refusal(position, symbol);
    let mut member = |operand: StaticOriginId| -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        // The labelled word is written where the closure is, so a member must
        // be the operand itself. A closure bound by an enclosing `let` would
        // arrive as an ordinary closure value: it is out of class.
        if !matches!(
            plan.planned_occurrence_expr(operand)?,
            RuntimeExpr::DeclarationRef { .. } | RuntimeExpr::LexicalClosure { .. }
        ) {
            return Ok(None);
        }
        direct.push(operand);
        Ok(Some(operand))
    };
    let mut members = BTreeSet::new();
    for arguments in &classified.self_call_arguments {
        match arguments.get(position as usize) {
            Some(SelfCallArgument::Unchanged) => {}
            // The word goes on as it is. Its members are those of the group.
            Some(SelfCallArgument::Moved(_)) => {}
            Some(SelfCallArgument::Operand(operand)) => {
                members.insert(member(*operand)?.ok_or_else(out_of_class)?);
            }
            Some(SelfCallArgument::Missing) | None => return Err(out_of_class()),
        }
    }
    for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::DeclarationRef { symbol: target } = occurrence.expr else {
            continue;
        };
        if target.as_str() != symbol || classified.self_calls.contains(&occurrence.static_origin) {
            continue;
        }
        let call = match parents[occurrence.static_origin.0 as usize] {
            Some((parent, 0))
                if matches!(plan.planned_occurrence_expr(parent)?, RuntimeExpr::Call { .. }) =>
            {
                parent
            }
            _ => return Err(out_of_class()),
        };
        let operand = *plan
            .semantic
            .child_origins(call)?
            .get(1 + position as usize)
            .ok_or_else(out_of_class)?;
        members.insert(member(operand)?.ok_or_else(out_of_class)?);
    }
    Ok(members.into_iter().collect())
}

/// Upper bound on interned specializations. Nested capturing keys could
/// otherwise grow without end through mutually passed closures.
const MAX_CLOSURE_ARGUMENT_SPECIALIZATIONS: usize = 4096;

struct StaticDeclaration {
    declaration_origin: StaticOriginId,
    owner: PredeclaredFunctionId,
    classified: ClassifiedDeclaration,
}

/// A call whose static arguments are, or capture, static formals of the
/// enclosing declaration. Its key is resolved once per specialization of that
/// declaration.
struct ContextCall<'s> {
    reference: StaticOriginId,
    callee: &'s StaticDeclaration,
    arguments: Vec<(u32, StaticArgumentSource)>,
}

/// Where a call's static argument comes from.
#[derive(Clone, Copy)]
enum StaticArgumentSource {
    /// A lexical closure at the call.
    Closure(StaticOriginId),
    /// A static formal of the enclosing declaration, passed on unchanged.
    Formal(u32),
}

/// Resolve an unchanged formal or a concrete lexical site from the source
/// occurrence tree, not from a symbol lookup or a lowered value.
pub(super) fn plan_closure_arguments(
    plan: &StaticTransitionPlan<'_>,
) -> Result<ClosureArgumentPlan, CraneliftBackendError> {
    let mut result = ClosureArgumentPlan::default();
    let mut callable = BTreeMap::new();
    let mut closure_workers = BTreeMap::new();
    for descriptor in &plan.abi.descriptors {
        match descriptor.definition {
            AbiUnitDefinition::CallableDeclaration { declaration_origin, .. } => {
                callable.insert(declaration_origin, descriptor.function);
            }
            AbiUnitDefinition::ClosureBody {
                defining_origin, provenance: AbiCaptureProvenance::Lexical,
            } => {
                if closure_workers.insert(defining_origin, descriptor.function).is_some() {
                    closure_workers.insert(defining_origin, PredeclaredFunctionId(u32::MAX));
                }
            }
            _ => {}
        }
    }
    let mut static_targets: BTreeMap<&str, StaticDeclaration> = BTreeMap::new();
    let mut flow_declarations = Vec::new();
    // Complete classification before resolving any concrete call: R1/R3
    // cannot be shadowed by an earlier R2 from a different caller.
    let mut walked = BTreeMap::new();
    for (symbol, &declaration_origin) in &plan.declaration_occurrences {
        if callable.contains_key(&declaration_origin) {
            let declaration = walk_declaration(plan, declaration_origin, symbol)?;
            walked.insert(symbol.as_str(), (declaration_origin, declaration));
        }
    }
    let statics = static_formals(&walked);
    for (symbol, (declaration_origin, declaration)) in walked {
        let owner = callable[&declaration_origin];
        let classified = classify_declaration(declaration_origin, symbol, declaration, &statics)?;
        if !classified.flow_candidates.is_empty() {
            flow_declarations.push((symbol, declaration_origin, classified.clone()));
        }
        if !classified.parameters.is_empty() {
            static_targets.insert(
                symbol,
                StaticDeclaration { declaration_origin, owner, classified },
            );
        }
    }
    if !flow_declarations.is_empty() {
        let parents = source_parents(plan)?;
        for (symbol, declaration_origin, classified) in &flow_declarations {
            // Formals that change places hold one flow, under the first of them.
            let mut flows: BTreeMap<u32, BTreeSet<StaticOriginId>> = BTreeMap::new();
            for &formal in &classified.flow_candidates {
                let position = classified.groups[formal as usize] as u32;
                let mut direct = Vec::new();
                let members = closure_argument_flow_members(
                    plan,
                    &parents,
                    symbol,
                    classified,
                    formal,
                    &mut direct,
                )?;
                flows.entry(position).or_default().extend(members);
                for operand in direct {
                    let key = (*declaration_origin, position);
                    if result.flow_operands.insert(operand, key).is_some_and(|old| old != key) {
                        return Err(planner_error(
                            "a closure-argument flow member is the operand of two flows",
                        ));
                    }
                }
            }
            for (position, members) in flows {
                // Condition (d) is a class condition: an oversized flow is out of class
                // and keeps the original refusal (Architect `evt_33f3z0fvm7xtb`).
                if members.len() > MAX_CLOSURE_ARGUMENT_FLOW_MEMBERS {
                    return Err(changed_self_argument_refusal(position, symbol));
                }
                // A changed self argument contributes a member occurrence inside the
                // declaration's body, or the place that it changes with contributes its
                // own, and a planned (reachable) declaration has a callee-position call
                // outside it whose operand is a distinct occurrence. Fewer than two
                // members is a planner fault, not a class.
                if members.len() < 2 {
                    return Err(planner_error("a closure-argument flow lacks two members"));
                }
                result.flows.insert(
                    (*declaration_origin, position),
                    members.into_iter().collect(),
                );
                for &(origin, formal, depth) in &classified.flow_callees {
                    if classified.groups[formal] as u32 != position {
                        continue;
                    }
                    let (callee, layers) = curried_application(plan, &parents, origin)?;
                    let application = ClosureArgumentFlowApplication {
                        declaration: *declaration_origin,
                        position,
                        depth,
                        layers,
                    };
                    // The arm applies every layer, so each member must write
                    // that many lambdas directly. A named function writes none.
                    // One layer keeps that member's later refusal.
                    for &member in &result.flows[&(*declaration_origin, position)] {
                        if layers > 1 && closure_layers(plan, member, layers)?.is_none() {
                            return Err(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
                                "parameter {position} of {symbol} is applied to {layers} arguments, \
                                 but a closure passed for it does not take them all directly"
                            )));
                        }
                    }
                    if result.flow_applications.insert(callee, application).is_some() {
                        return Err(planner_error(
                            "a closure-argument flow application has two flows",
                        ));
                    }
                }
            }
        }
    }
    if static_targets.is_empty() {
        return Ok(result);
    }
    for declaration in static_targets.values() {
        for &(origin, formal) in &declaration.classified.callees {
            result.static_callees.insert(origin, (declaration.declaration_origin, formal as u32));
        }
    }
    // Each capturing closure belongs to the one declaration whose walk found it.
    let mut capturing_owner = BTreeMap::new();
    for declaration in static_targets.values() {
        for closure in &declaration.classified.capturing {
            if capturing_owner.insert(closure.origin, declaration.declaration_origin).is_some() {
                return Err(planner_error("a capturing closure has two static declarations"));
            }
        }
    }

    // Each passed-on formal, to the declaration and position it belongs to.
    let mut forwarded = BTreeMap::new();
    for declaration in static_targets.values() {
        for &(operand, formal) in &declaration.classified.forwarded {
            let formal = u32::try_from(formal)
                .map_err(|_| planner_capacity_error("closure argument parameter position exhausted"))?;
            forwarded.insert(operand, (declaration.declaration_origin, formal));
        }
    }

    let parents = source_parents(plan)?;
    let mut interner = BTreeMap::new();
    let mut context_calls: BTreeMap<StaticOriginId, Vec<ContextCall<'_>>> = BTreeMap::new();
    'references: for occurrence in plan.source_occurrences.iter().flatten() {
        let RuntimeExpr::DeclarationRef { symbol } = occurrence.expr else {
            continue;
        };
        let Some(callee) = static_targets.get(symbol.as_str()) else {
            continue;
        };
        let parameters = &callee.classified.parameters;
        let reference = occurrence.static_origin;
        if callee.classified.self_calls.contains(&reference) {
            result.targets.insert((None, reference), ClosureArgumentTarget::SelfForward);
            continue;
        }
        // Remember R2 rather than returning it: R4 must observe the
        // per-owner plans before it can take precedence over it.
        let mut unresolved = |position| {
            result.unresolved.get_or_insert((callee.declaration_origin, position));
        };
        let call = match parents[reference.0 as usize] {
            Some((parent, 0))
                if matches!(
                    plan.planned_occurrence_expr(parent)?,
                    RuntimeExpr::Call { .. }
                ) =>
            {
                parent
            }
            _ => {
                unresolved(parameters[0]);
                continue;
            }
        };
        let operands = plan.semantic.child_origins(call)?;
        let mut arguments = Vec::with_capacity(parameters.len());
        let mut context = None;
        for &position in parameters {
            let Some(&operand) = operands.get(1 + position as usize) else {
                unresolved(position);
                continue 'references;
            };
            let (source, owner) = if let Some(&(owner, formal)) = forwarded.get(&operand) {
                (StaticArgumentSource::Formal(formal), Some(owner))
            } else if let Some(origin) = resolve_lexical_argument(plan, &parents, operand)? {
                (StaticArgumentSource::Closure(origin), capturing_owner.get(&origin).copied())
            } else {
                unresolved(position);
                continue 'references;
            };
            if let Some(owner) = owner {
                if context.replace(owner).is_some_and(|previous| previous != owner) {
                    return Err(planner_error(
                        "a closure argument call captures formals of two declarations",
                    ));
                }
            }
            arguments.push((position, source));
        }
        if let Some(owner) = context {
            context_calls.entry(owner).or_default().push(ContextCall { reference, callee, arguments });
            continue;
        }
        let key = ClosureArgumentSpecializationKey {
            declaration_origin: callee.declaration_origin,
            arguments: arguments.into_iter().map(|(position, source)| match source {
                StaticArgumentSource::Closure(closure_origin) => {
                    Ok((position, StaticClosureKey { closure_origin, worker: None }))
                }
                StaticArgumentSource::Formal(_) => {
                    Err(planner_error("a passed-on closure argument has no enclosing declaration"))
                }
            }).collect::<Result<_, _>>()?,
        };
        let id = intern_declaration(plan, &mut result, &mut interner, callee, key)?;
        result.targets.insert((None, reference), ClosureArgumentTarget::Interned(id));
    }

    // Each declaration specialization owns one worker per capturing closure,
    // and resolves the calls whose static arguments those workers are. The
    // population grows as nested keys intern further declarations.
    let mut next = 0;
    while next < result.specializations.len() {
        let record = result.specializations[next].clone();
        next += 1;
        if record.scope != ClosureArgumentScope::Declaration {
            continue;
        }
        let Some(declaration) = static_targets.values()
            .find(|declaration| declaration.declaration_origin == record.declaration_origin)
        else {
            return Err(planner_error("closure argument specialization has no static declaration"));
        };
        for closure in &declaration.classified.capturing {
            let owner = match closure_workers.get(&closure.origin) {
                Some(&owner) if owner.0 != u32::MAX => owner,
                _ => return Err(planner_error(
                    "a closure capturing a static formal has no unique lexical worker",
                )),
            };
            intern_capturing_worker(plan, &mut result, record.id, closure, owner)?;
        }
        for call in context_calls.get(&record.declaration_origin).into_iter().flatten() {
            let arguments = call.arguments.iter().map(|&(position, source)| {
                let key = match source {
                    StaticArgumentSource::Closure(closure_origin) => StaticClosureKey {
                        closure_origin,
                        worker: result.workers.get(&(record.id, closure_origin)).copied(),
                    },
                    // The callee takes the closure this specialization was
                    // made for, so passing it on adds no new key.
                    StaticArgumentSource::Formal(formal) => {
                        let argument = record.arguments.iter()
                            .find(|argument| argument.position == formal)
                            .ok_or_else(|| planner_error("a passed-on formal has no specialized argument"))?;
                        StaticClosureKey {
                            closure_origin: argument.closure_origin,
                            worker: argument.worker,
                        }
                    }
                };
                Ok((position, key))
            }).collect::<Result<_, CraneliftBackendError>>()?;
            let key = ClosureArgumentSpecializationKey {
                declaration_origin: call.callee.declaration_origin,
                arguments,
            };
            let id = intern_declaration(plan, &mut result, &mut interner, call.callee, key)?;
            result.targets.insert((Some(record.id), call.reference), ClosureArgumentTarget::Interned(id));
        }
    }
    // No concrete key means there is no emitting self-edge. Keep the raw
    // source graph intact for planning until the deferred refusal is issued.
    let specialized = result.static_declarations.clone();
    result.targets.retain(|(_, reference), target| {
        !matches!(target, ClosureArgumentTarget::SelfForward)
            || static_targets.values().any(|declaration| {
                specialized.contains(&declaration.owner)
                    && declaration.classified.self_calls.contains(reference)
            })
    });
    Ok(result)
}

/// The callee occurrence of the outermost `Call` applying `formal`, and how many
/// nested `Call`s apply it.
fn curried_application(
    plan: &StaticTransitionPlan<'_>,
    parents: &[Option<(StaticOriginId, usize)>],
    formal: StaticOriginId,
) -> Result<(StaticOriginId, u32), CraneliftBackendError> {
    let applied_by = |callee: StaticOriginId| -> Result<Option<StaticOriginId>, CraneliftBackendError> {
        Ok(match parents[callee.0 as usize] {
            Some((parent, 0)) if matches!(plan.planned_occurrence_expr(parent)?, RuntimeExpr::Call { .. }) => {
                Some(parent)
            }
            _ => None,
        })
    };
    let (mut callee, mut layers) = (formal, 1u32);
    let mut call = applied_by(formal)?
        .ok_or_else(|| planner_error("a closure-argument flow callee has no call"))?;
    while let Some(outer) = applied_by(call)? {
        callee = call;
        call = outer;
        layers = layers.checked_add(1)
            .ok_or_else(|| planner_capacity_error("closure argument application layers exhausted"))?;
    }
    Ok((callee, layers))
}

/// The first `layers` lambdas of a closure when each is written directly as the
/// body of the one before it, outermost first. `None` when one is not.
pub(super) fn closure_layers(
    plan: &StaticTransitionPlan<'_>,
    closure: StaticOriginId,
    layers: u32,
) -> Result<Option<Vec<StaticOriginId>>, CraneliftBackendError> {
    let (mut closures, mut layer) = (Vec::new(), closure);
    for _ in 0..layers {
        if !closures.is_empty() {
            layer = plan.semantic.child_origin(layer, 0)?;
        }
        if !matches!(plan.planned_occurrence_expr(layer)?, RuntimeExpr::LexicalClosure { .. }) {
            return Ok(None);
        }
        closures.push(layer);
    }
    Ok(Some(closures))
}

/// Whether the body of `closure` reads what its capture `position` holds. A closure
/// captures all that is in scope, so its list of captures does not say so. Capturing the
/// value again is no read of it, unless the inner closure reads it.
pub(super) fn reads_capture(closure: &RuntimeExpr, position: usize) -> bool {
    match closure {
        RuntimeExpr::LexicalClosure { params, body, .. } => reads_variable(body, params.len() + position),
        _ => true,
    }
}

/// Whether `expr` reads the variable that stands `index` binders out.
fn reads_variable(expr: &RuntimeExpr, index: usize) -> bool {
    let read = |expr: &RuntimeExpr| reads_variable(expr, index);
    match expr {
        RuntimeExpr::Var(variable) => *variable as usize == index,
        RuntimeExpr::CheckedBracketFinalizer { body, .. }
        | RuntimeExpr::CheckedJoinSite { body, .. }
        | RuntimeExpr::CheckedSubcontinuationFrame { body, .. }
        | RuntimeExpr::CheckedRecursiveInvocation { body, .. }
        | RuntimeExpr::CheckedComputationalIHSlots { body, .. }
        | RuntimeExpr::CheckedComputationalIHInvocation { body, .. } => read(body),
        RuntimeExpr::Let { value, body } => read(value) || reads_variable(body, index + 1),
        RuntimeExpr::If { scrutinee, then_expr, else_expr } => {
            read(scrutinee) || read(then_expr) || read(else_expr)
        }
        RuntimeExpr::Match { scrutinee, cases, .. } => {
            read(scrutinee) || cases.iter().any(|case| reads_variable(&case.body, index + case.binders))
        }
        RuntimeExpr::ComputationalMatch { scrutinee, cases, .. } => {
            read(scrutinee) || cases.iter().any(|case| {
                reads_variable(&case.body, index + case.argument_binders + case.ih_binder_count())
            })
        }
        RuntimeExpr::LexicalClosure { captures, .. } => captures.iter().enumerate()
            .any(|(position, capture)| read(capture) && reads_capture(expr, position)),
        RuntimeExpr::PrimitiveCall { args, .. } | RuntimeExpr::Construct { args, .. } => {
            args.iter().any(read)
        }
        RuntimeExpr::Call { callee, args } => read(callee) || args.iter().any(read),
        RuntimeExpr::Record { fields } => fields.iter().any(|(_, value)| read(value)),
        RuntimeExpr::Project { record, .. } => read(record),
        RuntimeExpr::Effect { capability, args, .. } => {
            capability.as_ref().is_some_and(|capability| read(&capability.value)) || args.iter().any(read)
        }
        // The captures of a `Closure` are symbols, and its body sees no lexical binder.
        RuntimeExpr::Value(_) | RuntimeExpr::Closure { .. } | RuntimeExpr::DeclarationRef { .. }
        | RuntimeExpr::ImportedDeclarationRef { .. } | RuntimeExpr::Trap(_) => false,
    }
}

/// Each source occurrence's unique (parent, child position).
fn source_parents(
    plan: &StaticTransitionPlan<'_>,
) -> Result<Vec<Option<(StaticOriginId, usize)>>, CraneliftBackendError> {
    let mut parents = vec![None; plan.source_occurrences.len()];
    for occurrence in plan.source_occurrences.iter().flatten() {
        let parent = occurrence.static_origin;
        for (position, &child) in plan.semantic.child_origins(parent)?.iter().enumerate() {
            let seat = parents
                .get_mut(child.0 as usize)
                .ok_or_else(|| planner_error("closure argument child has no source seat"))?;
            if seat.replace((parent, position)).is_some() {
                return Err(planner_error(
                    "closure argument child has two source parents",
                ));
            }
        }
    }
    Ok(parents)
}

fn next_specialization_id(
    result: &ClosureArgumentPlan,
) -> Result<ClosureArgumentSpecializationId, CraneliftBackendError> {
    if result.specializations.len() >= MAX_CLOSURE_ARGUMENT_SPECIALIZATIONS {
        return Err(unsupported(
            LoweringCause::Capacity,
            "ClosureArgument",
            "static closure argument specializations exceed the planner bound",
        ));
    }
    Ok(ClosureArgumentSpecializationId(
        u32::try_from(result.specializations.len()).map_err(|_| {
            planner_capacity_error("closure argument specialization identity exhausted")
        })?,
    ))
}

fn intern_declaration(
    plan: &StaticTransitionPlan<'_>,
    result: &mut ClosureArgumentPlan,
    interner: &mut BTreeMap<ClosureArgumentSpecializationKey, ClosureArgumentSpecializationId>,
    callee: &StaticDeclaration,
    key: ClosureArgumentSpecializationKey,
) -> Result<ClosureArgumentSpecializationId, CraneliftBackendError> {
    if let Some(&id) = interner.get(&key) {
        return Ok(id);
    }
    let id = next_specialization_id(result)?;
    let arguments = key
        .arguments
        .iter()
        .map(|&(position, StaticClosureKey { closure_origin, worker })| {
            let RuntimeExpr::LexicalClosure {
                params, captures, ..
            } = plan.planned_occurrence_expr(closure_origin)?
            else {
                return Err(planner_error(
                    "closure argument key does not name a lexical closure",
                ));
            };
            let captures = match worker {
                None => u32::try_from(captures.len()).map_err(|_| {
                    planner_capacity_error("closure argument captures exceeded")
                })?,
                Some(worker) => specialized_capture_count(result, worker)?,
            };
            Ok(StaticClosureArgument {
                position,
                closure_origin,
                body_origin: plan.semantic.child_origin(closure_origin, 0)?,
                arity: u32::try_from(params.len()).map_err(|_| {
                    planner_capacity_error("closure argument arity exceeded")
                })?,
                captures,
                worker,
            })
        })
        .collect::<Result<Vec<_>, CraneliftBackendError>>()?;
    result.static_declarations.insert(callee.owner);
    result.specializations.push(PlannedClosureArgumentSpecialization {
        id,
        original_owner: callee.owner,
        declaration_origin: callee.declaration_origin,
        arguments,
        scope: ClosureArgumentScope::Declaration,
    });
    interner.insert(key, id);
    Ok(id)
}

/// The capture count a capturing-closure worker's ABI receives.
pub(super) fn specialized_capture_count(
    result: &ClosureArgumentPlan,
    worker: ClosureArgumentSpecializationId,
) -> Result<u32, CraneliftBackendError> {
    let record = result.specializations.get(worker.0 as usize)
        .filter(|record| record.id == worker)
        .ok_or_else(|| planner_error("unknown capturing closure worker"))?;
    let ClosureArgumentScope::CapturingClosure { retained, .. } = record.scope else {
        return Err(planner_error("a closure argument worker is not a capturing closure"));
    };
    record.arguments.iter().try_fold(
        u32::try_from(retained).map_err(|_| planner_capacity_error("closure argument captures exceeded"))?,
        |total, argument| total.checked_add(argument.captures)
            .ok_or_else(|| planner_capacity_error("closure argument capture count exhausted")),
    )
}

fn intern_capturing_worker(
    plan: &StaticTransitionPlan<'_>,
    result: &mut ClosureArgumentPlan,
    context: ClosureArgumentSpecializationId,
    closure: &CapturingClosure,
    owner: PredeclaredFunctionId,
) -> Result<ClosureArgumentSpecializationId, CraneliftBackendError> {
    if let Some(&id) = result.workers.get(&(context, closure.origin)) {
        return Ok(id);
    }
    let RuntimeExpr::LexicalClosure { captures, .. } = plan.planned_occurrence_expr(closure.origin)? else {
        return Err(planner_error("a capturing closure is not a lexical closure"));
    };
    let retained = captures.len().checked_sub(closure.slots.len())
        .ok_or_else(|| planner_error("a capturing closure has more static slots than captures"))?;
    let declaration = result.specializations.get(context.0 as usize)
        .filter(|record| record.id == context)
        .ok_or_else(|| planner_error("unknown capturing closure context"))?;
    let arguments = closure.slots.iter().map(|&(slot, formal)| {
        let argument = declaration.arguments.iter()
            .find(|argument| argument.position as usize == formal)
            .ok_or_else(|| planner_error("a static capture slot has no specialized argument"))?;
        Ok(StaticClosureArgument { position: slot, ..argument.clone() })
    }).collect::<Result<Vec<_>, CraneliftBackendError>>()?;
    let id = next_specialization_id(result)?;
    result.static_declarations.insert(owner);
    result.specializations.push(PlannedClosureArgumentSpecialization {
        id,
        original_owner: owner,
        declaration_origin: closure.origin,
        arguments,
        scope: ClosureArgumentScope::CapturingClosure { context, retained },
    });
    result.workers.insert((context, closure.origin), id);
    Ok(id)
}

fn resolve_lexical_argument(
    plan: &StaticTransitionPlan<'_>,
    parents: &[Option<(StaticOriginId, usize)>],
    operand: StaticOriginId,
) -> Result<Option<StaticOriginId>, CraneliftBackendError> {
    let mut index = match plan.planned_occurrence_expr(operand)? {
        RuntimeExpr::LexicalClosure { .. } => return Ok(Some(operand)),
        RuntimeExpr::Var(index) => *index as usize,
        _ => return Ok(None),
    };
    let mut origin = operand;
    while let Some((parent, position)) = parents[origin.0 as usize] {
        match plan.planned_occurrence_expr(parent)? {
            RuntimeExpr::Let { .. } if position == 1 => {
                if index == 0 {
                    let value = plan.semantic.child_origin(parent, 0)?;
                    return Ok(matches!(
                        plan.planned_occurrence_expr(value)?,
                        RuntimeExpr::LexicalClosure { .. }
                    )
                    .then_some(value));
                }
                index -= 1;
            }
            RuntimeExpr::Match { cases, .. } if position > 0 => {
                let Some(outer) = index.checked_sub(cases[position - 1].binders) else {
                    return Ok(None);
                };
                index = outer;
            }
            RuntimeExpr::ComputationalMatch { cases, .. } if position > 0 => {
                let case = &cases[position - 1];
                let binders = deeper(case.argument_binders, case.ih_binder_count())?;
                let Some(outer) = index.checked_sub(binders) else {
                    return Ok(None);
                };
                index = outer;
            }
            RuntimeExpr::Closure { .. } | RuntimeExpr::LexicalClosure { .. } if position == 0 => {
                return Ok(None);
            }
            _ => {}
        }
        origin = parent;
    }
    Ok(None)
}

impl StaticTransitionPlan<'_> {
    /// Every closure-argument specialization that replaces source owner `O`:
    /// the specializations with `S.original_owner == O`, across both the
    /// Declaration and CapturingClosure scopes, in identity order. This is the
    /// only enumerator of replacements; every re-issuing family and the owner
    /// validator read it, and nothing else.
    pub(in crate::cranelift_backend::planning) fn closure_argument_replacements(
        &self,
        owner: PredeclaredFunctionId,
    ) -> Vec<ClosureArgumentSpecializationId> {
        self.closure_arguments.specializations.iter()
            .filter(|record| record.original_owner == owner)
            .map(|record| record.id)
            .collect()
    }

    /// The emitter at the root of `owner`'s generated-context chain. A
    /// `Specialization(k)` emits from the context of `k`, which was itself
    /// emitted by `k`'s own emission owner; the root is the first owner that
    /// is not a generated context.
    pub(in crate::cranelift_backend) fn continuation_emission_root(
        &self,
        owner: ContinuationEmissionOwner,
    ) -> Result<ContinuationEmissionOwner, CraneliftBackendError> {
        let mut current = owner;
        for _ in 0..=self.continuation_specializations.len() {
            match current {
                ContinuationEmissionOwner::Specialization(id) => {
                    current = self.continuation_specializations.get(id.0 as usize)
                        .filter(|unit| unit.id == id)
                        .ok_or_else(|| planner_error(
                            "a continuation emission owner names a specialization that was never interned",
                        ))?
                        .key.emission_owner;
                }
                // C2 (Architect evt_4261f3h6w33wc): a closure-argument unit has
                // two names, its fresh function and `ClosureArgument(S)`; only
                // the second is an emission owner. Keyed on the descriptor
                // population, not on any issuer's spelling.
                ContinuationEmissionOwner::Predeclared(function)
                    if self.abi.closure_argument_descriptors.iter()
                        .any(|descriptor| descriptor.function == function) =>
                {
                    return Err(planner_error(
                        "a closure-argument unit is named by its function; its emission owner \
                         is its ClosureArgument specialization",
                    ));
                }
                ContinuationEmissionOwner::Predeclared(_)
                | ContinuationEmissionOwner::Fusion(_)
                | ContinuationEmissionOwner::ClosureArgument(_) => return Ok(current),
            }
        }
        Err(planner_error("a continuation emission owner chain does not terminate"))
    }

    /// Record identity over a population re-issued per closure-argument
    /// specialization: a reading row emitted under `reading` sees a record
    /// emitted under `record` only when both share one continuation emission
    /// root. Every per-S copy shares its source coordinates, so the root is the
    /// rest of its identity. Where neither root is a closure-argument
    /// specialization the population is one record per origin and this is the
    /// identity, so those plans select exactly as before.
    pub(in crate::cranelift_backend) fn shares_emission_root(
        &self,
        reading: ContinuationEmissionOwner,
        record: ContinuationEmissionOwner,
    ) -> Result<bool, CraneliftBackendError> {
        let reading = self.continuation_emission_root(reading)?;
        let record = self.continuation_emission_root(record)?;
        Ok(match (reading, record) {
            (ContinuationEmissionOwner::ClosureArgument(_), _)
            | (_, ContinuationEmissionOwner::ClosureArgument(_)) => reading == record,
            _ => true,
        })
    }

    /// The scope context of `owner`'s emission root: the declaration
    /// specialization whose static formals everything emitted under it sees.
    /// `None` where the root is not a closure-argument specialization.
    pub(in crate::cranelift_backend) fn emission_scope_context(
        &self,
        owner: ContinuationEmissionOwner,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        self.closure_argument_root_of(owner)?
            .map(|root| Ok(self.closure_argument_specialization(root)?.scope_context()))
            .transpose()
    }

    /// Whether two emission owners belong to one declaration specialization,
    /// or neither belongs to any. A capturing worker and the declaration body
    /// that constructs it are different roots of one scope, so a record that a
    /// recorded placement moved from one to the other is still that scope's.
    pub(in crate::cranelift_backend::planning) fn shares_emission_scope(
        &self,
        left: ContinuationEmissionOwner,
        right: ContinuationEmissionOwner,
    ) -> Result<bool, CraneliftBackendError> {
        Ok(self.emission_scope_context(left)? == self.emission_scope_context(right)?)
    }

    /// The capturing worker `W` that emits `source`, when continuation unit
    /// `destination` runs that same worker's body: the unit is the copy of the
    /// emitting worker, under the same ABI. `None` when `source` is not emitted
    /// by a worker directly, or the unit runs another body or another worker's.
    pub(in crate::cranelift_backend::planning) fn copied_emitting_worker(
        &self,
        source: ContinuationEmissionOwner,
        destination: super::continuations::ContinuationSpecializationId,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let ContinuationEmissionOwner::ClosureArgument(worker) = source else { return Ok(None) };
        let unit = self.continuation_specializations.get(destination.0 as usize)
            .filter(|unit| unit.id == destination)
            .ok_or_else(|| planner_error("a K-call destination names a specialization that was never interned"))?;
        Ok((unit.key.worker.capturing_worker == Some(worker)).then_some(worker))
    }

    /// The entry slot at which `destination` holds the static run word that
    /// worker `worker` holds at `declared_slot`. Both functions have the
    /// worker's ABI in one order, so the position is the same; the worker's
    /// frame calls it a capture and the destination context's a parameter.
    /// Refuses unless `declared_slot` is the position `coordinate` names in the
    /// worker's own frame and the destination's worker declares a static run
    /// word there.
    pub(in crate::cranelift_backend::planning) fn copied_worker_run_slot(
        &self,
        worker: ClosureArgumentSpecializationId,
        destination: super::continuations::ContinuationSpecializationId,
        coordinate: super::continuations::ContinuationSourceCoordinate,
        declared_slot: u32,
    ) -> Result<u32, CraneliftBackendError> {
        let unit = self.continuation_specializations.get(destination.0 as usize)
            .filter(|unit| unit.id == destination)
            .ok_or_else(|| planner_error("a K-call destination names a specialization that was never interned"))?;
        let named = matches!(coordinate,
            super::continuations::ContinuationSourceCoordinate::EntryAbi {
                source_owner, source_abi_position, ..
            } if source_owner == self.closure_argument_function(worker)?
                && source_abi_position == declared_slot);
        let run_word = declared_slot.checked_sub(unit.key.worker.declared_arity)
            .and_then(|ordinal| unit.key.worker.captures.iter().find(|capture| capture.ordinal == ordinal))
            .is_some_and(|capture| matches!(capture.source,
                super::continuations::ContinuationWorkerCaptureSource::StaticArgumentRun { .. }));
        if !named || !run_word {
            return Err(planner_error(
                "a transported static run word's entry slot is not that word's slot in the destination's worker frame",
            ));
        }
        Ok(declared_slot)
    }

    /// Whether `ancestor` is on `owner`'s emission chain: `owner` is `ancestor`,
    /// or is emitted, directly or through generated contexts, from inside it.
    /// Planner identity only; no origin.
    pub(in crate::cranelift_backend) fn continuation_emission_chain_contains(
        &self,
        owner: ContinuationEmissionOwner,
        ancestor: ContinuationEmissionOwner,
    ) -> Result<bool, CraneliftBackendError> {
        let mut current = owner;
        for _ in 0..=self.continuation_specializations.len() {
            if current == ancestor {
                return Ok(true);
            }
            match current {
                ContinuationEmissionOwner::Specialization(id) => {
                    current = self.continuation_specializations.get(id.0 as usize)
                        .filter(|unit| unit.id == id)
                        .ok_or_else(|| planner_error(
                            "a continuation emission owner names a specialization that was never interned",
                        ))?
                        .key.emission_owner;
                }
                ContinuationEmissionOwner::Predeclared(_)
                | ContinuationEmissionOwner::Fusion(_)
                | ContinuationEmissionOwner::ClosureArgument(_) => return Ok(false),
            }
        }
        Err(planner_error("a continuation emission owner chain does not terminate"))
    }

    /// The owner validator's law for one record of a re-issued family: the
    /// record's emission owner and the source owners it carries as provenance.
    ///
    /// - Emitted at root `ClosureArgument(R)`, directly or through a chain of
    ///   generated contexts: each provenance owner `O'` is admitted iff exactly
    ///   one `T` in `closure_argument_replacements(O')` has
    ///   `T.scope_context() == R.scope_context()`. Zero or several matches
    ///   refuse for `O'`; `O' == R.original_owner` is the case `T == R`.
    /// - Any other root: a replaced provenance owner, or a replaced
    ///   `Predeclared(O)` root, refuses for it.
    ///
    /// Provenance owners stay provenance: this resolves none of them to a
    /// frame, an ABI or code.
    fn reissued_record_refusal(
        &self,
        emission_owner: ContinuationEmissionOwner,
        provenance: &[PredeclaredFunctionId],
    ) -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
        let excluded = &self.closure_arguments.static_declarations;
        match self.continuation_emission_root(emission_owner)? {
            ContinuationEmissionOwner::Predeclared(owner) if excluded.contains(&owner) => {
                return Ok(Some(owner));
            }
            ContinuationEmissionOwner::ClosureArgument(id) => {
                let record = self.closure_argument_specialization(id)?;
                let root = record.scope_context();
                for owner in provenance.iter().copied() {
                    let mut matches = 0usize;
                    for candidate in self.closure_argument_replacements(owner) {
                        if self.closure_argument_specialization(candidate)?.scope_context() == root {
                            matches += 1;
                        }
                    }
                    if matches != 1 {
                        // A provenance owner that no specialization replaces
                        // has no refusal symbol of its own; the root's
                        // replaced owner names the declaration instead.
                        return Ok(Some(if excluded.contains(&owner) { owner } else { record.original_owner }));
                    }
                }
                return Ok(None);
            }
            ContinuationEmissionOwner::Predeclared(_) | ContinuationEmissionOwner::Fusion(_) => {}
            ContinuationEmissionOwner::Specialization(_) => {
                return Err(planner_error("a continuation emission root is a generated context"));
            }
        }
        Ok(provenance.iter().copied().find(|owner| excluded.contains(owner)))
    }

    /// The owner law for an aggregate-family record derived from one interned
    /// continuation specialization: its emission owner is authority, and the
    /// specialization's producer and consumer owners are provenance, exactly
    /// as for the specialization itself.
    fn specialization_derived_refusal(
        &self,
        emission_owner: ContinuationEmissionOwner,
        specialization: super::continuations::ContinuationSpecializationId,
    ) -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
        let unit = self.continuation_specializations.get(specialization.0 as usize)
            .ok_or_else(|| planner_error("an aggregate-family record names no interned specialization"))?;
        self.reissued_record_refusal(emission_owner, &[unit.key.producer_owner, unit.key.consumer_owner])
    }

    /// The installed per-owner records are the boundary, not a list of IR
    /// shapes. The raw occurrence table itself remains source provenance.
    ///
    /// Families are checked in a fixed order and the first refusing family
    /// raises. The continuation, response and aggregate families
    /// (recursive residual dispositions, per-emitter and unclassified
    /// materializations) are re-issued per closure-argument specialization
    /// and follow [`Self::reissued_record_refusal`]; checked-IH transports
    /// follow the placement lineage; every other family is not yet re-issued
    /// and refuses any replaced owner, including one reached through a
    /// closure-argument emission root.
    pub(in crate::cranelift_backend) fn validate_closure_argument_owners(
        &self,
    ) -> Result<(), CraneliftBackendError> {
        if let Some((family, owner)) = self.first_closure_argument_owner_refusal()? {
            #[cfg(feature = "px8-ds-test-support")]
            record_closure_argument_owner_refusal(family);
            #[cfg(not(feature = "px8-ds-test-support"))]
            let _ = family;
            return Err(self.closure_argument_owner_refusal(owner)?);
        }
        Ok(())
    }

    /// CASL C4: executable worker overrides lower as calls. A D5a template-only
    /// worker lowers through its specialized template when a continuation under
    /// this emission root selects it. Refuse uncovered templates and D2f
    /// fusion-owned bodies here: they have no specialized Function to call.
    ///
    /// Called only from the last planning boundary (lowering/core.rs), after
    /// fusion-owned bodies are installed: they feed `body_dispositions` and
    /// `executable_units`, and are not installed when construction validates
    /// the owners.
    pub(in crate::cranelift_backend) fn closure_argument_worker_disposition_refusal(
        &self,
    ) -> Result<(), CraneliftBackendError> {
        if self.abi.closure_argument_descriptors.is_empty() {
            return Ok(());
        }
        let dispositions = self.body_dispositions()?;
        let template_overrides = self.template_overrides_under(&dispositions)?;
        let body_axis: BTreeMap<PredeclaredFunctionId, StaticOriginId> = self
            .emittable_units()?
            .into_iter()
            .map(|unit| (unit.function(), unit.body_occurrence()))
            .collect();
        let executable = self.executable_units()?;
        let executable_functions: BTreeSet<PredeclaredFunctionId> =
            executable.iter().map(|unit| unit.function()).collect();
        for unit in &executable {
            let AbiUnitDefinition::ClosureArgumentSpecialization { specialization } = unit.definition() else {
                continue;
            };
            for (body_origin, worker) in self.closure_argument_worker_overrides(specialization)? {
                if template_overrides.is_template(specialization, body_origin) {
                    continue;
                }
                let function = self.closure_argument_function(worker)?;
                let body = body_axis.get(&function).ok_or_else(|| {
                    planner_error("a capturing closure worker an emission overrides with has no descriptor")
                })?;
                let reason = match dispositions.get(body) {
                    None if executable_functions.contains(&function) => continue,
                    None => return Err(planner_error(
                        "a capturing closure worker an emission overrides with is not executable",
                    )),
                    Some(BodyEmissionDisposition::ContinuationTemplate) =>
                        "is template-only, and no continuation specialization this emission owns selects it",
                    Some(BodyEmissionDisposition::FusionOwned(_)) =>
                        "is lowered inside a static continuation fusion",
                };
                let scope = self.closure_argument_specialization(specialization)?.scope_context();
                let origin = self.closure_argument_specialization(scope)?.declaration_origin;
                let symbol = self.closure_argument_diagnostic_symbol(origin)?;
                return Err(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
                    "a capturing closure in {symbol} is specialized for a closure argument, and its worker body \
                     {reason}; a closure-argument worker does not compose with that yet"
                )));
            }
        }
        Ok(())
    }

    /// The owner law for one response or bracket row: its emission owner is
    /// authority, and its effect and operation owners are provenance.
    fn response_row_refusal(
        &self,
        record: &super::responses::StaticResponseContinuation,
    ) -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
        let provenance = [record.effect_source_owner().function(), record.operation_source_owner().function()];
        self.reissued_record_refusal(record.base_owner(), &provenance)
    }

    #[cfg(feature = "px8-ds-test-support")]
    pub(super) fn record_response_rows(&self) -> Result<(), CraneliftBackendError> {
        let Some(plan) = RESPONSE_ROWS.with(|slot| slot.borrow().as_ref().map(|(plans, _)| *plans))
        else {
            return Ok(());
        };
        let excluded = &self.closure_arguments.static_declarations;
        let mut rows = Vec::new();
        let records = self.static_response_continuations.iter()
            .map(|record| (ClosureArgumentOwnerFamily::StaticResponseContinuations, record.id().ordinal(), record))
            .chain(self.bracket_rows.iter()
                .map(|(id, record)| (ClosureArgumentOwnerFamily::BracketRows, id.ordinal(), record)));
        for (family, id, record) in records {
            let root = self.continuation_emission_root(record.base_owner())?;
            let (root_specialization, root_replaced_owner) = match root {
                ContinuationEmissionOwner::ClosureArgument(s) =>
                    (Some(s.0), Some(self.closure_argument_specialization(s)?.original_owner.0)),
                _ => (None, None),
            };
            rows.push(ClosureArgumentResponseRowObservation {
                plan,
                family: family.name(),
                id,
                root_specialization,
                root_replaced_owner,
                root_is_replaced_declaration: matches!(root,
                    ContinuationEmissionOwner::Predeclared(owner) if excluded.contains(&owner)),
                effect_source_owner: record.effect_source_owner().function().0,
                operation_source_owner: record.operation_source_owner().function().0,
                owner_refusal: self.response_row_refusal(record)?.map(|owner| owner.0),
            });
        }
        RESPONSE_ROWS.with(|slot| {
            if let Some((plans, observed)) = slot.borrow_mut().as_mut() {
                *plans += 1;
                observed.extend(rows);
            }
        });
        Ok(())
    }

    /// The owner law for one checked-IH environment transport whose source is
    /// rooted at `ClosureArgument(R)`: admitted iff its destination is rooted
    /// at some `ClosureArgument(R')` with the same scope context, otherwise
    /// refused for R's replaced owner. `None` for any other source root,
    /// which keeps the unowned law.
    fn transport_lineage_refusal(
        &self,
        record: &super::aggregates::CheckedIhEnvironmentTransport,
    ) -> Result<Option<Option<PredeclaredFunctionId>>, CraneliftBackendError> {
        let ContinuationEmissionOwner::ClosureArgument(source_root) =
            self.continuation_emission_root(record.source_owner())?
        else {
            return Ok(None);
        };
        let admitted = self.shares_emission_scope(record.source_owner(), record.destination_owner())?;
        let source_root = self.closure_argument_specialization(source_root)?;
        Ok(Some((!admitted).then_some(source_root.original_owner)))
    }

    fn first_closure_argument_owner_refusal(
        &self,
    ) -> Result<Option<(ClosureArgumentOwnerFamily, PredeclaredFunctionId)>, CraneliftBackendError> {
        let excluded = &self.closure_arguments.static_declarations;
        if excluded.is_empty() {
            return Ok(None);
        }
        // C2: `synthesized_aggregate_record` looks synthesized uses up
        // directly, without reaching `continuation_emission_root`, so every
        // issued owner is put through the guard here. Every closure-argument
        // specialization enters `static_declarations`, so a plan this early
        // return skips has no closure-argument unit for the guard to name.
        for record in self.aggregate_ownership.iter() {
            if let super::aggregates::AggregateOccurrenceProducer::SynthesizedUse { owner, .. } = &record.producer {
                self.continuation_emission_root(*owner)?;
            }
        }
        use ClosureArgumentOwnerFamily as Family;
        // Re-issued families: the emission owner is authority, the source
        // owners are provenance joined through the replacement enumerator.
        for record in &self.continuation_specializations {
            let provenance = [record.key.producer_owner, record.key.consumer_owner];
            if let Some(owner) = self.reissued_record_refusal(record.key.emission_owner, &provenance)? {
                return Ok(Some((Family::ContinuationSpecializations, owner)));
            }
        }
        for record in &self.continuation_specialization_calls {
            let provenance = [record.token.producer_owner];
            if let Some(owner) = self.reissued_record_refusal(record.token.emission_owner, &provenance)? {
                return Ok(Some((Family::ContinuationCalls, owner)));
            }
        }
        for record in &self.continuation_contexts {
            let emitter = ContinuationEmissionOwner::Specialization(record.enclosing_specialization);
            if let Some(owner) = self.reissued_record_refusal(emitter, &[record.raw_owner])? {
                return Ok(Some((Family::ContinuationContexts, owner)));
            }
        }
        // Producer alternative sets group re-issued continuation calls by
        // their raw emission owner and result, so each set is already per
        // emitter; its members' producer owners are provenance.
        for record in &self.producer_alternative_sets {
            let provenance: Vec<PredeclaredFunctionId> =
                record.members.iter().map(|member| member.producer_owner()).collect();
            if let Some(owner) = self.reissued_record_refusal(record.emission_owner, &provenance)? {
                return Ok(Some((Family::ProducerAlternativeSets, owner)));
            }
        }
        // Response rows are derived per specialization from its own unit's
        // demand; the effect and operation owners are provenance.
        for record in &self.static_response_continuations {
            if let Some(owner) = self.response_row_refusal(record)? {
                return Ok(Some((Family::StaticResponseContinuations, owner)));
            }
        }
        for record in self.bracket_rows.values() {
            if let Some(owner) = self.response_row_refusal(record)? {
                return Ok(Some((Family::BracketRows, owner)));
            }
        }
        // Families not yet re-issued: any replaced owner refuses by name,
        // whether it is carried raw or reached through a closure-argument root.
        let unowned = |owner: ContinuationEmissionOwner| -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
            Ok(match self.continuation_emission_root(owner)? {
                ContinuationEmissionOwner::Predeclared(id) => excluded.contains(&id).then_some(id),
                ContinuationEmissionOwner::ClosureArgument(id) =>
                    Some(self.closure_argument_specialization(id)?.original_owner),
                ContinuationEmissionOwner::Fusion(_) => None,
                ContinuationEmissionOwner::Specialization(_) =>
                    return Err(planner_error("a continuation emission root is a generated context")),
            })
        };
        let source = |owner: PredeclaredFunctionId| excluded.contains(&owner).then_some(owner);
        let first = |owners: &mut dyn Iterator<Item = Result<Option<PredeclaredFunctionId>, CraneliftBackendError>>|
            -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
            for owner in owners {
                if let Some(owner) = owner? {
                    return Ok(Some(owner));
                }
            }
            Ok(None)
        };
        let families: [(Family, Option<PredeclaredFunctionId>); 10] = [
            (Family::Fusion, first(&mut self.static_continuation_fusions.installed_keys().iter()
                .flat_map(|record| [Ok(source(record.producer_owner)), Ok(source(record.consumer_owner))]))?),
            (Family::HandlerResumptions, first(&mut self.handler_resumptions.iter().map(|record| unowned(record.emission_owner)))?),
            // C3: relay facts are materialized per emission frame, and a
            // closure-argument unit's slot run is its own, so they are keyed on
            // the instance and admitted by lineage from semantic provenance.
            (Family::RelayDrivePairs, first(&mut self.relay_drive_pairs.keys().map(|(origin, owner)| {
                let provenance = self.semantic.function_owner(*origin)?;
                self.reissued_record_refusal(*owner, provenance.as_slice())
            }))?),
            (Family::RelayRoutes, first(&mut self.relay_routes.keys().map(|(origin, owner, _)| {
                let provenance = self.semantic.function_owner(*origin)?;
                self.reissued_record_refusal(*owner, provenance.as_slice())
            }))?),
            (Family::RecursiveResidualDispositions, first(&mut self.recursive_residual_dispositions.iter()
                .map(|record| self.specialization_derived_refusal(record.owner, record.specialization)))?),
            (Family::RecursiveCarrierBoxedStores, first(&mut self.recursive_carrier_boxed_stores.iter().map(|record| unowned(record.owner)))?),
            (Family::CheckedIhEnvironmentTransports, first(&mut self.checked_ih_environment_transports.iter()
                .flat_map(|record| match self.transport_lineage_refusal(record) {
                    Ok(Some(verdict)) => vec![Ok(verdict)],
                    Ok(None) => vec![unowned(record.source_owner()), unowned(record.destination_owner())],
                    Err(error) => vec![Err(error)],
                }))?),
            (Family::PerEmitterMaterializations, first(&mut self.per_emitter_materializations.iter()
                .map(|record| self.specialization_derived_refusal(record.owner, record.specialization)))?),
            (Family::UnclassifiedMaterializations, first(&mut self.unclassified_materializations.iter()
                .map(|record| -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
                    let provenance = self.semantic.function_owner(record.construct_origin)?;
                    self.reissued_record_refusal(record.owner, provenance.as_slice())
                }))?),
            // Admitted per emission owner: a witness's records (its own owner
            // and its response owners) must share its owner's emission root.
            // A record under another closure-argument root, or under a
            // replaced declaration's raw owner, still refuses.
            (Family::SelectedPendingCalls, first(&mut self.selected_pending_calls.values().flat_map(|record| match record {
                super::selected_pending_calls::PendingCallAdmission::ValidatedResponseOwner(witness) =>
                    Some(witness.closure_argument_owner_records().map(move |owner| (witness.emission_owner(), owner))),
                super::selected_pending_calls::PendingCallAdmission::Refused(_)
                | super::selected_pending_calls::PendingCallAdmission::NotApplicable => None,
            }).flatten().map(|(admitted, owner)| -> Result<Option<PredeclaredFunctionId>, CraneliftBackendError> {
                if !self.shares_emission_root(admitted, owner)? {
                    return Ok(unowned(owner)?.or(unowned(admitted)?));
                }
                Ok(match self.continuation_emission_root(owner)? {
                    ContinuationEmissionOwner::Predeclared(id) => excluded.contains(&id).then_some(id),
                    _ => None,
                })
            }))?),
        ];
        // Every family admits its records. Native lowering defines a
        // closure-argument unit under its own `ClosureArgument(S)` owner (see
        // `abi_unit_emission_owner`), so a re-issued continuation reaches
        // emission and is declared there.
        Ok(families.into_iter().find_map(|(family, owner)| owner.map(|owner| (family, owner))))
    }

    /// The refusal for a plan owned per declaration by a source emission that
    /// a closure-argument specialization replaces. `None` when `owner` is not
    /// replaced. Consumers that read such a plan before the owner validation
    /// runs raise the same refusal at their point of use.
    pub(super) fn excluded_closure_argument_owner(
        &self,
        owner: PredeclaredFunctionId,
    ) -> Result<Option<CraneliftBackendError>, CraneliftBackendError> {
        if !self.closure_arguments.static_declarations.contains(&owner) {
            return Ok(None);
        }
        self.closure_argument_owner_refusal(owner).map(Some)
    }

    fn closure_argument_owner_refusal(
        &self,
        owner: PredeclaredFunctionId,
    ) -> Result<CraneliftBackendError, CraneliftBackendError> {
        let record = self.closure_arguments.specializations.iter()
            .find(|record| record.original_owner == owner)
            .ok_or_else(|| planner_error("excluded closure argument owner has no specialization"))?;
        let origin = self.closure_argument_specialization(record.scope_context())?.declaration_origin;
        let symbol = self.closure_argument_diagnostic_symbol(origin)?;
        Ok(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
            "an occurrence in {symbol} has a plan owned per declaration, which a closure-argument specialization does not own"
        )))
    }

    /// The owner refusal for a record a closure-argument specialization `id`
    /// emits, read by a consumer of `family`, which is not re-issued per
    /// specialization yet. Same text as every other owner refusal; the family
    /// is observable only through test support.
    pub(in crate::cranelift_backend) fn closure_argument_unowned_family_refusal(
        &self,
        id: ClosureArgumentSpecializationId,
        family: ClosureArgumentOwnerFamily,
    ) -> CraneliftBackendError {
        #[cfg(feature = "px8-ds-test-support")]
        record_closure_argument_owner_refusal(family);
        #[cfg(not(feature = "px8-ds-test-support"))]
        let _ = family;
        match self.closure_argument_specialization(id) {
            Ok(record) => self.closure_argument_owner_refusal(record.original_owner)
                .unwrap_or_else(|error| error),
            Err(error) => error,
        }
    }

    /// Refuse, as a reader of `family`, a record emitted under a
    /// closure-argument root: that family is not re-issued per specialization
    /// yet, so the reader would see one source record once per replacement.
    /// The capture words of the closure value the literal at `seat`
    /// constructs when emitted under `owner` (Architect `evt_4b15keg5pv73q`):
    /// a capturing worker's ABI iff `owner`'s emission root is
    /// `ClosureArgument(R)` and `workers` has `(scope_context(R), seat)`,
    /// otherwise every literal capture as an occurrence.
    pub(in crate::cranelift_backend) fn closure_capture_words(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<Vec<super::continuations::ClosureCaptureWord>, CraneliftBackendError> {
        Ok(self.closure_capture_words_and_worker(owner, seat)?.1)
    }

    /// [`Self::closure_capture_words`] together with the capturing worker
    /// whose ABI they are, from the one root and `workers` branch, so the
    /// words and the worker a boundary environment records cannot disagree
    /// (Architect evt_4nbwj150b7532, 3c). `None` exactly when the words are
    /// the literal captures.
    pub(in crate::cranelift_backend) fn closure_capture_words_and_worker(
        &self,
        owner: ContinuationEmissionOwner,
        seat: StaticOriginId,
    ) -> Result<
        (Option<ClosureArgumentSpecializationId>, Vec<super::continuations::ClosureCaptureWord>),
        CraneliftBackendError,
    > {
        use super::continuations::{ClosureCaptureSlot, ClosureCaptureWord};
        let root = match self.continuation_emission_root(owner)? {
            ContinuationEmissionOwner::ClosureArgument(root) => Some(root),
            _ => None,
        };
        let (worker, slots) = super::continuations::closure_capture_slots(self, root, seat)?;
        Ok((worker, slots.into_iter().map(|slot| match slot {
            ClosureCaptureSlot::Literal { origin, .. } => ClosureCaptureWord::Occurrence(origin),
            ClosureCaptureSlot::Run { argument, word, slot, source } => {
                ClosureCaptureWord::StaticArgumentRun { argument, word, slot, source }
            }
        }).collect()))
    }

    /// The named refusal for a reader of a worker capture list that has no
    /// law for a closure-argument capturing worker's ABI: a static argument's
    /// run word, or a retained word whose ordinal is not its source capture
    /// position. Such a list exists only under a closure-argument root.
    pub(in crate::cranelift_backend) fn capturing_worker_refusal(
        &self,
        owner: ContinuationEmissionOwner,
        family: ClosureArgumentOwnerFamily,
    ) -> CraneliftBackendError {
        match self.refuse_closure_argument_rooted(owner, family) {
            Err(error) => error,
            Ok(()) => planner_error(
                "a closure-argument capturing worker's capture list is outside a closure-argument root",
            ),
        }
    }

    /// The closure-argument specialization whose static slot `coordinate`
    /// names, read under the emission `emission` (Architect
    /// evt_3hd1fep6a14a5, R2). `Some(S)` iff the emission's root is
    /// `ClosureArgument(R)`, the coordinate is an entry coordinate of source
    /// owner `O` at position `p`, exactly one specialization S in R's
    /// specialization context (`S.scope_context() == R.scope_context()`) has
    /// original owner `O`, and `closure_argument_static_index(S, p)` names a
    /// static argument. Static-ness is read from the specialization record,
    /// never from whether a W ordinal exists.
    pub(in crate::cranelift_backend::planning) fn static_slot_specialization(
        &self,
        emission: ContinuationEmissionOwner,
        coordinate: super::continuations::ContinuationSourceCoordinate,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let ContinuationEmissionOwner::ClosureArgument(root) = self.continuation_emission_root(emission)? else {
            return Ok(None);
        };
        let super::continuations::ContinuationSourceCoordinate::EntryAbi {
            source_owner, source_abi_position, ..
        } = coordinate else {
            return Ok(None);
        };
        let context = self.closure_argument_specialization(root)?.scope_context();
        let candidates = self.closure_arguments.specializations.iter()
            .filter(|record| record.scope_context() == context && record.original_owner == source_owner)
            .map(|record| record.id)
            .collect::<Vec<_>>();
        let specialization = match candidates.as_slice() {
            [] => return Ok(None),
            [specialization] => *specialization,
            _ => return Err(planner_error(
                "two closure-argument specializations in one context replace one source owner",
            )),
        };
        Ok(self.closure_argument_static_index(specialization, source_abi_position)?
            .map(|_| specialization))
    }

    pub(in crate::cranelift_backend) fn refuse_closure_argument_rooted(
        &self,
        owner: ContinuationEmissionOwner,
        family: ClosureArgumentOwnerFamily,
    ) -> Result<(), CraneliftBackendError> {
        match self.continuation_emission_root(owner)? {
            ContinuationEmissionOwner::ClosureArgument(id) => {
                Err(self.closure_argument_unowned_family_refusal(id, family))
            }
            ContinuationEmissionOwner::Predeclared(_) | ContinuationEmissionOwner::Fusion(_) => Ok(()),
            ContinuationEmissionOwner::Specialization(_) => {
                Err(planner_error("a continuation emission root is a generated context"))
            }
        }
    }

    /// Fail closed where a reader whose own plane carries no emission root
    /// selects one record by origin: more than one match with a
    /// closure-argument root among them is the per-S copy population that
    /// reader cannot tell apart, so it refuses for `family` rather than pick.
    /// Any other multiplicity is left to the reader's existing law.
    pub(in crate::cranelift_backend) fn refuse_closure_argument_copies(
        &self,
        owners: impl IntoIterator<Item = ContinuationEmissionOwner>,
        family: ClosureArgumentOwnerFamily,
    ) -> Result<(), CraneliftBackendError> {
        let mut count = 0usize;
        let mut rooted = None;
        for owner in owners {
            count += 1;
            if rooted.is_none() {
                if let ContinuationEmissionOwner::ClosureArgument(id) = self.continuation_emission_root(owner)? {
                    rooted = Some(id);
                }
            }
        }
        match rooted {
            Some(id) if count > 1 => Err(self.closure_argument_unowned_family_refusal(id, family)),
            _ => Ok(()),
        }
    }

    /// The position in specialization `id`'s entry run of the replaced source
    /// owner's entry position `source_position`, read off the same layout
    /// `install_closure_argument_abi` gives the specialization. `None` for a
    /// static formal (Declaration scope) or a static capture slot (capturing
    /// closure scope): the specialization has no word for it.
    /// The static argument of specialization `id` that replaces the source
    /// owner's entry position `source_position`, in the coordinate the record
    /// keys its arguments by: a parameter position (Declaration scope) or a
    /// capture ordinal (CapturingClosure scope). `None` when the position
    /// keeps a word in the specialization.
    pub(super) fn closure_argument_static_index(
        &self,
        id: ClosureArgumentSpecializationId,
        source_position: u32,
    ) -> Result<Option<usize>, CraneliftBackendError> {
        let record = self.closure_argument_specialization(id)?;
        let base = self.abi.descriptors.get(record.original_owner.0 as usize)
            .filter(|descriptor| descriptor.function == record.original_owner)
            .ok_or_else(|| planner_error("closure argument source has no ABI descriptor"))?;
        let key = match record.scope {
            ClosureArgumentScope::Declaration => source_position,
            ClosureArgumentScope::CapturingClosure { .. } => {
                // Raw by design: a closure-argument coordinate in its base declaration, not emitted under any owner.
                match source_position.checked_sub(base.raw_header.raw().parameters) {
                    Some(capture) => capture,
                    // A capturing closure's own parameters are never static.
                    None => return Ok(None),
                }
            }
        };
        let matches = record.arguments.iter().enumerate()
            .filter(|(_, argument)| argument.position == key)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        match matches.as_slice() {
            [] => Ok(None),
            [index] => Ok(Some(*index)),
            _ => Err(planner_error("a closure argument entry position names two static arguments")),
        }
    }

    pub(super) fn closure_argument_entry_position(
        &self,
        id: ClosureArgumentSpecializationId,
        source_position: u32,
    ) -> Result<Option<u32>, CraneliftBackendError> {
        let record = self.closure_argument_specialization(id)?;
        let base = self.abi.descriptors.get(record.original_owner.0 as usize)
            .filter(|descriptor| descriptor.function == record.original_owner)
            .ok_or_else(|| planner_error("closure argument source has no ABI descriptor"))?;
        // Raw by design: a closure-argument entry position in its base declaration, not emitted under any owner.
        let parameters = base.raw_header.raw().parameters;
        let inputs = parameters.checked_add(base.raw_header.raw().captures)
            .ok_or_else(|| planner_capacity_error("closure argument entry run exhausted"))?;
        if source_position >= inputs {
            return Err(planner_error("a closure argument entry position is outside its source run"));
        }
        let statics = record.arguments.iter().map(|argument| argument.position).collect::<BTreeSet<_>>();
        let below = |position: u32| u32::try_from(statics.range(..position).count())
            .map_err(|_| planner_capacity_error("closure argument count exhausted"));
        Ok(match record.scope {
            ClosureArgumentScope::Declaration if source_position < parameters => {
                match statics.contains(&source_position) {
                    true => None,
                    false => Some(source_position - below(source_position)?),
                }
            }
            ClosureArgumentScope::Declaration => {
                let removed = u32::try_from(statics.len())
                    .map_err(|_| planner_capacity_error("closure argument count exhausted"))?;
                Some(source_position.checked_sub(removed)
                    .ok_or_else(|| planner_error("closure argument count exceeds declaration arity"))?)
            }
            ClosureArgumentScope::CapturingClosure { .. } if source_position < parameters => Some(source_position),
            ClosureArgumentScope::CapturingClosure { .. } => {
                let capture = source_position - parameters;
                match statics.contains(&capture) {
                    true => None,
                    false => Some(parameters + capture - below(capture)?),
                }
            }
        })
    }

    /// **The closed key (Architect `evt_4bf34n3epdqqm` item 4).** Under a
    /// closure-argument root `R`, no continuation unit's key and no
    /// per-emitter record names a static formal by its source coordinate: an
    /// `EntryAbi` position of a source owner whose replacement in `R`'s family
    /// keeps no word for it. Such a formal is held as its capture run, in the
    /// replacement's own entry coordinates, wherever `R` emits.
    pub(super) fn validate_closure_argument_closed_keys(&self) -> Result<(), CraneliftBackendError> {
        use super::continuations::ContinuationSourceCoordinate;
        let names_static_formal = |root: ClosureArgumentSpecializationId,
                                   coordinate: ContinuationSourceCoordinate|
         -> Result<bool, CraneliftBackendError> {
            let ContinuationSourceCoordinate::EntryAbi { source_owner, source_abi_position, .. } =
                coordinate
            else {
                return Ok(false);
            };
            let family = self.closure_argument_specialization(root)?.scope_context();
            let mut replacements = Vec::new();
            for candidate in self.closure_argument_replacements(source_owner) {
                if self.closure_argument_specialization(candidate)?.scope_context() == family {
                    replacements.push(candidate);
                }
            }
            let [replacement] = replacements.as_slice() else {
                return Ok(false);
            };
            Ok(self.closure_argument_entry_position(*replacement, source_abi_position)?.is_none())
        };
        let refusal = || planner_error(
            "a closure-argument emission names a static formal by its source coordinate",
        );
        // A capture carries an issued run source exactly when it is a static
        // argument's run word.
        for unit in &self.continuation_specializations {
            for capture in &unit.key.worker.captures {
                let run_word = matches!(
                    capture.source(),
                    super::continuations::ContinuationWorkerCaptureSource::StaticArgumentRun { .. }
                );
                if run_word != capture.run_source().is_some() {
                    return Err(planner_error(
                        "a worker capture carries an issued run source exactly when it is a static argument run word",
                    ));
                }
            }
        }
        for unit in &self.continuation_specializations {
            let ContinuationEmissionOwner::ClosureArgument(root) =
                self.continuation_emission_root(unit.key.emission_owner)?
            else {
                continue;
            };
            for capture in &unit.key.worker.captures {
                let coordinate = match capture.run_source() {
                    Some(run) => Some(run.coordinate),
                    None => super::per_emitter_availability::worker_source_slot(self, capture)?
                        .ok()
                        .map(|source| source.coordinate),
                };
                if let Some(coordinate) = coordinate {
                    if names_static_formal(root, coordinate)? {
                        return Err(refusal());
                    }
                }
            }
            for input in &unit.key.continuation_inputs {
                if names_static_formal(root, input.coordinate)? {
                    return Err(refusal());
                }
            }
        }
        for point in &self.per_emitter_materializations {
            let ContinuationEmissionOwner::ClosureArgument(root) =
                self.continuation_emission_root(point.owner)?
            else {
                continue;
            };
            for capture in &point.captures {
                if let Some(coordinate) = capture.source {
                    if names_static_formal(root, coordinate)? {
                        return Err(refusal());
                    }
                }
            }
        }
        Ok(())
    }

    /// Closed flow sets of admitted changed callee formals.
    pub(in crate::cranelift_backend) fn closure_argument_flows(&self) -> &BTreeMap<(StaticOriginId, u32), Vec<StaticOriginId>> {
        &self.closure_arguments.flows
    }

    /// The select arms of one flow, in label order (Architect
    /// `evt_64mpznwm6h6y6`): each member's capturing workers, one per scope
    /// that constructs it, or its own body when it captures no static formal.
    /// The carrier label, the labelled select and the call edges all follow
    /// this one list. It is not narrowed to the arms a given select can
    /// receive: an arm that cannot arrive is never taken.
    pub(in crate::cranelift_backend) fn closure_argument_flow_arms(
        &self,
        declaration: StaticOriginId,
        position: u32,
    ) -> Result<Vec<(StaticOriginId, Option<ClosureArgumentSpecializationId>)>, CraneliftBackendError> {
        let members = self.closure_arguments.flows.get(&(declaration, position))
            .ok_or_else(|| planner_error("a closure-argument flow application names no flow"))?;
        let mut arms = Vec::new();
        for &member in members {
            let before = arms.len();
            for (&(_, closure), &worker) in &self.closure_arguments.workers {
                if closure == member {
                    arms.push((member, Some(worker)));
                }
            }
            if arms.len() == before {
                arms.push((member, None));
            }
        }
        Ok(arms)
    }

    /// The label of a flow member's carrier: the position of its (member,
    /// worker) pair in [`Self::closure_argument_flow_arms`]. `None` exactly
    /// when the carrier's emission root is a declaration or closure body that
    /// closure-argument specializations replace: that owner is never emitted,
    /// so its carrier reaches no select.
    pub(super) fn closure_argument_flow_label(
        &self,
        flow: (StaticOriginId, u32),
        member: StaticOriginId,
        owner: ContinuationEmissionOwner,
        worker: Option<ClosureArgumentSpecializationId>,
    ) -> Result<Option<u32>, CraneliftBackendError> {
        if let ContinuationEmissionOwner::Predeclared(root) = self.continuation_emission_root(owner)? {
            if self.closure_arguments.static_declarations.contains(&root) {
                return Ok(None);
            }
        }
        let ordinal = self.closure_argument_flow_arms(flow.0, flow.1)?
            .iter()
            .position(|arm| *arm == (member, worker))
            .ok_or_else(|| planner_error("a closure-argument flow carrier has no select arm"))?;
        u32::try_from(ordinal).map(Some)
            .map_err(|_| planner_capacity_error("a closure-argument flow ordinal exceeds the label space"))
    }

    #[cfg(test)]
    pub(super) fn closure_argument_flow_applications(
        &self,
    ) -> &BTreeMap<StaticOriginId, ClosureArgumentFlowApplication> {
        &self.closure_arguments.flow_applications
    }

    /// The flow application whose outermost `Call` has the callee `callee`.
    pub(in crate::cranelift_backend) fn closure_argument_flow_application(
        &self,
        callee: StaticOriginId,
    ) -> Option<ClosureArgumentFlowApplication> {
        self.closure_arguments.flow_applications.get(&callee).copied()
    }

    /// The flow a member occurrence is constructed for, when it is itself the
    /// operand at the flow position.
    pub(in crate::cranelift_backend) fn closure_argument_flow_operand(
        &self,
        member: StaticOriginId,
    ) -> Option<(StaticOriginId, u32)> {
        self.closure_arguments.flow_operands.get(&member).copied()
    }

    pub(super) fn validate_closure_argument_resolution(&self) -> Result<(), CraneliftBackendError> {
        if let Some((origin, p)) = self.closure_arguments.unresolved {
            let symbol = self.closure_argument_diagnostic_symbol(origin)?;
            return Err(unsupported(LoweringCause::Fragment, "ClosureArgument", format!(
                "the argument at parameter {p} of {symbol} is not a static lexical closure"
            )));
        }
        Ok(())
    }

    /// The declaration a unit is the body of, for observations. `None` for a
    /// unit that is not a declaration's own body.
    #[cfg(feature = "px8-ds-test-support")]
    pub(in crate::cranelift_backend) fn declaration_of_unit(
        &self,
        definition: &AbiUnitDefinition,
    ) -> Option<&str> {
        let origin = match definition {
            AbiUnitDefinition::CallableDeclaration { declaration_origin, .. } => *declaration_origin,
            AbiUnitDefinition::ClosureArgumentSpecialization { specialization } => {
                let record = self.closure_argument_specialization(*specialization).ok()?;
                match record.scope {
                    ClosureArgumentScope::Declaration => record.declaration_origin,
                    ClosureArgumentScope::CapturingClosure { .. } => return None,
                }
            }
            AbiUnitDefinition::SchedulingEntry { .. }
            | AbiUnitDefinition::ClosureBody { .. }
            | AbiUnitDefinition::ContinuationSpecialization { .. }
            | AbiUnitDefinition::StaticContinuationFusion { .. } => return None,
        };
        self.closure_argument_diagnostic_symbol(origin).ok()
    }

    fn closure_argument_diagnostic_symbol(&self, origin: StaticOriginId) -> Result<&str, CraneliftBackendError> {
        self.declaration_occurrences.iter().find_map(|(symbol, candidate)| {
            (*candidate == origin).then_some(symbol.as_str())
        }).ok_or_else(|| planner_error("closure argument declaration has no diagnostic symbol"))
    }
}

impl CallView<'_, '_> {
    /// Outgoing raw-worker edges of this particular declaration emission.
    /// Match the defining lexical occurrence as well as the body; the generic
    /// callable and any generated continuation are not worker destinations.
    pub(in crate::cranelift_backend) fn closure_argument_worker_edges(
        &self,
        caller: PredeclaredFunctionId,
        id: ClosureArgumentSpecializationId,
    ) -> Result<Vec<(StaticOriginId, PredeclaredFunctionId)>, CraneliftBackendError> {
        let plan = self.plan();
        let units = self.executable_units()?;
        if !units.iter().any(|unit| {
            unit.function() == caller && unit.definition() ==
                (AbiUnitDefinition::ClosureArgumentSpecialization { specialization: id })
        }) {
            return Err(planner_error("closure argument worker edge has no specialized caller"));
        }
        plan.closure_argument_specialization(id)?.arguments.iter().map(|argument| {
            if let Some(worker) = argument.worker {
                return Ok((argument.body_origin, plan.closure_argument_function(worker)?));
            }
            let mut workers = units.iter().filter(|unit| {
                unit.body_occurrence() == argument.body_origin
                    && matches!(unit.definition(), AbiUnitDefinition::ClosureBody {
                        defining_origin, provenance: AbiCaptureProvenance::Lexical,
                    } if defining_origin == argument.closure_origin)
            });
            let target = workers.next().ok_or_else(|| {
                planner_error("static closure argument has no executable lexical worker")
            })?;
            if workers.next().is_some() {
                return Err(planner_error("static closure argument has multiple lexical workers"));
            }
            Ok((argument.body_origin, target.function()))
        }).collect()
    }
}

impl StaticTransitionPlan<'_> {
    /// The source capture position of capture `ordinal` in a static
    /// argument's run. A specialized worker's run is its retained dynamic
    /// captures followed by static runs, which have no source capture.
    pub(in crate::cranelift_backend) fn closure_argument_capture_source(
        &self,
        argument: &StaticClosureArgument,
        ordinal: usize,
    ) -> Result<usize, CraneliftBackendError> {
        let Some(worker) = argument.worker else { return Ok(ordinal) };
        let record = self.closure_argument_specialization(worker)?;
        (0..).filter(|position| !record.arguments.iter().any(|argument| argument.position as usize == *position))
            .nth(ordinal)
            .filter(|_| matches!(record.scope, ClosureArgumentScope::CapturingClosure { retained, .. } if ordinal < retained))
            .ok_or_else(|| planner_error("a static capture run operand has no source capture"))
    }

    /// Whether the body of `closure` reads its capture that stands at `capture`.
    pub(in crate::cranelift_backend) fn closure_reads_capture(
        &self,
        closure: StaticOriginId,
        capture: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let position = self.semantic.child_origins(closure)?.iter().skip(1)
            .position(|child| *child == capture)
            .ok_or_else(|| planner_error("a capture does not stand at its closure"))?;
        Ok(reads_capture(self.planned_occurrence_expr(closure)?, position))
    }

    /// The closure whose body `body` is.
    pub(in crate::cranelift_backend) fn closure_with_body(
        &self,
        body: StaticOriginId,
    ) -> Result<StaticOriginId, CraneliftBackendError> {
        for unit in self.emittable_units()? {
            if let AbiUnitDefinition::ClosureBody {
                defining_origin, ..
            } = unit.definition()
            {
                if unit.body_occurrence() == body {
                    return Ok(defining_origin);
                }
            }
        }
        Err(planner_error("a closure's body has no unit of its own"))
    }

    /// Whether `origin` refers to a declaration.
    pub(in crate::cranelift_backend) fn is_declaration_reference(
        &self,
        origin: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        let expr = self.planned_occurrence_expr(origin)?;
        Ok(matches!(expr, RuntimeExpr::DeclarationRef { .. }))
    }

    /// The literal capture that word `ordinal` of a static argument's run holds,
    /// as its closure and capture position. A specialized worker's run is its
    /// retained captures, then the run of each of its own static arguments. A
    /// worker is interned before any record that names it, so this ends.
    pub(super) fn closure_argument_run_source(
        &self,
        argument: &StaticClosureArgument,
        ordinal: u32,
    ) -> Result<(StaticOriginId, u32), CraneliftBackendError> {
        let outside = || planner_error("a static argument's run has no such word");
        let (mut argument, mut ordinal) = (argument, ordinal);
        loop {
            if ordinal >= argument.captures {
                return Err(outside());
            }
            let Some(worker) = argument.worker else {
                return Ok((argument.closure_origin, ordinal));
            };
            let record = self.closure_argument_specialization(worker)?;
            let ClosureArgumentScope::CapturingClosure { retained, .. } = record.scope else {
                return Err(planner_error("a closure argument worker is not a capturing closure"));
            };
            let retained = u32::try_from(retained)
                .map_err(|_| planner_capacity_error("closure argument captures exceeded"))?;
            if ordinal < retained {
                let position = (0..)
                    .filter(|p| !record.arguments.iter().any(|a| a.position == *p))
                    .nth(ordinal as usize)
                    .ok_or_else(outside)?;
                return Ok((argument.closure_origin, position));
            }
            ordinal -= retained;
            let mut inner = None;
            for candidate in &record.arguments {
                if ordinal < candidate.captures {
                    inner = Some(candidate);
                    break;
                }
                ordinal -= candidate.captures;
            }
            argument = inner.ok_or_else(outside)?;
        }
    }

}

impl CallView<'_, '_> {
    /// The workers a call of a static formal can reach: that formal's argument
    /// worker in every specialization of its declaration. `None` when the
    /// callee is not a static formal.
    pub(in crate::cranelift_backend::planning) fn static_formal_call_targets(
        &self,
        callee: StaticOriginId,
    ) -> Result<Option<BTreeSet<PredeclaredFunctionId>>, CraneliftBackendError> {
        let plan = self.plan();
        let Some(&(declaration, formal)) = plan.closure_arguments.static_callees.get(&callee) else {
            return Ok(None);
        };
        let mut targets = BTreeSet::new();
        for record in &plan.closure_arguments.specializations {
            if record.scope != ClosureArgumentScope::Declaration || record.declaration_origin != declaration {
                continue;
            }
            let caller = plan.closure_argument_function(record.id)?;
            for (body, target) in self.closure_argument_worker_edges(caller, record.id)? {
                if record.arguments.iter().any(|argument| argument.position == formal && argument.body_origin == body) {
                    targets.insert(target);
                }
            }
        }
        Ok(Some(targets))
    }

    /// The workers a curried call `p a… b…` reaches when `callee` is the
    /// inner application `p a…` of a static formal whose argument body is a
    /// lexical closure: that inner closure's worker in every specialization.
    pub(in crate::cranelift_backend::planning) fn static_formal_curried_call_targets(
        &self,
        callee: StaticOriginId,
    ) -> Result<Option<BTreeSet<PredeclaredFunctionId>>, CraneliftBackendError> {
        let plan = self.plan();
        let RuntimeExpr::Call { .. } = plan.planned_occurrence_expr(callee)? else { return Ok(None) };
        let head = plan.semantic.child_origin(callee, 0)?;
        let Some(&(declaration, formal)) = plan.closure_arguments.static_callees.get(&head) else {
            return Ok(None);
        };
        let units = self.executable_units()?;
        let mut targets = BTreeSet::new();
        for record in &plan.closure_arguments.specializations {
            if record.scope != ClosureArgumentScope::Declaration || record.declaration_origin != declaration {
                continue;
            }
            for argument in record.arguments.iter().filter(|argument| argument.position == formal) {
                if argument.worker.is_some()
                    || !matches!(plan.planned_occurrence_expr(argument.body_origin)?, RuntimeExpr::LexicalClosure { .. })
                {
                    return Ok(None);
                }
                let mut inner = units.iter().filter(|unit| matches!(unit.definition(),
                    AbiUnitDefinition::ClosureBody { defining_origin, provenance: AbiCaptureProvenance::Lexical }
                        if defining_origin == argument.body_origin));
                let (Some(unit), None) = (inner.next(), inner.next()) else { return Ok(None) };
                targets.insert(unit.function());
            }
        }
        Ok(Some(targets))
    }
}

impl StaticTransitionPlan<'_> {
    /// The emitted function of one specialization.
    /// Verify that closure-argument specialization `id`'s entry frame declares
    /// a member for `coordinate` at exactly `declared_slot`: the predeclared
    /// membership of the replaced owner's entry run, carried into `id`'s entry
    /// coordinates by the same projection the planner issued the claim with.
    /// Refuses when the source run declares no member, when the member is a
    /// static argument `id` does not take as an entry input, or when the
    /// projected position is not the declared slot.
    pub(in crate::cranelift_backend) fn verify_closure_argument_entry_frame_membership(
        &self,
        id: ClosureArgumentSpecializationId,
        coordinate: super::ContinuationSourceCoordinate,
        declared_slot: u32,
    ) -> Result<(), CraneliftBackendError> {
        // A static formal's run word: the coordinate names `id`'s own entry,
        // as the projection's run-word arm issued it (continuations.rs, the
        // `source_owner == function` arm). Membership is that run, from its
        // one authority; never a numeric agreement.
        if let super::ContinuationSourceCoordinate::EntryAbi { source_owner, source_abi_position, .. } = coordinate {
            if source_owner == self.closure_argument_function(id)? {
                let record = self.closure_argument_specialization(id)?;
                let mut found = None;
                for (index, argument) in record.arguments.iter().enumerate() {
                    if argument.captures == 0 {
                        continue;
                    }
                    let run = super::continuations::closure_argument_static_formal_run(self, id, index)?;
                    if run.iter().any(|member| member.coordinate == coordinate)
                        && found.replace(index).is_some()
                    {
                        return Err(planner_error(
                            "a closure-argument entry coordinate is a word of two static argument runs",
                        ));
                    }
                }
                if found.is_none() {
                    return Err(planner_error(
                        "a closure-argument entry frame declares no static-argument run word for \
                         this specialization-owned coordinate",
                    ));
                }
                if source_abi_position != declared_slot {
                    return Err(planner_error(
                        "an entry-frame claim's declared slot is not the position at which that \
                         closure-argument frame declares the run word",
                    ));
                }
                return Ok(());
            }
        }
        let original_owner = self.closure_argument_specialization(id)?.original_owner;
        let source_position = super::continuations::predeclared_entry_frame_slot(self, original_owner, coordinate)?
            .ok_or_else(|| planner_error(
                "a closure-argument entry frame's source run declares no member for this \
                 continuation coordinate, so its entry run cannot make that value available",
            ))?;
        let position = self.closure_argument_entry_position(id, source_position)?
            .ok_or_else(|| planner_error(
                "a closure-argument entry-frame claim names a static argument the \
                 specialization does not take as an entry input",
            ))?;
        if position != declared_slot {
            return Err(planner_error(
                "an entry-frame claim's declared slot is not the position at which that \
                 closure-argument frame declares the coordinate, so the slot names a different member",
            ));
        }
        Ok(())
    }

    /// The emission owner an ABI unit body is lowered under: its
    /// closure-argument specialization when it is one, otherwise its
    /// predeclared function. The one authority native lowering reads for the
    /// owner of the unit it defines.
    pub(in crate::cranelift_backend) fn abi_unit_emission_owner(
        &self,
        definition: &AbiUnitDefinition,
        function: PredeclaredFunctionId,
    ) -> Result<ContinuationEmissionOwner, CraneliftBackendError> {
        match definition {
            AbiUnitDefinition::ClosureArgumentSpecialization { specialization } => {
                if self.closure_argument_function(*specialization)? != function {
                    return Err(planner_error(
                        "a closure-argument unit's function is not its specialization's function",
                    ));
                }
                Ok(ContinuationEmissionOwner::ClosureArgument(*specialization))
            }
            _ => Ok(ContinuationEmissionOwner::Predeclared(function)),
        }
    }

    pub(in crate::cranelift_backend) fn closure_argument_function(
        &self,
        id: ClosureArgumentSpecializationId,
    ) -> Result<PredeclaredFunctionId, CraneliftBackendError> {
        self.abi.closure_argument_descriptors.get(id.0 as usize)
            .filter(|descriptor| descriptor.definition
                == AbiUnitDefinition::ClosureArgumentSpecialization { specialization: id })
            .map(|descriptor| descriptor.function)
            .ok_or_else(|| planner_error("closure argument specialization has no descriptor"))
    }

    /// Body origin to specialized worker, for every capturing closure an
    /// emission of `id` constructs or calls: the scope's own capturing
    /// closures and the workers carried in by static arguments.
    pub(in crate::cranelift_backend) fn closure_argument_worker_overrides(
        &self,
        id: ClosureArgumentSpecializationId,
    ) -> Result<BTreeMap<StaticOriginId, ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let record = self.closure_argument_specialization(id)?;
        let context = record.scope_context();
        let mut overrides = BTreeMap::new();
        let mut insert = |body: StaticOriginId, worker| {
            if overrides.insert(body, worker).is_some_and(|previous| previous != worker) {
                return Err(planner_error("two capturing closure workers claim one body in an emission"));
            }
            Ok(())
        };
        for (&(owner, _), &worker) in &self.closure_arguments.workers {
            if owner == context {
                let body = self.semantic.child_origin(self.closure_argument_specialization(worker)?.declaration_origin, 0)?;
                insert(body, worker)?;
            }
        }
        for argument in &record.arguments {
            if let Some(worker) = argument.worker {
                insert(argument.body_origin, worker)?;
            }
        }
        Ok(overrides)
    }

    /// Per closure-argument specialization, the template-only overrides selected
    /// by a continuation specialization under its emission root or its scope's.
    /// D5a closes the executable worker routes into these bodies; the
    /// specialization supplies a template, not a callable worker.
    ///
    /// A selecting continuation covers `id` when its emission root is
    /// `ClosureArgument(id)` itself or `ClosureArgument(scope_context(id))`:
    /// a capturing closure's specialization runs inside the declaration copy
    /// that encloses it, so that copy's continuations cover its templates
    /// (Architect evt_1ex0p5wjccphz). The relation is one-way: a declaration
    /// copy's scope context is itself, so it gains no coverage from its
    /// capturing closures, and sibling copies never cover one another.
    ///
    /// One derivation answers for every specialization: the body dispositions
    /// and the selecting roots are the same for all of them.
    pub(in crate::cranelift_backend) fn closure_argument_template_overrides(
        &self,
    ) -> Result<ClosureArgumentTemplateOverrides, CraneliftBackendError> {
        if self.closure_arguments.specializations.is_empty() {
            return Ok(ClosureArgumentTemplateOverrides::default());
        }
        self.template_overrides_under(&self.body_dispositions()?)
    }

    fn template_overrides_under(
        &self,
        dispositions: &BTreeMap<StaticOriginId, BodyEmissionDisposition>,
    ) -> Result<ClosureArgumentTemplateOverrides, CraneliftBackendError> {
        #[cfg(any(test, feature = "px8-ds-test-support"))]
        super::count_planning_work(|work| work.template_override_tables += 1);
        let mut selecting: BTreeMap<StaticOriginId, BTreeSet<ClosureArgumentSpecializationId>> =
            BTreeMap::new();
        for unit in self.continuation_units()? {
            let body = unit.worker_body_origin();
            if !matches!(
                dispositions.get(&body),
                Some(BodyEmissionDisposition::ContinuationTemplate)
            ) {
                continue;
            }
            if let ContinuationEmissionOwner::ClosureArgument(root) =
                self.continuation_emission_root(unit.emission_owner())?
            {
                selecting.entry(body).or_default().insert(root);
            }
        }
        let scopes = self
            .closure_arguments
            .specializations
            .iter()
            .map(|record| (record.id, record.scope_context()))
            .collect();
        Ok(ClosureArgumentTemplateOverrides { selecting, scopes })
    }

    /// Whether the emission `function` constructs `closure_origin` as a
    /// capturing-closure worker of its own specialization.
    pub(in crate::cranelift_backend) fn constructs_capturing_worker(
        &self,
        instance: EffectiveInstance,
        closure_origin: StaticOriginId,
    ) -> Result<bool, CraneliftBackendError> {
        Ok(self.capturing_worker_of(instance, closure_origin)?.is_some())
    }

    /// The capturing-closure worker the emission `function` constructs at
    /// `closure_origin`, the single authority for that fact (Architect
    /// evt_4nbwj150b7532, 3a). A closure value built there names this worker
    /// as its code, so an emission that receives the value calls it without
    /// an override entry of its own.
    pub(in crate::cranelift_backend) fn capturing_worker_of(
        &self,
        instance: EffectiveInstance,
        closure_origin: StaticOriginId,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        Ok(self.closure_argument_scope_of(instance.function())?.and_then(|context| {
            self.closure_arguments.workers.get(&(context, closure_origin)).copied()
        }))
    }

    /// The scope context of a specialized emission, if `function` is one.
    pub(in crate::cranelift_backend) fn closure_argument_scope_of(
        &self,
        function: PredeclaredFunctionId,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let descriptor = self.abi.closure_argument_descriptors.iter()
            .find(|descriptor| descriptor.function == function);
        self.closure_argument_scope_in(descriptor)
    }

    /// The first descriptor of each closure-argument function, for a reader that asks
    /// for the scope of many functions.
    pub(super) fn closure_argument_scopes(&self) -> BTreeMap<PredeclaredFunctionId, &super::abi::AbiDescriptor> {
        let mut scopes = BTreeMap::new();
        for descriptor in &self.abi.closure_argument_descriptors {
            scopes.entry(descriptor.function).or_insert(descriptor);
        }
        scopes
    }

    /// [`Self::closure_argument_scope_of`], from [`Self::closure_argument_scopes`].
    pub(super) fn closure_argument_scope_among(
        &self,
        scopes: &BTreeMap<PredeclaredFunctionId, &super::abi::AbiDescriptor>,
        function: PredeclaredFunctionId,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        self.closure_argument_scope_in(scopes.get(&function).copied())
    }

    fn closure_argument_scope_in(
        &self,
        descriptor: Option<&super::abi::AbiDescriptor>,
    ) -> Result<Option<ClosureArgumentSpecializationId>, CraneliftBackendError> {
        let Some(descriptor) = descriptor else { return Ok(None) };
        let AbiUnitDefinition::ClosureArgumentSpecialization { specialization } = descriptor.definition else {
            return Err(planner_error("closure argument descriptor has another definition"));
        };
        Ok(Some(self.closure_argument_specialization(specialization)?.scope_context()))
    }

    pub(in crate::cranelift_backend) fn closure_argument_specialization(
        &self,
        id: ClosureArgumentSpecializationId,
    ) -> Result<&PlannedClosureArgumentSpecialization, CraneliftBackendError> {
        self.closure_arguments
            .specializations
            .get(id.0 as usize)
            .filter(|record| record.id == id)
            .ok_or_else(|| planner_error("unknown closure argument specialization"))
    }
}

#[cfg(test)]
mod call_selector_root_tests {
    use super::super::abi::AbiRootIngress;
    use super::super::{plan_static_transition_graph_with_symbols, AbiUnitDefinition};
    use super::*;
    use crate::cranelift_backend::CraneliftBackendError;

    fn message(error: &CraneliftBackendError) -> String {
        format!("{error:?}")
    }

    // Durable invariant: evt_1venher7fyv5j C1. MEASURED: on the D5a witness
    // plan, one four-field call coordinate re-issued under two closure-argument
    // specializations S1 and S2 of one source owner, with a third S3 that has
    // no copy, queried from each root and from no root. CLAIMED: the selector
    // binds a per-S copy only under its own root; an emitter with no
    // closure-argument root gets the named call_selector refusal, and a root
    // with no copy gets a planner error, never Ok(None). THE GAP: the copies
    // are planted on a real plan by rewriting its emission owners, not issued
    // by the fixed point; the sentinels exercise the issued path.
    #[test]
    fn call_selector_binds_a_per_specialization_copy_only_under_its_own_root() {
        let (entry, declarations) =
            crate::cranelift_backend::test_objects::px8tr_nested_post_effect_planning_inputs();
        let declarations = declarations
            .iter()
            .map(|declaration| (declaration.symbol.as_str(), declaration))
            .collect::<BTreeMap<_, _>>();
        let mut plan = plan_static_transition_graph_with_symbols(
            &entry,
            &declarations,
            &crate::cranelift_backend::test_objects::px8tr_nested_post_effect_symbols(),
            AbiRootIngress::Value,
            true,
        )
        .expect("the D5a witness plans");

        let token = plan.continuation_specialization_calls.first()
            .expect("the witness plans a continuation call")
            .token
            .clone();
        let owner = token.producer_owner;
        // The refusal names the declaration the records point at; any
        // declaration occurrence of the witness serves.
        let (symbol, declaration_origin) = plan.declaration_occurrences.iter()
            .next()
            .map(|(symbol, origin)| (symbol.clone(), *origin))
            .expect("the witness has a declaration");
        let base = plan.closure_arguments.specializations.len() as u32;
        let [s1, s2, s3] = [0, 1, 2].map(|offset| ClosureArgumentSpecializationId(base + offset));
        for id in [s1, s2, s3] {
            plan.closure_arguments.specializations.push(PlannedClosureArgumentSpecialization {
                id,
                original_owner: owner,
                declaration_origin,
                arguments: Vec::new(),
                scope: ClosureArgumentScope::Declaration,
            });
        }

        // S1's copy is the planned call itself, re-rooted; S2's is a clone
        // of its target unit, descriptor and token under a fresh identity.
        let target = token.target;
        let unit = plan.continuation_specializations.iter_mut()
            .find(|unit| unit.id == target)
            .expect("the call's target is planned");
        unit.key.emission_owner = ContinuationEmissionOwner::ClosureArgument(s1);
        let mut copy = unit.clone();
        let copy_id = super::super::continuations::ContinuationSpecializationId(
            plan.continuation_specializations.len() as u32,
        );
        copy.id = copy_id;
        copy.key.emission_owner = ContinuationEmissionOwner::ClosureArgument(s2);
        plan.continuation_specializations.push(copy);
        let mut descriptor = *plan.abi.continuation_descriptors.iter()
            .find(|descriptor| descriptor.definition
                == AbiUnitDefinition::ContinuationSpecialization { specialization: target })
            .expect("the call's target has a descriptor");
        descriptor.definition = AbiUnitDefinition::ContinuationSpecialization { specialization: copy_id };
        plan.abi.continuation_descriptors.push(descriptor);
        let call = plan.continuation_specialization_calls.iter_mut()
            .find(|call| call.token == token)
            .expect("the planned call");
        call.token.emission_owner = ContinuationEmissionOwner::ClosureArgument(s1);
        let mut second = call.clone();
        second.token.emission_owner = ContinuationEmissionOwner::ClosureArgument(s2);
        second.token.target = copy_id;
        plan.continuation_specialization_calls.push(second);

        let view = plan.continuation_calls().expect("the re-rooted calls join their units");
        let coordinate = view.iter().find(|call| call.target() == target).expect("S1's copy");
        let selector = (
            coordinate.producer_construct_origin(),
            coordinate.continuation_origin(),
            coordinate.producer_alternative(),
            coordinate.recursive_position(),
        );
        let select = |emitter: Option<ContinuationEmissionOwner>| {
            plan.continuation_call_binding_for(emitter, selector.0, selector.1, selector.2, selector.3)
        };

        let first = select(Some(ContinuationEmissionOwner::ClosureArgument(s1)))
            .expect("S1 selects")
            .expect("S1 binds its copy");
        assert_eq!(first.target(), target);
        assert_eq!(first.emission_owner(), ContinuationEmissionOwner::ClosureArgument(s1));
        let second = select(Some(ContinuationEmissionOwner::ClosureArgument(s2)))
            .expect("S2 selects")
            .expect("S2 binds its copy");
        assert_eq!(second.target(), copy_id);
        assert_eq!(second.emission_owner(), ContinuationEmissionOwner::ClosureArgument(s2));

        let unrooted = select(None).expect_err("an unrooted emitter cannot choose a copy");
        assert_eq!(
            message(&unrooted),
            message(&plan.closure_argument_owner_refusal(owner).unwrap()),
            "the unrooted query is the named LSCA refusal, not a planner error"
        );
        assert!(
            message(&unrooted).contains(&format!(
                "an occurrence in {symbol} has a plan owned per declaration"
            )),
            "{unrooted:?}"
        );
        let ordinary = select(Some(ContinuationEmissionOwner::Predeclared(owner)))
            .expect_err("an ordinary emitter cannot choose a copy");
        assert_eq!(message(&ordinary), message(&unrooted));

        let elsewhere = select(Some(ContinuationEmissionOwner::ClosureArgument(s3)))
            .expect_err("a root with no copy never falls through to Ok(None)");
        assert!(
            message(&elsewhere).contains("none is rooted at the caller's closure-argument specialization"),
            "{elsewhere:?}"
        );
    }
}

#[cfg(test)]
mod static_index_tests {
    use super::super::abi::AbiRootIngress;
    use super::super::plan_static_transition_graph_with_symbols;
    use super::*;

    // Durable invariant: evt_43ap16xv8serv step 0. MEASURED: on the D5a
    // witness plan, one source owner whose entry header is planted at two
    // parameters and two captures, with a planted CapturingClosure record and
    // a planted Declaration record that each hold a static argument at key 0
    // in their own coordinate. CLAIMED: the lookup
    // keys a CapturingClosure argument by capture ordinal (the source entry
    // position minus the owner's parameters) and a Declaration argument by
    // parameter position, and agrees with `closure_argument_entry_position`
    // that a static position keeps no word. THE GAP: the records are planted,
    // not issued by the enumerator; the sentinels' static-formal run rows
    // exercise issued capturing records and their expansion length.
    #[test]
    fn static_index_keys_each_scope_in_its_own_coordinate() {
        let (entry, declarations) =
            crate::cranelift_backend::test_objects::px8tr_nested_post_effect_planning_inputs();
        let declarations = declarations
            .iter()
            .map(|declaration| (declaration.symbol.as_str(), declaration))
            .collect::<BTreeMap<_, _>>();
        let mut plan = plan_static_transition_graph_with_symbols(
            &entry,
            &declarations,
            &crate::cranelift_backend::test_objects::px8tr_nested_post_effect_symbols(),
            AbiRootIngress::Value,
            true,
        )
        .expect("the D5a witness plans");
        // The source owner's entry run is planted at two parameters and two
        // captures, so capture ordinal 0 and ABI position 0 name different
        // words and both coordinates fit inside the run.
        let index = plan.abi.descriptors.iter().enumerate()
            .position(|(index, descriptor)| descriptor.function.0 as usize == index)
            .expect("the witness has an indexed source descriptor");
        let owner = plan.abi.descriptors[index].function;
        // Raw by design: a test fixture corrupting a descriptor, not emitted under any owner.
        plan.abi.descriptors[index].raw_header.raw_mut().parameters = 2;
        plan.abi.descriptors[index].raw_header.raw_mut().captures = 2;
        let parameters = 2;
        let (_, declaration_origin) = plan.declaration_occurrences.iter().next()
            .map(|(symbol, origin)| (symbol.clone(), *origin))
            .expect("the witness has a declaration");
        let argument = |position| StaticClosureArgument {
            position,
            closure_origin: declaration_origin,
            body_origin: declaration_origin,
            arity: 0,
            captures: 1,
            worker: None,
        };
        let base = plan.closure_arguments.specializations.len() as u32;
        let context = ClosureArgumentSpecializationId(base);
        let capturing = ClosureArgumentSpecializationId(base + 1);
        let declaration = ClosureArgumentSpecializationId(base + 2);
        let ambiguous = ClosureArgumentSpecializationId(base + 3);
        for (id, scope, arguments) in [
            (context, ClosureArgumentScope::Declaration, Vec::new()),
            (capturing, ClosureArgumentScope::CapturingClosure { context, retained: 1 }, vec![argument(0)]),
            (declaration, ClosureArgumentScope::Declaration, vec![argument(0)]),
            (ambiguous, ClosureArgumentScope::CapturingClosure { context, retained: 0 }, vec![argument(0), argument(0)]),
        ] {
            plan.closure_arguments.specializations.push(PlannedClosureArgumentSpecialization {
                id,
                original_owner: owner,
                declaration_origin,
                arguments,
                scope,
            });
        }

        // CapturingClosure: capture ordinal 0 is entry position `parameters`.
        assert_eq!(plan.closure_argument_static_index(capturing, parameters).unwrap(), Some(0));
        assert_eq!(plan.closure_argument_entry_position(capturing, parameters).unwrap(), None,
            "a static capture slot keeps no word, which the index agrees with");
        // The same number read as an ABI position is a parameter of the
        // closure, which is never static.
        assert_eq!(plan.closure_argument_static_index(capturing, 0).unwrap(), None);

        // Declaration: the parameter position is the key.
        assert_eq!(plan.closure_argument_static_index(declaration, 0).unwrap(), Some(0));
        assert_eq!(plan.closure_argument_entry_position(declaration, 0).unwrap(), None);
        assert_eq!(plan.closure_argument_static_index(declaration, parameters).unwrap(), None);

        // Two arguments at one key are a planner error, not a choice.
        let error = plan.closure_argument_static_index(ambiguous, parameters)
            .expect_err("two static arguments at one capture ordinal");
        assert!(format!("{error:?}").contains("names two static arguments"), "{error:?}");
    }
}

#[cfg(test)]
mod container_result_tests {
    use super::super::tests::{b2r_plan, container_fold, unit};
    use super::*;

    // SOURCE: spec/10-kernel/14-inductive.md §3.2 (a nested argument contributes
    // a lifted hypothesis to its method) and
    // spec/30-surface/34-data-match.md §3.1.1.
    // Promise class: durable invariant. MEASURED: under two bindings that hold a
    // function each, a container's case passes the nearest name outside it, and
    // the search answers with the nearest function. CLAIMED: the search for the
    // function behind a name counts a container's result among the names a case
    // binds. One name off, it would answer with another function.
    // THE GAP: no source program is known that reaches this walk with such a
    // case, so the case is built here.
    #[test]
    fn a_containers_result_is_counted_where_a_named_function_is_looked_up() {
        let function = || RuntimeExpr::LexicalClosure {
            captures: Vec::new(),
            params: vec!["x".to_string()],
            body: Box::new(unit()),
        };
        let expr = RuntimeExpr::Let {
            value: Box::new(function()),
            body: Box::new(RuntimeExpr::Let {
                value: Box::new(function()),
                body: Box::new(container_fold(RuntimeExpr::Var(4))),
            }),
        };
        let plan = b2r_plan(&expr);
        let child = |origin, position| plan.semantic.child_origin(origin, position).unwrap();
        let inner = child(plan.root_static_origin().unwrap(), 1);
        let name = child(child(inner, 1), 1);
        assert!(matches!(plan.planned_occurrence_expr(name), Ok(RuntimeExpr::Var(4))));
        let parents = source_parents(&plan).unwrap();
        assert_eq!(
            resolve_lexical_argument(&plan, &parents, name).unwrap(),
            Some(child(inner, 0)),
            "the nearest function, not {:?}",
            child(plan.root_static_origin().unwrap(), 0),
        );
    }
}

#[cfg(test)]
mod unread_capture_tests {
    //! Durable invariant. MEASURED: `reads_capture` for closures with two parameters and two
    //! captures, whose bodies read one variable below each kind of binder. CLAIMED: it is
    //! true exactly for the captures that some path of the body reads. THE GAP: a form of
    //! `RuntimeExpr` that only has parts, and binds nothing, has no row of its own.

    use super::*;
    use crate::{
        BorrowedLaneAdmission, RuntimeComputationalMatchCase, RuntimeLiftedHostPosition,
        RuntimeMatchCase, RuntimeTrap, RuntimeTrapCode, RuntimeValue,
    };

    fn var(index: u32) -> RuntimeExpr {
        RuntimeExpr::Var(index)
    }

    fn closure(params: usize, captures: Vec<RuntimeExpr>, body: RuntimeExpr) -> RuntimeExpr {
        RuntimeExpr::LexicalClosure {
            captures,
            params: vec!["x".to_owned(); params],
            body: Box::new(body),
        }
    }

    /// Which of two captures a closure with two parameters reads.
    fn read(body: RuntimeExpr) -> [bool; 2] {
        let closure = closure(2, vec![var(7), var(8)], body);
        [0, 1].map(|position| reads_capture(&closure, position))
    }

    fn trap() -> RuntimeTrap {
        RuntimeTrap { code: RuntimeTrapCode::ExplicitTrap, message: String::new() }
    }

    fn nothing() -> RuntimeExpr {
        RuntimeExpr::Value(RuntimeValue::Bool(true))
    }

    #[test]
    fn the_captures_stand_after_the_parameters() {
        assert_eq!(read(var(0)), [false, false]);
        assert_eq!(read(var(1)), [false, false]);
        assert_eq!(read(var(2)), [true, false]);
        assert_eq!(read(var(3)), [false, true]);
        assert_eq!(read(var(4)), [false, false]);
    }

    /// The value of a `let` and the scrutinee of a match stand outside their binders, the
    /// rest inside.
    #[test]
    fn a_binder_in_between_is_counted() {
        let bound = |value, body| RuntimeExpr::Let { value: Box::new(value), body: Box::new(body) };
        assert_eq!(read(bound(var(2), var(0))), [true, false]);
        assert_eq!(read(bound(nothing(), var(2))), [false, false]);
        assert_eq!(read(bound(nothing(), var(3))), [true, false]);

        let matched = |scrutinee, body| RuntimeExpr::Match {
            scrutinee: Box::new(scrutinee),
            cases: vec![RuntimeMatchCase { constructor: "C".to_owned(), binders: 3, body }],
            default: trap(),
            borrowed_lane: BorrowedLaneAdmission::ExcludedByCheckedType,
        };
        assert_eq!(read(matched(var(3), nothing())), [false, true]);
        assert_eq!(read(matched(nothing(), var(4))), [false, false]);
        assert_eq!(read(matched(nothing(), var(5))), [true, false]);

        // Two fields, the result of one, and one from a match further out.
        let folded = |body| RuntimeExpr::ComputationalMatch {
            scrutinee: Box::new(nothing()),
            cases: vec![RuntimeComputationalMatchCase {
                constructor: "C".to_owned(),
                argument_binders: 2,
                recursive_positions: vec![0],
                lifted_host_positions: vec![RuntimeLiftedHostPosition {
                    source_position: 1,
                    child_path: Vec::new(),
                    owner: "D".to_owned(),
                    host_match_ordinal: 0,
                }],
                body,
            }],
            default: trap(),
        };
        assert_eq!(read(folded(var(5))), [false, false]);
        assert_eq!(read(folded(var(6))), [true, false]);
        assert_eq!(read(folded(var(7))), [false, true]);
    }

    /// Every closure captures all that is in scope, so an inner one lists the outer captures
    /// too. Only its body says which of them it reads.
    #[test]
    fn an_inner_closure_reads_what_its_body_reads() {
        let inner = |body| closure(1, vec![var(0), var(1), var(2), var(3)], body);
        assert_eq!(read(inner(var(0))), [false, false]);
        assert_eq!(read(inner(var(2))), [false, false]);
        assert_eq!(read(inner(var(3))), [true, false]);
        assert_eq!(read(inner(var(4))), [false, true]);
        let deeper = |body| inner(closure(1, (0..5).map(var).collect(), body));
        assert_eq!(read(deeper(var(1))), [false, false]);
        assert_eq!(read(deeper(var(4))), [true, false]);
    }

    #[test]
    fn one_path_is_enough() {
        let chosen = RuntimeExpr::If {
            scrutinee: Box::new(var(0)),
            then_expr: Box::new(nothing()),
            else_expr: Box::new(RuntimeExpr::Call {
                callee: Box::new(var(1)),
                args: vec![nothing(), var(3)],
            }),
        };
        assert_eq!(read(chosen), [false, true]);
    }
}
